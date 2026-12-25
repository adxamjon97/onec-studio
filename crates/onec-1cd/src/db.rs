//! Pages and objects of a .1CD file.
//!
//! Page 0 is the header, page 1 the free-pages object, page 2 the root object (list of tables).
//! An object is a header page with a list of page numbers (8.3.8: direct, or through one level of
//! "allocation" pages; 8.2.14: always through allocation pages) and a byte length.
use crate::brace;
use crate::schema::TableDesc;
use anyhow::{bail, Context, Result};
use std::fs::File;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Version {
    V8_2_14,
    V8_3_8,
}

impl Version {
    pub fn as_str(self) -> &'static str {
        match self {
            Version::V8_2_14 => "8.2.14",
            Version::V8_3_8 => "8.3.8",
        }
    }
}

/// An opened database. All reads are positional, so `&Db` can be shared between threads.
pub struct Db {
    /// studio: none for sources (a folder of XML or EDT): such a Db has no tables.
    file: Option<File>,
    pub path: PathBuf,
    pub version: Version,
    pub page_size: u32,
    /// Pages declared in the header.
    pub page_count: u64,
    pub file_len: u64,
    pub lang: String,
    pub tables: Vec<TableDesc>,
    /// Problems met while reading the table list (a damaged description is skipped, not fatal).
    pub warnings: Vec<String>,
}

#[cfg(unix)]
fn read_exact_at(f: &File, buf: &mut [u8], off: u64) -> std::io::Result<()> {
    use std::os::unix::fs::FileExt;
    f.read_exact_at(buf, off)
}

