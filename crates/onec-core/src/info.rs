//! What can be known about an infobase without logging in: file facts read from disk, and
//! the configuration's make-up from an `ibcmd` export (licence-free), cached by the
//! database file's modification time.

use crate::platform::Platform;
use crate::{Infobase, Result};
use regex::Regex;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;
use std::time::UNIX_EPOCH;

/// Facts read from the infobase folder, instantly.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FileFacts {
    pub exists: bool,
    /// Size of all files in the folder, bytes.
    pub size: u64,
    /// Last change of `1Cv8.1CD`, seconds since 1970.
    pub modified: u64,
    /// Storage format from the `1Cv8.1CD` header, e.g. "8.3.8".
    pub format: String,
}

pub fn file_facts(dir: &Path) -> FileFacts {
    let db = dir.join("1Cv8.1CD");
    let Ok(meta) = std::fs::metadata(&db) else {
        return FileFacts::default();
    };
    let size = std::fs::read_dir(dir)
        .map(|it| {
            it.flatten()
                .filter_map(|e| e.metadata().ok())
                .filter(|m| m.is_file())
                .map(|m| m.len())
                .sum()
        })
        .unwrap_or(0);
    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs());
    FileFacts {
        exists: true,
        size,
        modified,
        format: db_format(&db).unwrap_or_default(),
    }
}

/// "1CDBMSV8" followed by the format version bytes, e.g. 08 03 08 00 = 8.3.8.
fn db_format(db: &Path) -> Option<String> {
    use std::io::Read;
    let mut head = [0u8; 12];
    std::fs::File::open(db).ok()?.read_exact(&mut head).ok()?;
    (&head[..8] == b"1CDBMSV8").then(|| format!("{}.{}.{}", head[8], head[9], head[10]))
}

/// The configuration as its export shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ConfigSummary {
    pub name: String,
    pub synonym: String,
    pub version: String,
    pub vendor: String,
    pub compatibility: String,
    /// Metadata kind (Catalog, Document, ...) → number of objects.
    pub counts: BTreeMap<String, usize>,
    pub extensions: Vec<String>,
}

static CHILD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<(\w+)>[^<]+</(\w+)>").unwrap());

fn tag<'a>(xml: &'a str, name: &str) -> &'a str {
    let open = format!("<{name}>");
    xml.find(&open)
        .map(|i| &xml[i + open.len()..])
        .and_then(|rest| rest.find(&format!("</{name}>")).map(|j| &rest[..j]))
        .unwrap_or("")
}

/// Reads `Configuration.xml` of a configuration export (Designer or ibcmd, any XML version).
pub fn config_summary(export: &Path) -> Result<ConfigSummary> {
    let path = export.join("Configuration.xml");
    let xml = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let props = tag(&xml, "Properties");
    let children = tag(&xml, "ChildObjects");
    let mut counts = BTreeMap::new();
    for c in CHILD.captures_iter(children).filter(|c| c[1] == c[2]) {
        *counts.entry(c[1].to_string()).or_insert(0) += 1;
    }
    Ok(ConfigSummary {
        name: tag(props, "Name").to_string(),
        synonym: tag(tag(props, "Synonym"), "v8:content").to_string(),
        version: tag(props, "Version").to_string(),
        vendor: tag(props, "Vendor").to_string(),
        compatibility: tag(props, "CompatibilityMode").to_string(),
        counts,
        extensions: Vec::new(),
    })
}

/// `ibcmd` next to the platform's `1cv8`.
pub fn ibcmd(platform: &Platform) -> Result<PathBuf> {
    let exe = platform
        .exe
        .with_file_name(if cfg!(windows) { "ibcmd.exe" } else { "ibcmd" });
    exe.is_file()
        .then_some(exe)
        .ok_or_else(|| format!("ibcmd не найден у платформы {}", platform.version_text()))
}

fn run(cmd: &mut Command) -> Result<String> {
    let out = cmd.output().map_err(|e| e.to_string())?;
    let text =
        String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    out.status.success().then_some(text.clone()).ok_or_else(|| {
        text.lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("ibcmd failed")
            .to_string()
    })
}

