//! Container <-> directory tree. Deflated entries are inflated; nested containers become sub-dirs.
use crate::container::format::{deflate, inflate, Container, Entry};
use anyhow::Result;
use std::fs;
use std::path::Path;

const META: &str = ".edtconv-meta";

pub fn unpack(bytes: &[u8], dir: &Path, nested: bool) -> Result<()> {
    // parse_any: a cf saved by 8.5.4 is a small 32-bit stub followed by the 64-bit container (ST-37)
    let c = Container::parse_any(bytes)?;
    fs::create_dir_all(dir)?;
    let mut meta = format!("block_size={}\nrevision={}\n", c.block_size, c.revision);
    for e in &c.entries {
        let (body, flag) = match inflate(&e.data) {
            Some(b) if !e.data.is_empty() => (b, "z"),
            _ => (e.data.clone(), "r"),
        };
        if nested && Container::is_container(&body) {
            unpack(&body, &dir.join(&e.name), true)?;
            meta += &format!("{}\t{}c\t{}\t{}\n", e.name, flag, e.created, e.modified);
        } else {
            fs::write(dir.join(&e.name), &body)?;
            meta += &format!("{}\t{}\t{}\t{}\n", e.name, flag, e.created, e.modified);
        }
    }
    fs::write(dir.join(META), meta)?;
    Ok(())
}

pub fn pack(dir: &Path) -> Result<Vec<u8>> {
    let meta = fs::read_to_string(dir.join(META))?;
    let mut lines = meta.lines();
    let bs: u32 = lines
        .next()
        .unwrap_or("")
        .trim_start_matches("block_size=")
        .parse()
        .unwrap_or(512);
    let rev: u32 = lines
        .next()
        .unwrap_or("")
        .trim_start_matches("revision=")
        .parse()
        .unwrap_or(0);
    let mut entries = Vec::new();
    for l in lines {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() < 4 {
            continue;
        }
        let p = dir.join(f[0]);
        let body = if f[1].ends_with('c') {
            pack(&p)?
        } else {
            fs::read(&p)?
        };
        let data = if f[1].starts_with('z') {
            deflate(&body)
        } else {
            body
        };
        entries.push(Entry {
            name: f[0].into(),
            created: f[2].parse()?,
            modified: f[3].parse()?,
            data,
        });
    }
    Ok(Container {
        block_size: bs,
        revision: rev,
        entries,
    }
    .serialize())
}
