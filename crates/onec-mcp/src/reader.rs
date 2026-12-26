//! .1CD file bases without 1C (crate onec-1cd), as `1studio-cli read` does: never writes to the base;
//! `save_cf` and `export_table` write only a new file the caller named.

use std::path::Path;

use anyhow::{Result, anyhow};
use onec_1cd::{Db, NameMap, NoProgress, Table, check, config, export, modules};
use serde_json::{Value, json};

use crate::output;

fn open(file: &str) -> Result<Db> {
    let p = output::existing(file)?;
    Db::open(&p)
}

fn names(db: &Db, on: bool) -> Option<NameMap> {
    on.then(|| NameMap::build(db, &NoProgress).ok()).flatten()
}

/// The table by its name in the file (`_Reference7`, case ignored), else by its 1C name (`Справочник.Товары`).
fn table_index(db: &Db, name: &str) -> Result<usize> {
    if let Some(i) = db.table_index(name) {
        return Ok(i);
    }
    let nm = NameMap::build(db, &NoProgress).unwrap_or_default();
    let want = name.to_lowercase();
    db.tables
        .iter()
        .position(|t| {
            nm.table_title(&t.name)
                .is_some_and(|n| n.to_lowercase() == want)
        })
        .ok_or_else(|| anyhow!("no table {name} (see onecd_tables)"))
}

fn open_table(db: &Db, name: &str) -> Result<Table> {
    Ok(Table::open(db, table_index(db, name)?))
}

/// Format, page size and count, language, number of tables, warnings.
pub fn info(file: &str) -> Result<Value> {
    let db = open(file)?;
    Ok(json!({
        "format": db.version.as_str(),
        "page_size": db.page_size,
        "pages": db.page_count,
        "pages_in_file": db.pages_in_file(),
        "lang": db.lang,
        "tables": db.tables.len(),
        "warnings": db.warnings,
    }))
}

/// Tables with record slots and (with `with_names`) their 1C names; `query` filters both, case ignored.
pub fn tables(file: &str, query: &str, with_names: bool) -> Result<Value> {
    let db = open(file)?;
    let nm = names(&db, with_names);
    let q = query.to_lowercase();
    let mut out = Vec::new();
    for i in 0..db.tables.len() {
        let t = Table::open(&db, i);
        let title = nm
            .as_ref()
            .and_then(|m| m.table_title(t.name()))
            .unwrap_or_default();
        if q.is_empty() || t.name().to_lowercase().contains(&q) || title.to_lowercase().contains(&q)
        {
            out.push(json!({"name": t.name(), "records": t.record_slots(), "title": title}));
        }
    }
    Ok(Value::Array(out))
}

/// Fields (with 1C names), indexes, record length of a table.
pub fn schema(file: &str, table: &str) -> Result<Value> {
    let db = open(file)?;
    let t = open_table(&db, table)?;
    let nm = names(&db, true);
    let fields: Vec<Value> = t
        .desc
        .fields
        .iter()
        .map(|f| {
            json!({
                "name": f.name,
                "title": nm.as_ref().and_then(|m| m.field_title(&f.name)).unwrap_or_default(),
                "type": f.ftype.code(),
                "length": f.length,
                "precision": f.precision,
                "nullable": f.nullable,
            })
        })
        .collect();
    let indexes: Vec<&str> = t.desc.indexes.iter().map(|i| i.name.as_str()).collect();
    Ok(json!({
        "name": t.name(),
        "title": nm.as_ref().and_then(|m| m.table_title(t.name())).unwrap_or_default(),
        "record_len": t.desc.record_len,
        "slots": t.slots(),
        "fields": fields,
        "indexes": indexes,
    }))
}

