//! Builder of small synthetic .1CD files for tests and benchmarks (new files only; the reader
//! itself never writes). Follows docs/FORMAT.md.
#![allow(dead_code)]
use std::io::Write;
use std::path::Path;

pub struct TableSpec {
    /// Description text exactly as stored, with `{"Files",D,B,I}` written as `@FILES@`.
    pub desc: String,
    /// Records (each `record_len` bytes), slot 0 excluded — it is added by the builder.
    pub records: Vec<Vec<u8>>,
    pub record_len: usize,
    /// Blob storage content (256-byte blocks, block 0 unused) or empty.
    pub blob: Vec<u8>,
}

pub struct Builder {
    pub ps: usize,
    pub v838: bool,
    pages: Vec<Vec<u8>>,
}

fn put32(b: &mut [u8], o: usize, v: u32) {
    b[o..o + 4].copy_from_slice(&v.to_le_bytes());
}

/// Blob storage: appends `data` as a chain of blocks, returns the first block index.
pub fn add_blob(store: &mut Vec<u8>, data: &[u8]) -> u32 {
    if store.is_empty() {
        store.resize(256, 0);
    }
    let first = (store.len() / 256) as u32;
    let chunks: Vec<&[u8]> = if data.is_empty() { vec![&[][..]] } else { data.chunks(250).collect() };
    for (i, c) in chunks.iter().enumerate() {
        let mut b = [0u8; 256];
        let next = if i + 1 < chunks.len() { first + i as u32 + 1 } else { 0 };
        put32(&mut b, 0, next);
        b[4..6].copy_from_slice(&(c.len() as u16).to_le_bytes());
        b[6..6 + c.len()].copy_from_slice(c);
        store.extend_from_slice(&b);
    }
    first
}

impl Builder {
    pub fn new(v838: bool, ps: usize) -> Builder {
        let ps = if v838 { ps } else { 4096 };
        Builder { ps, v838, pages: vec![vec![0; ps]; 3] }
    }

    fn alloc(&mut self) -> u32 {
        self.pages.push(vec![0; self.ps]);
        (self.pages.len() - 1) as u32
    }

    /// Writes an object; `at` = header page to use (for the root), otherwise a new one.
    pub fn put_object(&mut self, data: &[u8], at: Option<u32>) -> u32 {
        let ps = self.ps;
        let hp = at.unwrap_or_else(|| self.alloc());
        let mut dp = Vec::new();
        for c in data.chunks(ps) {
            let p = self.alloc();
            self.pages[p as usize][..c.len()].copy_from_slice(c);
            dp.push(p);
        }
        let mut h = vec![0u8; ps];
        if self.v838 {
            h[0] = 0x1C;
            h[1] = 0xFD;
            h[16..24].copy_from_slice(&(data.len() as u64).to_le_bytes());
            let direct = (ps - 24) / 4;
            if dp.len() <= direct {
                for (i, p) in dp.iter().enumerate() {
                    put32(&mut h, 24 + i * 4, *p);
                }
            } else {
                h[2] = 1; // fatlevel 1
                for (k, c) in dp.chunks(ps / 4).enumerate() {
                    let ap = self.alloc();
                    for (i, p) in c.iter().enumerate() {
                        put32(&mut self.pages[ap as usize], i * 4, *p);
                    }
                    put32(&mut h, 24 + k * 4, ap);
                }
            }
        } else {
            h[..8].copy_from_slice(b"1CDBOBV8");
            put32(&mut h, 8, data.len() as u32);
            for (k, c) in dp.chunks(1024).enumerate() {
                let ap = self.alloc();
                for (i, p) in c.iter().enumerate() {
                    put32(&mut self.pages[ap as usize], i * 4, *p);
                }
                put32(&mut h, 20 + k * 4, ap);
            }
        }
        self.pages[hp as usize] = h;
        hp
    }

