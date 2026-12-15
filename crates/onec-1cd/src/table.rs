//! Records of a table: random access by slot, live-record index, blobs, search.
use crate::db::{Db, Object};
use crate::schema::{FieldType, TableDesc};
use crate::value::{self, Value};
use crate::{Cancelled, Progress};
use anyhow::{bail, Result};

/// An opened table. Slot 0 of the data object is the free-list header, records start at slot 1.
pub struct Table {
    pub desc: TableDesc,
    pub data: Option<Object>,
    pub blob: Option<Object>,
    /// Problems opening the objects (the table is still usable as far as it can be read).
    pub errors: Vec<String>,
}

impl Table {
    pub fn open(db: &Db, index: usize) -> Table {
        let desc = db.tables[index].clone();
        let mut errors = Vec::new();
        let mut obj = |page: u32, what: &str| -> Option<Object> {
            if page == 0 {
                return None;
            }
            match Object::open(db, page) {
                Ok(o) => Some(o),
                Err(e) => {
                    errors.push(format!("{what}: {e:#}"));
                    None
                }
            }
        };
        let data = obj(desc.files[0], "данные");
        let blob = obj(desc.files[1], "хранилище текстов и двоичных данных");
        Table { desc, data, blob, errors }
    }

    pub fn name(&self) -> &str {
        &self.desc.name
    }

    /// Slots including slot 0 and deleted records.
    pub fn slots(&self) -> u64 {
        self.data.as_ref().map_or(0, |d| d.len / self.desc.record_len as u64)
    }

    /// Upper bound of records (deleted ones included).
    pub fn record_slots(&self) -> u64 {
        self.slots().saturating_sub(1)
    }

    pub fn read_slot(&self, db: &Db, slot: u64, buf: &mut Vec<u8>) -> Result<()> {
        let Some(d) = &self.data else { bail!("у таблицы нет данных") };
        let rl = self.desc.record_len as usize;
        buf.resize(rl, 0);
        d.read_at(db, slot * rl as u64, buf)
    }

    pub fn is_deleted(rec: &[u8]) -> bool {
        rec.first() == Some(&1)
    }

    pub fn decode(&self, rec: &[u8]) -> Vec<Value> {
        self.desc.fields.iter().map(|f| Value::decode(f, rec)).collect()
    }

    /// Reads a blob value. Texts (NT) are UTF-16LE.
    pub fn read_blob(&self, db: &Db, idx: u32) -> Result<Vec<u8>> {
        let Some(b) = &self.blob else { bail!("у таблицы нет хранилища двоичных данных") };
        b.read_blob(db, idx)
    }

    /// Full text of a value: blobs are read (texts decoded, binary data as base64).
    pub fn full_text(&self, db: &Db, v: &Value) -> String {
        match v {
            Value::Blob { idx, len, text } if *len > 0 => match self.read_blob(db, *idx) {
                Ok(b) if *text => value::utf16(&b),
                Ok(b) => {
                    use base64::Engine;
                    base64::engine::general_purpose::STANDARD.encode(b)
                }
                Err(e) => format!("[ошибка: {e:#}]"),
            },
            _ => v.display(),
        }
    }

    /// Short text for a table cell: texts are read and cut to `max` chars, binary data is a label.
    pub fn cell_text(&self, db: &Db, v: &Value, max: usize) -> String {
        match v {
            Value::Blob { idx, len, text: true } if *len > 0 => match self.read_blob(db, *idx) {
                Ok(b) => {
                    let s = value::utf16(&b[..b.len().min(max * 2 + 2)]);
                    let s: String = s.chars().take(max).map(|c| if c.is_control() { ' ' } else { c }).collect();
                    if (*len as usize) > max * 2 {
                        s + "…"
                    } else {
                        s
                    }
                }
                Err(_) => "[ошибка чтения]".into(),
            },
            _ => v.display(),
        }
    }

    /// Slots of live (not deleted) records, read in large sequential chunks.
    /// Unreadable pages are skipped and counted in the second result.
    pub fn live_slots(&self, db: &Db, p: &dyn Progress) -> Result<(Vec<u64>, u64)> {
        let Some(d) = &self.data else { return Ok((Vec::new(), 0)) };
        let rl = self.desc.record_len as u64;
        let total = self.slots();
        let mut out = Vec::new();
        let mut bad = 0u64;
        let chunk_recs = ((4 << 20) / rl).max(1);
        let mut buf = Vec::new();
        let mut s = 1u64;
        while s < total {
            let n = chunk_recs.min(total - s);
            buf.resize((n * rl) as usize, 0);
            match d.read_at(db, s * rl, &mut buf) {
                Ok(()) => {
                    for k in 0..n {
                        if buf[(k * rl) as usize] != 1 {
                            out.push(s + k);
                        }
                    }
                }
                Err(_) => {
                    // read record by record to keep what is readable
                    let mut one = Vec::new();
                    for k in 0..n {
                        match self.read_slot(db, s + k, &mut one) {
                            Ok(()) if !Table::is_deleted(&one) => out.push(s + k),
                            Ok(()) => {}
                            Err(_) => bad += 1,
                        }
                    }
                }
            }
            s += n;
            if !p.step(s, total) {
                return Err(Cancelled.into());
            }
        }
        Ok((out, bad))
    }

    /// Slots (from `slots`) whose any field contains `needle` (case-insensitive).
    /// Texts (NT) are searched only when `in_texts`.
    pub fn search(&self, db: &Db, slots: &[u64], needle: &str, in_texts: bool, p: &dyn Progress) -> Result<Vec<u64>> {
        let needle = needle.to_lowercase();
        let mut out = Vec::new();
        let mut buf = Vec::new();
        let total = slots.len() as u64;
        for (i, &s) in slots.iter().enumerate() {
            if i % 4096 == 0 && !p.step(i as u64, total) {
                return Err(Cancelled.into());
            }
            if self.read_slot(db, s, &mut buf).is_err() {
                continue;
            }
            let hit = self.desc.fields.iter().any(|f| {
                let v = Value::decode(f, &buf);
                let t = match &v {
                    Value::Blob { .. } if f.ftype == FieldType::Text && in_texts => self.full_text(db, &v),
                    Value::Blob { .. } => return false,
                    Value::Bin(b) if b.len() == 16 => {
                        let h = v.display();
                        if h.contains(&needle) {
                            return true;
                        }
                        value::ref_uuid(b).unwrap_or_default()
                    }
                    _ => v.display(),
                };
                t.to_lowercase().contains(&needle)
            });
            if hit {
                out.push(s);
            }
        }
        p.step(total, total);
        Ok(out)
    }
}