/// The configuration of a file infobase, exported with `ibcmd` into `cache` and summarised.
/// The export is reused while `1Cv8.1CD` keeps its modification time.
pub fn inspect_file_base(
    platform: &Platform,
    ib: &Infobase,
    cache: &Path,
) -> Result<ConfigSummary> {
    let dir = PathBuf::from(
        ib.connect
            .get("File")
            .ok_or("сведения о конфигурации есть только для файловых баз")?,
    );
    let facts = file_facts(&dir);
    if !facts.exists {
        return Err(format!(
            "нет файла базы: {}",
            dir.join("1Cv8.1CD").display()
        ));
    }
    let key = format!("{:016x}", fnv(dir.display().to_string().as_bytes()));
    let (export, stamp) = (
        cache.join(&key).join("config"),
        cache.join(&key).join("stamp"),
    );
    if std::fs::read_to_string(&stamp).ok() != Some(facts.modified.to_string()) {
        let _ = std::fs::remove_dir_all(cache.join(&key));
        let data = cache.join(&key).join("ibcmd-data"); // ibcmd needs a scratch folder of its own
        std::fs::create_dir_all(&data).map_err(|e| e.to_string())?;
        let ibcmd = ibcmd(platform)?;
        let db = format!("--db-path={}", dir.display());
        let data_arg = format!("--data={}", data.display());
        run(Command::new(&ibcmd)
            .args(["infobase", "config", "export", &data_arg, &db])
            .arg(&export))?;
        let list = run(Command::new(&ibcmd).args(["extension", "list", &data_arg, &db]))
            .unwrap_or_default();
        std::fs::write(cache.join(&key).join("extensions"), list).map_err(|e| e.to_string())?;
        std::fs::write(&stamp, facts.modified.to_string()).map_err(|e| e.to_string())?;
    }
    let mut summary = config_summary(&export)?;
    summary.extensions = extension_names(
        &std::fs::read_to_string(cache.join(&key).join("extensions")).unwrap_or_default(),
    );
    Ok(summary)
}

/// `ibcmd extension list` prints `name : <name>` lines among others.
fn extension_names(list: &str) -> Vec<String> {
    list.lines()
        .filter_map(|l| l.split_once(':'))
        .filter(|(k, _)| k.trim() == "name")
        .map(|(_, v)| v.trim().trim_matches('"').to_string())
        .collect()
}

fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Where inspections are cached: `$XDG_CACHE_HOME/onec-mod`, else `~/.cache/onec-mod`.
pub fn cache_dir() -> PathBuf {
    std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .unwrap_or_else(std::env::temp_dir)
        .join("onec-mod")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn facts_of_a_file_base() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(!file_facts(tmp.path()).exists);
        let mut head = b"1CDBMSV8".to_vec();
        head.extend([8, 3, 8, 0]);
        head.extend([0; 100]);
        std::fs::write(tmp.path().join("1Cv8.1CD"), &head).unwrap();
        std::fs::write(tmp.path().join("1Cv8.1CL"), [0; 10]).unwrap();
        let f = file_facts(tmp.path());
        assert!(f.exists && f.modified > 0);
        assert_eq!((f.size, f.format.as_str()), (122, "8.3.8"));
    }

    #[test]
    fn summary_of_an_export() {
        let tmp = tempfile::tempdir().unwrap();
        let xml = r#"<MetaDataObject><Configuration uuid="x"><Properties><Name>Тест</Name>
            <Synonym><v8:item><v8:lang>ru</v8:lang><v8:content>Тест 1c_mod</v8:content></v8:item></Synonym>
            <Vendor>Мы</Vendor><Version>1.0.2</Version><CompatibilityMode>Version8_3_25</CompatibilityMode></Properties>
            <ChildObjects><Language>Русский</Language><Catalog>A</Catalog><Catalog>B</Catalog>
            <Document>D</Document><Report>R</Report></ChildObjects></Configuration></MetaDataObject>"#;
        std::fs::write(tmp.path().join("Configuration.xml"), xml).unwrap();
        let s = config_summary(tmp.path()).unwrap();
        assert_eq!(
            (s.name.as_str(), s.synonym.as_str(), s.version.as_str()),
            ("Тест", "Тест 1c_mod", "1.0.2")
        );
        assert_eq!(
            (s.vendor.as_str(), s.compatibility.as_str()),
            ("Мы", "Version8_3_25")
        );
        assert_eq!(s.counts["Catalog"], 2);
        assert_eq!(s.counts["Document"], 1);
        assert_eq!(s.counts.get("Register"), None);
    }

    #[test]
    fn extension_list_parsing() {
        let out = "name : \"Исправления\"\nversion : 1.0\nname : Отчеты\n";
        assert_eq!(extension_names(out), ["Исправления", "Отчеты"]);
        assert!(extension_names("").is_empty());
    }
}
