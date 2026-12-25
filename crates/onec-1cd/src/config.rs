//! Stored configuration: tables CONFIG / CONFIGSAVE / PARAMS / FILES hold files
//! {FILENAME, CREATION, MODIFIED, ATTRIBUTES, DATASIZE, BINARYDATA, PARTNO}.
//! A .cf is a v8 container whose entries are those files with their stored (deflated) bytes as-is.
use crate::db::Db;
use crate::table::Table;
use crate::value::Value;
use crate::{Cancelled, Progress};
use anyhow::{anyhow, bail, Context, Result};
use std::collections::BTreeMap;
use std::io::{Read, Write};

pub struct StoredFile {
    pub name: String,
    pub created: [u16; 6],
    pub modified: [u16; 6],
    /// Stored bytes, parts joined by PARTNO.
    pub data: Vec<u8>,
}

impl StoredFile {
    /// Data inflated if it is raw-deflated, as stored otherwise.
    pub fn inflated(&self) -> Vec<u8> {
        inflate(&self.data).unwrap_or_else(|| self.data.clone())
    }
}

pub fn inflate(d: &[u8]) -> Option<Vec<u8>> {
    let mut o = Vec::new();
    flate2::read::DeflateDecoder::new(d)
        .read_to_end(&mut o)
        .ok()?;
    Some(o)
}

/// Names of the files of a files-table, without reading data.
pub fn list_files(db: &Db, table: &str) -> Result<Vec<String>> {
    read_files_filtered(db, table, |_| false, &crate::NoProgress)
        .map(|v| v.into_iter().map(|f| f.name).collect())
}

/// The table that holds the configuration: CONFIG, or CONFIGSAVE when CONFIG has no `root`. That happens
/// when the designer's configuration was saved but the database configuration was not (yet) updated, or the
/// update stopped halfway: then CONFIG is empty while CONFIGSAVE has everything. None for an empty base.
pub fn main_table(db: &Db) -> Option<&'static str> {
    ["CONFIG", "CONFIGSAVE"]
        .into_iter()
        .find(|t| db.table_index(t).is_some() && read_file(db, t, "root").ok().flatten().is_some())
}

/// Reads all files of a files-table (CONFIG, CONFIGSAVE, PARAMS, FILES).
pub fn read_files(db: &Db, table: &str, p: &dyn Progress) -> Result<Vec<StoredFile>> {
    read_files_filtered(db, table, |_| true, p)
}

/// Reads one file by name.
pub fn read_file(db: &Db, table: &str, name: &str) -> Result<Option<StoredFile>> {
    let v = read_files_filtered(
        db,
        table,
        |n| n.eq_ignore_ascii_case(name),
        &crate::NoProgress,
    )?;
    Ok(v.into_iter()
        .find(|f| f.name.eq_ignore_ascii_case(name) && !f.data.is_empty()))
}

/// `want(name)` decides whether data is read; names are always returned.
pub fn read_files_filtered(
    db: &Db,
    table: &str,
    want: impl Fn(&str) -> bool,
    p: &dyn Progress,
) -> Result<Vec<StoredFile>> {
    let ti = db
        .table_index(table)
        .ok_or_else(|| anyhow!("в базе нет таблицы {table}"))?;
    let t = Table::open(db, ti);
    if let Some(e) = t.errors.first() {
        bail!("таблица {table}: {e}");
    }
    let f = |n: &str| {
        t.desc
            .field_index(n)
            .ok_or_else(|| anyhow!("в {table} нет поля {n}"))
    };
    let (fname, fcre, fmod, fdata) = (
        f("FILENAME")?,
        f("CREATION")?,
        f("MODIFIED")?,
        f("BINARYDATA")?,
    );
    let fpart = t.desc.field_index("PARTNO");
    // name -> (created, modified, parts)
    type Parts = ([u16; 6], [u16; 6], BTreeMap<u32, Vec<u8>>);
    let mut files: BTreeMap<String, Parts> = BTreeMap::new();
    let mut buf = Vec::new();
    let total = t.slots();
    for s in 1..total {
        if s % 1024 == 0 && !p.step(s, total) {
            return Err(Cancelled.into());
        }
        t.read_slot(db, s, &mut buf)
            .with_context(|| format!("{table}, запись {s}"))?;
        if Table::is_deleted(&buf) {
            continue;
        }
        let v = t.decode(&buf);
        let Value::Str(name) = &v[fname] else {
            continue;
        };
        let date = |i: usize| {
            if let Value::Date(d) = v[i] {
                d
            } else {
                [1, 1, 1, 0, 0, 0]
            }
        };
        let part = fpart
            .and_then(|i| {
                if let Value::Num(n) = &v[i] {
                    n.parse().ok()
                } else {
                    None
                }
            })
            .unwrap_or(0);
        let data = match (&v[fdata], want(name)) {
            (Value::Blob { idx, len, .. }, true) if *len > 0 => t
                .read_blob(db, *idx)
                .with_context(|| format!("{table}: файл {name}"))?,
            _ => Vec::new(),
        };
        let e = files
            .entry(name.clone())
            .or_insert((date(fcre), date(fmod), BTreeMap::new()));
        e.2.insert(part, data);
    }
    p.step(total, total);
    Ok(files
        .into_iter()
        .map(|(name, (created, modified, parts))| StoredFile {
            name,
            created,
            modified,
            data: parts.into_values().flatten().collect(),
        })
        .collect())
}