    pub fn finish(mut self, tables: Vec<TableSpec>, path: &Path) {
        let mut descs: Vec<String> = Vec::new();
        for t in tables {
            let mut data = vec![0u8; t.record_len]; // slot 0: free-list header
            for r in &t.records {
                assert_eq!(r.len(), t.record_len);
                data.extend_from_slice(r);
            }
            let d = self.put_object(&data, None);
            let b = if t.blob.is_empty() { 0 } else { self.put_object(&t.blob, None) };
            descs.push(t.desc.replace("@FILES@", &format!("{{\"Files\",{d},{b},0}}")));
        }
        let mut root = vec![0u8; 36 + descs.len() * 4];
        root[..5].copy_from_slice(b"ru_RU");
        put32(&mut root, 32, descs.len() as u32);
        if self.v838 {
            // the root object is a blob storage: blob 1 = root, then the descriptions (UTF-8)
            let mut idx = 1 + root.len().div_ceil(250) as u32;
            for (i, d) in descs.iter().enumerate() {
                put32(&mut root, 36 + i * 4, idx);
                idx += d.len().max(1).div_ceil(250) as u32;
            }
            let mut store = Vec::new();
            assert_eq!(add_blob(&mut store, &root), 1);
            for d in &descs {
                add_blob(&mut store, d.as_bytes());
            }
            self.put_object(&store, Some(2));
        } else {
            // 8.2.14: the root lists pages of description objects (UTF-16LE)
            for (i, d) in descs.iter().enumerate() {
                let u: Vec<u8> = d.encode_utf16().flat_map(|c| c.to_le_bytes()).collect();
                let p = self.put_object(&u, None);
                put32(&mut root, 36 + i * 4, p);
            }
            self.put_object(&root, Some(2));
        }
        let n = self.pages.len() as u32;
        let h = &mut self.pages[0];
        h[..8].copy_from_slice(b"1CDBMSV8");
        h[8..12].copy_from_slice(if self.v838 { &[8, 3, 8, 0] } else { &[8, 2, 14, 0] });
        put32(h, 12, n);
        if self.v838 {
            let ps = self.ps as u32;
            put32(h, 20, ps);
            self.pages[1][0] = 0x1C;
            self.pages[1][1] = 0xFF;
        }
        let mut f = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
        for p in &self.pages {
            f.write_all(p).unwrap();
        }
        f.flush().unwrap();
    }
}

// ---------- record encoding ----------

pub fn bcd(value: &str, length: usize) -> Vec<u8> {
    // value: optional '-' and exactly `length` digits (no point)
    let neg = value.starts_with('-');
    let digits = value.trim_start_matches('-');
    assert_eq!(digits.len(), length);
    let mut nibs = vec![if neg { 0u8 } else { 1 }];
    nibs.extend(digits.bytes().map(|c| c - b'0'));
    while nibs.len() < (length + 2) / 2 * 2 {
        nibs.push(0);
    }
    nibs.chunks(2).map(|c| c[0] << 4 | c[1]).collect()
}

pub fn date(s: &str) -> Vec<u8> {
    // "YYYYMMDDhhmmss"
    s.as_bytes().chunks(2).map(|c| (c[0] - b'0') << 4 | (c[1] - b'0')).collect()
}

pub fn nvc(s: &str, len: usize) -> Vec<u8> {
    let u: Vec<u16> = s.encode_utf16().collect();
    let mut b = (u.len() as u16).to_le_bytes().to_vec();
    b.extend(u.iter().flat_map(|c| c.to_le_bytes()));
    b.resize(2 + len * 2, 0);
    b
}

pub fn utf16(s: &str) -> Vec<u8> {
    s.encode_utf16().flat_map(|c| c.to_le_bytes()).collect()
}

pub const GOODS_DESC: &str = "{\"_Reference7\",0,\n{\"Fields\",\n{\"_IDRREF\",\"B\",0,16,0,\"CS\"},\n{\"_VERSION\",\"RV\",0,0,0,\"CS\"},\n\
{\"_DESCRIPTION\",\"NVC\",0,20,0,\"CI\"},\n{\"_FLD8\",\"N\",1,10,2,\"CS\"},\n{\"_FLD9\",\"DT\",0,0,0,\"CS\"},\n\
{\"_MARKED\",\"L\",0,0,0,\"CS\"},\n{\"_FLD10\",\"NT\",0,0,0,\"CI\"}\n},\n{\"Indexes\",\n{\"_REFERENCE7_1\",1,{\"_IDRREF\",16}}\n},\n\
{\"Recordlock\",\"0\"},\n@FILES@\n}";
pub const GOODS_LEN: usize = 1 + 16 + 16 + 42 + 7 + 7 + 1 + 8;

/// One record of the `_Reference7` table. `qty`: None = NULL, else sign + 10 digits (2 after the point).
#[allow(clippy::too_many_arguments)] // test fixture: one argument per column of the record
pub fn goods_record(
    blob: &mut Vec<u8>,
    n: u32,
    name: &str,
    qty: Option<&str>,
    dt: &str,
    marked: bool,
    note: &str,
    deleted: bool,
) -> Vec<u8> {
    let mut r = vec![if deleted { 1u8 } else { 0 }];
    for v in [1u32, n, 0, 0] {
        r.extend_from_slice(&v.to_le_bytes()); // _VERSION comes first in a record
    }
    let mut id = [0u8; 16];
    id[12..16].copy_from_slice(&n.to_be_bytes());
    r.extend_from_slice(&id);
    r.extend(nvc(name, 20));
    match qty {
        Some(q) => {
            r.push(1);
            r.extend(bcd(q, 10));
        }
        None => r.extend([0u8; 7]),
    }
    r.extend(date(dt));
    r.push(marked as u8);
    if note.is_empty() {
        r.extend([0u8; 8]);
    } else {
        let u = utf16(note);
        let idx = add_blob(blob, &u);
        r.extend_from_slice(&idx.to_le_bytes());
        r.extend_from_slice(&(u.len() as u32).to_le_bytes());
    }
    assert_eq!(r.len(), GOODS_LEN);
    r
}