/// Live records of a table (slot and field → text), optionally only those containing `find`.
pub fn rows(file: &str, table: &str, find: &str, limit: usize) -> Result<Value> {
    let db = open(file)?;
    let t = open_table(&db, table)?;
    let (live, unreadable) = t.live_slots(&db, &NoProgress)?;
    let found = if find.is_empty() {
        live
    } else {
        t.search(&db, &live, find, true, &NoProgress)?
    };
    let mut buf = Vec::new();
    let mut rows = Vec::new();
    for &s in found.iter().take(limit) {
        t.read_slot(&db, s, &mut buf)?;
        let vals = t.decode(&buf);
        let cells: serde_json::Map<String, Value> = t
            .desc
            .fields
            .iter()
            .zip(&vals)
            .map(|(f, v)| (f.name.clone(), Value::String(t.cell_text(&db, v, 200))))
            .collect();
        rows.push(json!({"slot": s, "values": cells}));
    }
    Ok(json!({"total": found.len(), "unreadable": unreadable, "rows": rows}))
}

fn config_table(db: &Db, save: bool) -> &'static str {
    if save {
        "CONFIGSAVE"
    } else {
        config::main_table(db).unwrap_or("CONFIG")
    }
}

/// Modules of the stored configuration (`save`: the Designer's one, CONFIGSAVE), or the text of `show`.
pub fn modules(file: &str, save: bool, query: &str, show: &str) -> Result<Value> {
    let db = open(file)?;
    let table = config_table(&db, save);
    // the list of this very base file is kept in the cache
    let cache = onec_core::paths::cache_dir().join("modules");
    let mods = match onec_1cd::modcache::load_list(&db, table, &cache) {
        Some(m) => m,
        None => {
            let nm = NameMap::build(&db, &NoProgress).unwrap_or_default();
            let m = modules::list(&db, table, &nm, &NoProgress)?;
            let _ = onec_1cd::modcache::save_list(&db, table, &cache, &m);
            m
        }
    };
    if !show.is_empty() {
        let m = mods
            .iter()
            .find(|m| m.title() == show)
            .ok_or_else(|| anyhow!("no module {show} (see onecd_modules)"))?;
        return Ok(json!({"module": show, "text": modules::text(&db, table, m)?}));
    }
    let q = query.to_lowercase();
    let list: Vec<String> = mods
        .iter()
        .map(|m| m.title())
        .filter(|t| q.is_empty() || t.to_lowercase().contains(&q))
        .collect();
    Ok(json!({"table": table, "total": list.len(), "modules": list}))
}

/// Integrity check (`deep`: every record and its texts too).
pub fn check(file: &str, deep: bool) -> Result<Value> {
    let db = open(file)?;
    let r = check::check(&db, deep, &NoProgress)?;
    let issues: Vec<Value> = r
        .issues
        .iter()
        .map(|i| json!({"severity": format!("{:?}", i.severity).to_lowercase(), "table": i.table, "text": i.text}))
        .collect();
    Ok(json!({
        "errors": r.errors(),
        "tables": r.tables,
        "tables_damaged": r.tables_damaged,
        "records_checked": r.records_checked,
        "issues": issues,
    }))
}

/// The configuration stored in the base as a new .cf file `out`.
pub fn save_cf(file: &str, out: &str, save: bool) -> Result<Value> {
    let out = output::new_file(out)?;
    let db = open(file)?;
    let n = config::save_cf(&db, config_table(&db, save), &out, &NoProgress)?;
    Ok(json!({"files": n, "out": out}))
}

/// A table into a new .csv or .xlsx file `out` (by its extension), with 1C names in the header.
pub fn export_table(file: &str, table: &str, out: &str) -> Result<Value> {
    let out = output::new_file(out)?;
    let ext = Path::new(&out)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    if ext != "csv" && ext != "xlsx" {
        anyhow::bail!("out must end with .csv or .xlsx");
    }
    let db = open(file)?;
    let nm = names(&db, true);
    let t = open_table(&db, table)?;
    let st = if ext == "xlsx" {
        export::to_xlsx(&db, &t, None, nm.as_ref(), &out, &NoProgress)?
    } else {
        export::to_csv(&db, &t, None, nm.as_ref(), &out, &NoProgress)?
    };
    Ok(json!({"rows": st.rows, "unreadable": st.unreadable, "out": out}))
}
