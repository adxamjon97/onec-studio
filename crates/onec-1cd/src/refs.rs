//! References between records: which record a 16-byte reference points to, where a record is used,
//! and which tables refer to which.
//!
//! A reference in 1C is a 16-byte UUID stored in a binary field whose name ends with `RREF`
//! (`_IDRREF` is the record's own reference, `_PARENTIDRREF`, `_FLD123RREF`, `_FLD123_RRREF` of a composite
//! field, `_REFERENCE7_IDRREF` of a tabular part). UUIDs are unique across the whole base, so the target of a
//! reference is found by its value alone: no type information from the configuration is needed.
use crate::db::Db;
use crate::schema::{FieldDesc, FieldType};
use crate::table::Table;
use crate::value::Value;
use crate::{Cancelled, Progress};
use anyhow::Result;
use std::collections::HashMap;

pub type Id = [u8; 16];

/// A field that holds a reference.
pub fn is_ref_field(f: &FieldDesc) -> bool {
    f.ftype == FieldType::Binary && f.length == 16 && f.name.to_ascii_uppercase().ends_with("RREF")
}

/// Tables of change registration (`_ReferenceChngR…`): their `_IDRREF` repeats the reference of the changed
/// object, so they are not owners of references but places where a reference is used.
pub fn is_change_table(name: &str) -> bool {
    name.to_ascii_uppercase().contains("CHNGR")
}

/// The record's own reference field.
pub fn is_own_id(f: &FieldDesc) -> bool {
    f.name.eq_ignore_ascii_case("_IDRREF")
}

/// The 16 bytes of a reference field, `None` for NULL and the empty reference (all zeroes).
pub fn ref_value(f: &FieldDesc, rec: &[u8]) -> Option<Id> {
    match Value::decode(f, rec) {
        Value::Bin(b) if b.len() == 16 && b.iter().any(|&x| x != 0) => b.try_into().ok(),
        _ => None,
    }
}

/// Calls `each(slot, record)` for every live record of the table, reading in large chunks.
/// Unreadable chunks are skipped. `step` is called with the bytes read so far of this table.
pub fn scan(
    db: &Db,
    t: &Table,
    mut step: impl FnMut(u64) -> bool,
    mut each: impl FnMut(u64, &[u8]),
) -> Result<()> {
    let Some(d) = &t.data else { return Ok(()) };
    let rl = t.desc.record_len as u64;
    let total = t.slots();
    let chunk = ((4 << 20) / rl).max(1);
    let mut buf = Vec::new();
    let mut s = 1u64;
    while s < total {
        let n = chunk.min(total - s);
        buf.resize((n * rl) as usize, 0);
        if d.read_at(db, s * rl, &mut buf).is_ok() {
            for k in 0..n {
                let rec = &buf[(k * rl) as usize..((k + 1) * rl) as usize];
                if !Table::is_deleted(rec) {
                    each(s + k, rec);
                }
            }
        } else {
            // a damaged page: read record by record to keep what is readable
            let mut one = Vec::new();
            for k in 0..n {
                if t.read_slot(db, s + k, &mut one).is_ok() && !Table::is_deleted(&one) {
                    each(s + k, &one);
                }
            }
        }
        s += n;
        if !step(s * rl) {
            return Err(Cancelled.into());
        }
    }
    Ok(())
}

/// Bytes of record data of a table (for progress).
fn data_len(t: &Table) -> u64 {
    t.data.as_ref().map_or(0, |d| d.len)
}

/// Every record that has its own reference: reference → (table index, slot).
#[derive(Default)]
pub struct RefIndex {
    map: HashMap<Id, (u32, u64)>,
    /// Tables with own references (catalogs, documents, enums, charts…).
    pub tables: Vec<usize>,
}

impl RefIndex {
    /// Reads `_IDRREF` of every live record of every table that has it.
    pub fn build(db: &Db, p: &dyn Progress) -> Result<RefIndex> {
        let owners: Vec<(usize, usize)> = db
            .tables
            .iter()
            .enumerate()
            .filter(|(_, d)| !is_change_table(&d.name))
            .filter_map(|(i, d)| {
                d.fields
                    .iter()
                    .position(|f| is_own_id(f) && is_ref_field(f))
                    .map(|k| (i, k))
            })
            .collect();
        let mut opened = Vec::new();
        let mut total = 0u64;
        for &(i, k) in &owners {
            let t = Table::open(db, i);
            total += data_len(&t);
            opened.push((i, k, t));
        }
        let mut done = 0u64;
        let mut ix = RefIndex {
            map: HashMap::new(),
            tables: owners.iter().map(|o| o.0).collect(),
        };
        for (i, k, t) in &opened {
            let f = &t.desc.fields[*k];
            scan(
                db,
                t,
                |n| p.step(done + n, total),
                |slot, rec| {
                    if let Some(id) = ref_value(f, rec) {
                        // the first owner wins: a repeated id must not move a reference to another table
                        ix.map.entry(id).or_insert((*i as u32, slot));
                    }
                },
            )?;
            done += data_len(t);
        }
        p.step(total, total);
        Ok(ix)
    }

