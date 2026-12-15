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
}

pub type Files = BTreeMap<String, Data>;

const BOM: char = '\u{feff}';

impl Data {
    /// The text without its BOM (bytes decoded as UTF-8).
    pub fn text(&self) -> String {
        let s = match self {
            Data::Text(s) => s.clone(),
            Data::Bin(b) => String::from_utf8_lossy(b).into_owned(),
        };
        s.strip_prefix(BOM).map(String::from).unwrap_or(s)
    }
    /// The bytes as stored (a text with its BOM, if it had one).
    pub fn bytes(&self) -> Vec<u8> {
        match self {
            Data::Text(s) => s.as_bytes().to_vec(),
            Data::Bin(b) => b.clone(),
        }
    }
    pub fn is_text(&self) -> bool {
        matches!(self, Data::Text(_))
    }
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
    walk(dir, dir, &mut out)?;
    Ok(out)
}

fn walk(base: &Path, dir: &Path, out: &mut Files) -> Result<()> {
    for e in std::fs::read_dir(dir)? {
        let e = e?;
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with(".git") || (dir == base && name.eq_ignore_ascii_case(".bsledit")) {
            continue;
        }
        if p.is_dir() {
            walk(base, &p, out)?;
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
        let bytes = std::fs::read(&p)?;
        let data = if is_text_name(&rel) {
            Data::Text(String::from_utf8_lossy(&bytes).into_owned())
        } else {
            Data::Bin(bytes)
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