pub fn goods_table(count: u32) -> TableSpec {
    let mut blob = Vec::new();
    let mut records = Vec::new();
    for n in 1..=count {
        let name = match n {
            1 => "Кольцо золотое".to_string(),
            2 => "Серьги \"Весна\"".to_string(),
            // not only Russian letters: currency sign, arrow, Chinese, Uzbek (Latin and Cyrillic)
            6 => "₽ → 戒指 oʻzbek ўқғҳ".to_string(),
            _ => format!("Товар {n}"),
        };
        let qty = match n {
            1 => Some("0000001250".to_string()),
            2 => Some("-0000000305".to_string()),
            3 => None,
            _ => Some(format!("{:010}", n as u64 * 100)),
        };
        let note = if n == 1 { "Длинное примечание. ".repeat(40) } else { String::new() };
        records.push(goods_record(&mut blob, n, &name, qty.as_deref(), "20261210083000", n == 2, &note, n == 4));
    }
    TableSpec { desc: GOODS_DESC.into(), records, record_len: GOODS_LEN, blob }
}

pub const FILES_FIELDS: &str = "{\"Fields\",\n{\"FILENAME\",\"NVC\",0,128,0,\"CI\"},\n{\"CREATION\",\"DT\",0,0,0,\"CS\"},\n\
{\"MODIFIED\",\"DT\",0,0,0,\"CS\"},\n{\"ATTRIBUTES\",\"N\",0,5,0,\"CS\"},\n{\"DATASIZE\",\"N\",0,20,0,\"CS\"},\n\
{\"BINARYDATA\",\"I\",0,0,0,\"CS\"},\n{\"PARTNO\",\"N\",0,10,0,\"CS\"}\n}";
pub const FILES_LEN: usize = 1 + 258 + 7 + 7 + 3 + 11 + 8 + 6;

pub fn deflate(d: &[u8]) -> Vec<u8> {
    let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
    e.write_all(d).unwrap();
    e.finish().unwrap()
}

/// A files-table (CONFIG, PARAMS): (name, stored bytes, part number).
pub fn files_table(name: &str, files: &[(&str, Vec<u8>, u32)]) -> TableSpec {
    let mut blob = Vec::new();
    let mut records = Vec::new();
    for (fname, data, part) in files {
        let mut r = vec![0u8];
        r.extend(nvc(fname, 128));
        r.extend(date("20261201120000"));
        r.extend(date("20261202130000"));
        r.extend(bcd("00000", 5));
        r.extend(bcd(&format!("{:020}", data.len()), 20));
        let idx = add_blob(&mut blob, data);
        r.extend_from_slice(&idx.to_le_bytes());
        r.extend_from_slice(&(data.len() as u32).to_le_bytes());
        r.extend(bcd(&format!("{part:010}"), 10));
        assert_eq!(r.len(), FILES_LEN);
        records.push(r);
    }
    TableSpec {
        desc: format!("{{\"{name}\",0,\n{FILES_FIELDS},\n{{\"Indexes\"}},\n{{\"Recordlock\",\"0\"}},\n@FILES@\n}}"),
        records,
        record_len: FILES_LEN,
        blob,
    }
}

pub const OBJ: &str = "aaaaaaaa-0000-0000-0000-000000000001";
pub const ATTR: &str = "aaaaaaaa-0000-0000-0000-000000000002";
pub const TEXTF: &str = "aaaaaaaa-0000-0000-0000-000000000003";

/// A base with `_Reference7` (count records), CONFIG and PARAMS (DBNames).
pub fn sample(path: &Path, v838: bool, ps: usize, count: u32) {
    let dbnames = format!(
        "\u{feff}{{3,{{3,{{{OBJ},\"Reference\",7}},{{{ATTR},\"Fld\",8}},{{{TEXTF},\"Fld\",10}}}}}}"
    );
    let obj = format!(
        "\u{feff}{{1,{{1,0,{OBJ}}},\"Товары\",{{0,0,{ATTR}}},\"Количество\",{{0,0,{TEXTF}}},\"Примечание\"}}"
    );
    let big = deflate(&vec![b'x'; 3000]);
    let (p0, p1) = big.split_at(big.len() / 2);
    let config = files_table(
        "CONFIG",
        &[
            (OBJ, deflate(obj.as_bytes()), 0),
            ("root", deflate(format!("\u{feff}{{2,{OBJ},}}").as_bytes()), 0),
            ("version", deflate(b"\xEF\xBB\xBF{{216,0,{80313,0}}}"), 0),
            ("big.0", p1.to_vec(), 1),
            ("big.0", p0.to_vec(), 0),
        ],
    );
    let params = files_table("PARAMS", &[("DBNames", deflate(dbnames.as_bytes()), 0)]);
    Builder::new(v838, ps).finish(vec![config, params, goods_table(count)], path);
}

pub fn tmp(name: &str) -> std::path::PathBuf {
    let d = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tmp/tests");
    std::fs::create_dir_all(&d).unwrap();
    d.join(name)
}