    /// The record a reference points to: (table index, slot).
    pub fn find(&self, id: &Id) -> Option<(usize, u64)> {
        self.map.get(id).map(|&(t, s)| (t as usize, s))
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}

/// One place where a record is used.
#[derive(Debug, Clone, PartialEq)]
pub struct Usage {
    pub table: usize,
    pub field: usize,
    pub slot: u64,
}

/// Every record of the base that refers to `id` (its own `_IDRREF` excluded). Stops after `limit` places;
/// the second result tells whether more were left out.
pub fn where_used(db: &Db, id: &Id, limit: usize, p: &dyn Progress) -> Result<(Vec<Usage>, bool)> {
    let users: Vec<(usize, Vec<usize>)> = db
        .tables
        .iter()
        .enumerate()
        .filter_map(|(i, d)| {
            let f: Vec<usize> = d
                .fields
                .iter()
                .enumerate()
                .filter(|(_, f)| is_ref_field(f) && (!is_own_id(f) || is_change_table(&d.name)))
                .map(|(k, _)| k)
                .collect();
            (!f.is_empty()).then_some((i, f))
        })
        .collect();
    let opened: Vec<(usize, Vec<usize>, Table)> = users
        .into_iter()
        .map(|(i, f)| (i, f, Table::open(db, i)))
        .collect();
    let total: u64 = opened.iter().map(|o| data_len(&o.2)).sum();
    let mut done = 0u64;
    let mut out = Vec::new();
    let mut more = false;
    for (i, fields, t) in &opened {
        let r = scan(
            db,
            t,
            |n| p.step(done + n, total),
            |slot, rec| {
                for &k in fields {
                    let f = &t.desc.fields[k];
                    // compare in place: no allocation per field
                    let o = f.offset as usize + f.nullable as usize;
                    if (!f.nullable || rec[f.offset as usize] != 0)
                        && rec.get(o..o + 16) == Some(&id[..])
                    {
                        if out.len() < limit {
                            out.push(Usage {
                                table: *i,
                                field: k,
                                slot,
                            });
                        } else {
                            more = true;
                        }
                    }
                }
            },
        );
        r?;
        done += data_len(t);
    }
    p.step(total, total);
    Ok((out, more))
}

/// A link between tables found in the records: field `field` of table `from` refers to records of `to`.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub from: usize,
    pub field: usize,
    pub to: usize,
    /// References seen in the sampled records.
    pub hits: u32,
}

/// Links between tables, from the first `sample` live records of every table. A field of a composite type
/// gives several links.
pub fn links(db: &Db, ix: &RefIndex, sample: usize, p: &dyn Progress) -> Result<Vec<Link>> {
    let mut out: HashMap<(usize, usize, usize), u32> = HashMap::new();
    let n = db.tables.len() as u64;
    let mut buf = Vec::new();
    for (i, d) in db.tables.iter().enumerate() {
        if !p.step(i as u64, n) {
            return Err(Cancelled.into());
        }
        let fields: Vec<usize> = d
            .fields
            .iter()
            .enumerate()
            .filter(|(_, f)| is_ref_field(f) && !is_own_id(f))
            .map(|(k, _)| k)
            .collect();
        if fields.is_empty() {
            continue;
        }
        let t = Table::open(db, i);
        let mut seen = 0;
        for slot in 1..t.slots() {
            if seen >= sample || t.read_slot(db, slot, &mut buf).is_err() {
                break;
            }
            if Table::is_deleted(&buf) {
                continue;
            }
            seen += 1;
            for &k in &fields {
                if let Some((to, _)) =
                    ref_value(&t.desc.fields[k], &buf).and_then(|id| ix.find(&id))
                {
                    *out.entry((i, k, to)).or_default() += 1;
                }
            }
        }
    }
    p.step(n, n);
    let mut v: Vec<Link> = out
        .into_iter()
        .map(|((from, field, to), hits)| Link {
            from,
            field,
            to,
            hits,
        })
        .collect();
    v.sort_by_key(|l| (l.from, l.field, l.to));
    Ok(v)
}

/// A short presentation of a record for people: «Наименование», «Код», «№ Номер от Дата», else the slot.
pub fn presentation(db: &Db, t: &Table, slot: u64) -> String {
    let mut buf = Vec::new();
    if t.read_slot(db, slot, &mut buf).is_err() {
        return format!("запись {slot}");
    }
    let get = |name: &str| {
        t.desc
            .field_index(name)
            .map(|k| t.full_text(db, &Value::decode(&t.desc.fields[k], &buf)))
            .filter(|s| !s.trim().is_empty())
    };
    if let Some(d) = get("_DESCRIPTION") {
        return d.trim().to_string();
    }
    if let Some(n) = get("_NUMBER") {
        let date = get("_DATE_TIME")
            .map(|d| format!(" от {d}"))
            .unwrap_or_default();
        return format!("№ {}{date}", n.trim());
    }
    if let Some(c) = get("_CODE") {
        return c.trim().to_string();
    }
    if let Some(o) = get("_ENUMORDER") {
        return format!("значение {o}");
    }
    format!("запись {slot}")
}
