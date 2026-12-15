//! Export of table records to CSV (UTF-8 with BOM, «;») and Excel (.xlsx), and salvage of a whole base.
use crate::db::Db;
use crate::names::NameMap;
use crate::table::Table;
use crate::value::Value;
use crate::{Cancelled, Progress};
use anyhow::{Context, Result};
use std::io::Write;
use std::path::Path;

/// Excel's row limit (header row excluded).
pub const XLSX_ROWS: u64 = 1_048_575;

pub struct ExportStats {
    pub rows: u64,
    pub unreadable: u64,
}

/// Column titles: raw names, or "1C name (raw)" when a name map is given.
pub fn headers(t: &Table, names: Option<&NameMap>) -> Vec<String> {
    t.desc
        .fields
        .iter()
        .map(|f| match names.and_then(|n| n.field_title(&f.name)) {
            Some(n) => format!("{n} ({})", f.name),
            None => f.name.clone(),
        })
        .collect()
}

/// Rows to export: `slots` if given (a search result), otherwise all live records.
fn for_each_row(
    db: &Db,
    t: &Table,
    slots: Option<&[u64]>,
    p: &dyn Progress,
    mut f: impl FnMut(&[Value]) -> Result<()>,
) -> Result<ExportStats> {
    let mut st = ExportStats { rows: 0, unreadable: 0 };
    let mut buf = Vec::new();
    let all: Vec<u64>;
    let slots = match slots {
        Some(s) => s,
        None => {
            all = (1..t.slots()).collect();
            &all
        }
    };
    let total = slots.len() as u64;
    for (i, &s) in slots.iter().enumerate() {
        if i % 4096 == 0 && !p.step(i as u64, total) {
            return Err(Cancelled.into());
        }
        if t.read_slot(db, s, &mut buf).is_err() {
            st.unreadable += 1;
            continue;
        }
        if Table::is_deleted(&buf) {
            continue;
        }
        f(&t.decode(&buf))?;
        st.rows += 1;
    }
    p.step(total, total);
    Ok(st)
}

fn csv_field(s: &str) -> String {
    if s.contains([';', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

pub fn to_csv(
    db: &Db,
    t: &Table,
    slots: Option<&[u64]>,
    names: Option<&NameMap>,
    path: &Path,
    p: &dyn Progress,
) -> Result<ExportStats> {
    let f = std::fs::File::create(path).with_context(|| format!("не создаётся {}", path.display()))?;
    let mut w = std::io::BufWriter::with_capacity(1 << 20, f);
    w.write_all(b"\xEF\xBB\xBF")?;
    let h: Vec<String> = headers(t, names).iter().map(|s| csv_field(s)).collect();
    writeln!(w, "{}", h.join(";"))?;
    let st = for_each_row(db, t, slots, p, |vals| {
        let line: Vec<String> = vals.iter().map(|v| csv_field(&t.full_text(db, v))).collect();
        writeln!(w, "{}", line.join(";"))?;
        Ok(())
    })?;
    w.flush()?;
    Ok(st)
}

/// Excel: one sheet per 1 048 575 rows; numbers as numbers, texts cut to Excel's 32 767 chars.
pub fn to_xlsx(
    db: &Db,
    t: &Table,
    slots: Option<&[u64]>,
    names: Option<&NameMap>,
    path: &Path,
    p: &dyn Progress,
) -> Result<ExportStats> {
    use rust_xlsxwriter::{Format, Workbook};
    let mut wb = Workbook::new();
    let bold = Format::new().set_bold();
    let h = headers(t, names);
    let mut sheet_no = 0;
    let mut row: u32 = 0;
    let new_sheet = |wb: &mut Workbook, n: usize| -> Result<()> {
        let ws = wb.add_worksheet_with_constant_memory()?;
        ws.set_name(format!("Лист{}", n + 1))?;
        for (c, s) in h.iter().enumerate() {
            ws.write_string_with_format(0, c as u16, s, &bold)?;
        }
        Ok(())
    };
    new_sheet(&mut wb, 0)?;
    let st = for_each_row(db, t, slots, p, |vals| {
        if row as u64 >= XLSX_ROWS {
            sheet_no += 1;
            row = 0;
            new_sheet(&mut wb, sheet_no)?;
        }
        let ws = wb.worksheet_from_index(sheet_no)?;
        row += 1;
        for (c, v) in vals.iter().enumerate() {
            let c = c as u16;
            match v {
                Value::Null => {}
                Value::Num(n) => match n.parse::<f64>() {
                    Ok(x) if n.len() <= 15 => {
                        ws.write_number(row, c, x)?;
                    }
                    _ => {
                        ws.write_string(row, c, n)?;
                    }
                },
                Value::Bool(b) => {
                    ws.write_boolean(row, c, *b)?;
                }
                _ => {
                    let s = t.full_text(db, v);
                    let s: String = if s.chars().count() > 32767 { s.chars().take(32767).collect() } else { s };
                    ws.write_string(row, c, s)?;
                }
            }
        }
        Ok(())
    })?;
    wb.save(path).with_context(|| format!("не сохраняется {}", path.display()))?;
    Ok(st)
}

/// Salvage: every table with records → `<dir>/<table>.csv`; unreadable records are skipped.
/// Returns a text report.
pub fn salvage(db: &Db, dir: &Path, names: Option<&NameMap>, p: &dyn Progress) -> Result<String> {
    std::fs::create_dir_all(dir)?;
    let mut rep = String::new();
    let total = db.tables.len() as u64;
    let (mut ok, mut bad) = (0, 0);
    for ti in 0..db.tables.len() {
        if !p.step(ti as u64, total) {
            return Err(Cancelled.into());
        }
        let t = Table::open(db, ti);
        for e in &t.errors {
            rep += &format!("{}: {e}\n", t.name());
        }
        if t.record_slots() == 0 {
            continue;
        }
        let path = dir.join(format!("{}.csv", t.name()));
        match to_csv(db, &t, None, names, &path, &crate::NoProgress) {
            Ok(st) => {
                ok += 1;
                if st.unreadable > 0 {
                    bad += 1;
                    rep += &format!("{}: сохранено {} записей, не прочитано {}\n", t.name(), st.rows, st.unreadable);
                }
            }
            Err(e) => {
                bad += 1;
                rep += &format!("{}: {e:#}\n", t.name());
            }
        }
    }
    p.step(total, total);
    Ok(format!("Сохранено таблиц: {ok}, с потерями или ошибками: {bad}.\n{rep}"))
}