/// 1C container time: 100-µs ticks since 0001-01-01.
pub fn container_time(d: &[u16; 6]) -> u64 {
    let (y, m, day) = (
        d[0] as i64,
        d[1].clamp(1, 12) as i64,
        d[2].clamp(1, 31) as i64,
    );
    // days from civil (proleptic Gregorian), 0001-01-01 = day 0
    let yy = if m <= 2 { y - 1 } else { y };
    let era = yy.div_euclid(400);
    let yoe = yy - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days_from_0000_03_01 = era * 146097 + doe;
    let days = days_from_0000_03_01 - 306; // 0001-01-01
    let secs = days.max(0) as u64 * 86400 + d[3] as u64 * 3600 + d[4] as u64 * 60 + d[5] as u64;
    secs * 10000
}

const END: u32 = 0x7fff_ffff;

/// Writes a v8 container (.cf) with the given entries (stored bytes as-is).
pub fn write_container(out: &mut impl Write, files: &[StoredFile]) -> Result<()> {
    let block = 512usize;
    let mut buf: Vec<u8> = Vec::new();
    // header: first free block, default block size, revision, reserved
    buf.extend_from_slice(&END.to_le_bytes());
    buf.extend_from_slice(&(block as u32).to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    out.write_all(&buf)?;
    let mut pos = 16u64;
    let hdr_len = |data: usize, page: usize| -> String {
        format!("\r\n{data:08x} {page:08x} {END:08x} \r\n")
    };
    // TOC first: its size is known, so offsets can be computed before writing.
    let toc_len = files.len() * 12;
    let toc_page = toc_len.max(block);
    let mut offs = Vec::with_capacity(files.len());
    let mut p = pos + 31 + toc_page as u64;
    for f in files {
        let h = 20 + f.name.encode_utf16().count() * 2 + 4;
        let ha = p;
        p += 31 + h as u64;
        let da = p;
        p += 31 + f.data.len().max(block) as u64;
        if p > u32::MAX as u64 {
            bail!("конфигурация больше 4 ГБ не помещается в контейнер .cf");
        }
        offs.push((ha as u32, da as u32));
    }
    let mut toc = Vec::with_capacity(toc_page);
    for (ha, da) in &offs {
        toc.extend_from_slice(&ha.to_le_bytes());
        toc.extend_from_slice(&da.to_le_bytes());
        toc.extend_from_slice(&END.to_le_bytes());
    }
    toc.resize(toc_page, 0);
    out.write_all(hdr_len(toc_len, toc_page).as_bytes())?;
    out.write_all(&toc)?;
    pos += 31 + toc_page as u64;
    for f in files {
        let mut h = Vec::new();
        h.extend_from_slice(&container_time(&f.created).to_le_bytes());
        h.extend_from_slice(&container_time(&f.modified).to_le_bytes());
        h.extend_from_slice(&0u32.to_le_bytes());
        for u in f.name.encode_utf16() {
            h.extend_from_slice(&u.to_le_bytes());
        }
        h.extend_from_slice(&0u32.to_le_bytes());
        out.write_all(hdr_len(h.len(), h.len()).as_bytes())?;
        out.write_all(&h)?;
        let page = f.data.len().max(block);
        out.write_all(hdr_len(f.data.len(), page).as_bytes())?;
        out.write_all(&f.data)?;
        out.write_all(&vec![0u8; page - f.data.len()])?;
        pos += 62 + h.len() as u64 + page as u64;
    }
    debug_assert_eq!(pos, p);
    Ok(())
}

/// Saves the configuration of `table` (CONFIG = the main configuration, CONFIGSAVE = the one
/// being edited in the Designer) to a .cf file. Returns the number of files written.
pub fn save_cf(db: &Db, table: &str, path: &std::path::Path, p: &dyn Progress) -> Result<usize> {
    let files: Vec<StoredFile> = read_files(db, table, p)?
        .into_iter()
        .filter(|f| !f.data.is_empty() && f.name != "DynamicallyUpdated")
        .collect();
    if files.is_empty() {
        bail!("таблица {table} пуста: конфигурации в ней нет");
    }
    let mut w = std::io::BufWriter::new(
        std::fs::File::create(path).with_context(|| format!("не создаётся {}", path.display()))?,
    );
    write_container(&mut w, &files)?;
    w.flush()?;
    Ok(files.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn time_epoch() {
        assert_eq!(container_time(&[1, 1, 1, 0, 0, 0]), 0);
        assert_eq!(container_time(&[1, 1, 2, 0, 0, 1]), (86400 + 1) * 10000);
        // 1970-01-01 = 719162 days after 0001-01-01
        assert_eq!(
            container_time(&[1970, 1, 1, 0, 0, 0]),
            719162 * 86400 * 10000
        );
    }
    #[test]
    fn container_layout() {
        let f = StoredFile {
            name: "root".into(),
            created: [2020, 1, 1, 0, 0, 0],
            modified: [2020, 1, 1, 0, 0, 0],
            data: vec![7; 3],
        };
        let mut out = Vec::new();
        write_container(&mut out, &[f]).unwrap();
        assert_eq!(&out[16..18], b"\r\n");
        let toc = 16 + 31;
        let ha = u32::from_le_bytes(out[toc..toc + 4].try_into().unwrap()) as usize;
        let da = u32::from_le_bytes(out[toc + 4..toc + 8].try_into().unwrap()) as usize;
        assert_eq!(&out[ha..ha + 2], b"\r\n");
        assert_eq!(&out[da + 31..da + 34], &[7, 7, 7]);
        assert_eq!(out.len(), da + 31 + 512);
    }
}