#[cfg(windows)]
fn read_exact_at(f: &File, mut buf: &mut [u8], mut off: u64) -> std::io::Result<()> {
    use std::os::windows::fs::FileExt;
    while !buf.is_empty() {
        match f.seek_read(buf, off) {
            Ok(0) => return Err(std::io::ErrorKind::UnexpectedEof.into()),
            Ok(n) => {
                buf = &mut buf[n..];
                off += n as u64;
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

fn u16_at(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}
pub(crate) fn u32_at(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(b[o..o + 4].try_into().unwrap())
}
fn u64_at(b: &[u8], o: usize) -> u64 {
    u64::from_le_bytes(b[o..o + 8].try_into().unwrap())
}

impl Db {
    /// Opens the file read-only and reads the table list.
    pub fn open(path: impl AsRef<Path>) -> Result<Db> {
        let path = path.as_ref().to_path_buf();
        let file = File::open(&path).with_context(|| format!("не открывается {}", path.display()))?;
        let file_len = file.metadata()?.len();
        let mut h = [0u8; 24];
        read_exact_at(&file, &mut h, 0).context("файл короче заголовка .1CD")?;
        if &h[0..8] != b"1CDBMSV8" {
            bail!("это не файловая база 1С: нет подписи 1CDBMSV8");
        }
        let ver = format!("{}.{}.{}.{}", h[8], h[9], h[10], h[11]);
        let (version, page_size) = match ver.as_str() {
            "8.2.14.0" => (Version::V8_2_14, 4096),
            "8.3.8.0" => (Version::V8_3_8, u32_at(&h, 20)),
            _ => bail!("формат {ver} не поддерживается (поддерживаются 8.2.14 и 8.3.8)"),
        };
        if !(4096..=65536).contains(&page_size) || !page_size.is_power_of_two() {
            bail!("неверный размер страницы {page_size}");
        }
        let page_count = u32_at(&h, 12) as u64;
        let mut db = Db {
            file: Some(file),
            path,
            version,
            page_size,
            page_count,
            file_len,
            lang: String::new(),
            tables: Vec::new(),
            warnings: Vec::new(),
        };
        db.read_root()?;
        Ok(db)
    }

    /// studio: a Db for sources in `dir` (an XML dump or an EDT project): no tables, modules come from the
    /// files (see [`crate::sources`]).
    pub fn sources(dir: impl AsRef<Path>) -> Db {
        Db {
            file: None,
            path: dir.as_ref().to_path_buf(),
            version: Version::V8_3_8,
            page_size: 4096,
            page_count: 0,
            file_len: 0,
            lang: String::new(),
            tables: Vec::new(),
            warnings: Vec::new(),
        }
    }

    /// studio: this Db is a folder of sources, not a .1CD.
    pub fn is_sources(&self) -> bool {
        self.file.is_none()
    }

    /// Pages really present in the file (a truncated file has fewer than the header says).
    pub fn pages_in_file(&self) -> u64 {
        self.file_len / self.page_size as u64
    }

    pub fn read_at(&self, buf: &mut [u8], off: u64) -> Result<()> {
        let Some(f) = &self.file else { bail!("источник без файла .1CD: таблиц нет") };
        read_exact_at(f, buf, off)
            .with_context(|| format!("чтение {} байт по смещению {off:#x}", buf.len()))
    }

    pub fn read_page(&self, n: u32) -> Result<Vec<u8>> {
        self.check_page(n)?;
        let mut b = vec![0u8; self.page_size as usize];
        self.read_at(&mut b, n as u64 * self.page_size as u64)?;
        Ok(b)
    }

    fn check_page(&self, n: u32) -> Result<()> {
        let n = n as u64;
        if n >= self.pages_in_file() {
            bail!("страница {n} за концом файла ({} страниц)", self.pages_in_file());
        }
        Ok(())
    }

    fn read_root(&mut self) -> Result<()> {
        let root = Object::open(self, 2).context("корневой объект (страница 2)")?;
        let (lang, descs): (String, Vec<Result<String>>) = match self.version {
            Version::V8_3_8 => {
                let r = root.read_blob(self, 1)?;
                let (lang, ids) = parse_root(&r)?;
                (lang, ids.into_iter().map(|i| root.read_blob(self, i).map(|b| decode_text(&b))).collect())
            }
            Version::V8_2_14 => {
                let r = root.read_all(self)?;
                let (lang, ids) = parse_root(&r)?;
                let descs = ids
                    .into_iter()
                    .map(|p| Object::open(self, p).and_then(|o| o.read_all(self)).map(|b| decode_text(&b)))
                    .collect();
                (lang, descs)
            }
        };
        self.lang = lang;
        for (i, d) in descs.into_iter().enumerate() {
            match d.and_then(|t| TableDesc::parse(&t)) {
                Ok(t) => self.tables.push(t),
                Err(e) => self.warnings.push(format!("описание таблицы №{i} не читается: {e:#}")),
            }
        }
        Ok(())
    }

    /// Byte length of the object whose header is at `page` (reads only the header start).
    pub fn object_len(&self, page: u32) -> Result<u64> {
        self.check_page(page)?;
        let mut h = [0u8; 24];
        self.read_at(&mut h, page as u64 * self.page_size as u64)?;
        Ok(match self.version {
            Version::V8_3_8 => u64_at(&h, 16),
            Version::V8_2_14 => u32_at(&h, 8) as u64,
        })
    }

    pub fn table_index(&self, name: &str) -> Option<usize> {
        self.tables.iter().position(|t| t.name.eq_ignore_ascii_case(name))
    }
}

fn parse_root(r: &[u8]) -> Result<(String, Vec<u32>)> {
    if r.len() < 36 {
        bail!("корневой объект короче 36 байт");
    }
    let lang = String::from_utf8_lossy(&r[..32]).trim_end_matches('\0').to_string();
    let n = u32_at(r, 32) as usize;
    if 36 + n * 4 > r.len() {
        bail!("в корневом объекте {n} таблиц, а данных на {}", (r.len() - 36) / 4);
    }
    Ok((lang, (0..n).map(|i| u32_at(r, 36 + i * 4)).collect()))
}

/// Table descriptions: UTF-16LE in 8.2.14, UTF-8 in 8.3.8 (both detected by content).
pub(crate) fn decode_text(b: &[u8]) -> String {
    if b.len() >= 2 && b[1] == 0 {
        let u: Vec<u16> = b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        String::from_utf16_lossy(&u)
    } else {
        brace::utf8_text(b)
    }
}

/// A stored object: its byte length and the pages holding its data, in order.
#[derive(Debug, Clone)]
pub struct Object {
    pub header_page: u32,
    pub len: u64,
    pub pages: Vec<u32>,
    /// Allocation (second-level) pages, for the integrity check.
    pub alloc_pages: Vec<u32>,
    page_size: u64,
}

impl Object {
    pub fn open(db: &Db, page: u32) -> Result<Object> {
        let p = db.read_page(page).with_context(|| format!("заголовок объекта, страница {page}"))?;
        let ps = db.page_size as u64;
        let mut alloc_pages = Vec::new();
        let (len, pages) = match db.version {
            Version::V8_3_8 => {
                if p[0] != 0x1C || p[1] != 0xFD {
                    bail!("страница {page}: нет подписи объекта 1C FD (есть {:02X} {:02X})", p[0], p[1]);
                }
                let fat = u16_at(&p, 2);
                let len = u64_at(&p, 16);
                let need = len.div_ceil(ps) as usize;
                let cnt = (p.len() - 24) / 4;
                let blocks: Vec<u32> = (0..cnt).map(|i| u32_at(&p, 24 + i * 4)).collect();
                let pages = match fat {
                    0 => {
                        if need > cnt {
                            bail!("страница {page}: длина {len} не помещается в {cnt} ссылок");
                        }
                        blocks[..need].to_vec()
                    }
                    1 => {
                        let per = (ps / 4) as usize;
                        let mut v = Vec::with_capacity(need);
                        for &b in blocks.iter().take(need.div_ceil(per)) {
                            alloc_pages.push(b);
                            let q = db.read_page(b).with_context(|| format!("таблица размещения объекта {page}"))?;
                            let take = per.min(need - v.len());
                            v.extend((0..take).map(|i| u32_at(&q, i * 4)));
                        }
                        if v.len() < need {
                            bail!("страница {page}: не хватает таблиц размещения");
                        }
                        v
                    }
                    x => bail!("страница {page}: неизвестный уровень таблицы размещения {x}"),
                };
                (len, pages)
            }
            Version::V8_2_14 => {
                if &p[0..8] != b"1CDBOBV8" {
                    bail!("страница {page}: нет подписи объекта 1CDBOBV8");
                }
                let len = u32_at(&p, 8) as u64;
                let need = len.div_ceil(ps) as usize;
                let mut v = Vec::with_capacity(need);
                for i in 0..1018usize {
                    if v.len() >= need {
                        break;
                    }
                    let b = u32_at(&p, 20 + i * 4);
                    alloc_pages.push(b);
                    let q = db.read_page(b).with_context(|| format!("таблица размещения объекта {page}"))?;
                    let take = 1024.min(need - v.len());
                    v.extend((0..take).map(|k| u32_at(&q, k * 4)));
                }
                if v.len() < need {
                    bail!("страница {page}: объект длиннее 1018 таблиц размещения");
                }
                (len, v)
            }
        };
        Ok(Object { header_page: page, len, pages, alloc_pages, page_size: ps })
    }

    /// Reads `buf.len()` bytes at `off` inside the object (may span pages).
    pub fn read_at(&self, db: &Db, mut off: u64, mut buf: &mut [u8]) -> Result<()> {
        if off + buf.len() as u64 > self.len {
            bail!("чтение за концом объекта ({} > {})", off + buf.len() as u64, self.len);
        }
        while !buf.is_empty() {
            let pi = (off / self.page_size) as usize;
            let po = off % self.page_size;
            let n = ((self.page_size - po) as usize).min(buf.len());
            let page = self.pages[pi];
            db.check_page(page)?;
            db.read_at(&mut buf[..n], page as u64 * self.page_size + po)?;
            buf = &mut buf[n..];
            off += n as u64;
        }
        Ok(())
    }

    pub fn read_all(&self, db: &Db) -> Result<Vec<u8>> {
        let mut v = vec![0u8; self.len as usize];
        self.read_at(db, 0, &mut v)?;
        Ok(v)
    }

    /// Number of 256-byte blob blocks.
    pub fn blob_blocks(&self) -> u64 {
        self.len / 256
    }

    /// Reads a blob: a chain of 256-byte blocks {next:u32, len:u16, data[250]} starting at `idx`.
    pub fn read_blob(&self, db: &Db, idx: u32) -> Result<Vec<u8>> {
        let mut out = Vec::new();
        let mut cur = idx;
        let mut steps = 0u64;
        let mut b = [0u8; 256];
        while cur != 0 {
            if cur as u64 >= self.blob_blocks() {
                bail!("блок {cur} за концом хранилища ({} блоков)", self.blob_blocks());
            }
            steps += 1;
            if steps > self.blob_blocks() {
                bail!("цепочка блоков зациклена (начало {idx})");
            }
            self.read_at(db, cur as u64 * 256, &mut b)?;
            let next = u32_at(&b, 0);
            let l = u16_at(&b, 4) as usize;
            if l > 250 {
                bail!("блок {cur}: длина {l} больше 250");
            }
            out.extend_from_slice(&b[6..6 + l]);
            cur = next;
        }
        Ok(out)
    }
}
