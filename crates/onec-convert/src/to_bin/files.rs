//! An export tree held in memory: path -> text or bytes, as the builders take it.
use anyhow::Result;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone)]
pub enum Data {
    /// a text file (`.xml`, `.bsl`, `.html`...), BOM kept as read
    Text(String),
    /// any other file
    Bin(Vec<u8>),
    /// a file on disk, read when asked for (ST-38b: an export of a large configuration is 1.5 GB; held in memory
    /// all the build long it was most of the memory). `text` — read as text, `len` — its size.
    File { path: std::path::PathBuf, text: bool, len: usize },
}

pub type Files = BTreeMap<String, Data>;

const BOM: char = '\u{feff}';

fn read_or_empty(path: &Path) -> Vec<u8> {
    std::fs::read(path).unwrap_or_else(|e| {
        crate::common::warn::warn("io", "read-failed", &format!("{}: {e}", path.display()));
        Vec::new()
    })
}

impl Data {
    /// The text as stored (its BOM kept; bytes decoded as UTF-8).
    pub fn raw_text(&self) -> String {
        match self {
            Data::Text(s) => s.clone(),
            Data::Bin(b) => String::from_utf8_lossy(b).into_owned(),
            Data::File { path, .. } => utf8(read_or_empty(path)),
        }
    }
    /// The text without its BOM (bytes decoded as UTF-8).
    pub fn text(&self) -> String {
        let s = self.raw_text();
        match s.strip_prefix(BOM) {
            Some(t) => t.to_string(),
            None => s,
        }
    }
    /// The bytes as stored (a text with its BOM, if it had one).
    pub fn bytes(&self) -> Vec<u8> {
        match self {
            Data::Text(s) => s.as_bytes().to_vec(),
            Data::Bin(b) => b.clone(),
            Data::File { path, .. } => read_or_empty(path),
        }
    }
    pub fn is_text(&self) -> bool {
        matches!(self, Data::Text(_) | Data::File { text: true, .. })
    }
    /// The size in bytes.
    pub fn len(&self) -> usize {
        match self {
            Data::Text(s) => s.len(),
            Data::Bin(b) => b.len(),
            Data::File { len, .. } => *len,
        }
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Bytes as UTF-8 text, without a copy when they are valid.
fn utf8(b: Vec<u8>) -> String {
    String::from_utf8(b).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

/// A file is read as text by its extension.
pub fn is_text_name(f: &str) -> bool {
    let l = f.to_ascii_lowercase();
    [
        ".xml", ".bsl", ".txt", ".html", ".htm", ".css", ".js", ".json", ".xsd", ".wsdl",
    ]
    .iter()
    .any(|e| l.ends_with(e))
}

/// Read an export directory into memory.
pub fn read_dir(dir: &Path) -> Result<Files> {
    let mut out = Files::new();
    walk(dir, dir, &mut out, true)?;
    Ok(out)
}

/// An export directory whose files are read when the builder asks for them (a large configuration: ST-38b).
pub fn list_dir(dir: &Path) -> Result<Files> {
    let mut out = Files::new();
    walk(dir, dir, &mut out, false)?;
    Ok(out)
}

fn walk(base: &Path, dir: &Path, out: &mut Files, load: bool) -> Result<()> {
    for e in std::fs::read_dir(dir)? {
        let e = e?;
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with(".git") || (dir == base && name.eq_ignore_ascii_case(".bsledit")) {
            continue;
        }
        if p.is_dir() {
            walk(base, &p, out, load)?;
            continue;
        }
        let rel = p
            .strip_prefix(base)?
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/");
        if rel == "README.md" {
            continue;
        }
        let text = is_text_name(&rel);
        let data = if !load {
            let len = std::fs::metadata(&p)?.len() as usize;
            Data::File { path: p, text, len }
        } else {
            let bytes = std::fs::read(&p)?;
            if text { Data::Text(utf8(bytes)) } else { Data::Bin(bytes) }
        };
        out.insert(rel, data);
    }
    Ok(())
}

pub fn with_bom(s: &str) -> Vec<u8> {
    let mut v = vec![0xef, 0xbb, 0xbf];
    v.extend_from_slice(s.as_bytes());
    v
}

pub fn b64(bytes: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// Режим сравнения с v8conv (EDTCONV_TEST_IDS=1): ids по счётчику и постоянное время, как tools/harness/det.cjs.
pub fn test_mode() -> bool {
    static T: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *T.get_or_init(|| std::env::var_os("EDTCONV_TEST_IDS").is_some())
}

pub fn new_id() -> String {
    if test_mode() {
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        return format!("00000000-0000-4000-8000-{n:012x}");
    }
    uuid::Uuid::new_v4().to_string()
}
