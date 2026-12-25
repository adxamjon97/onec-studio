//! Structure of an XML dump (Configuration.xml) or an EDT project (Configuration.mdo): objects listed
//! without a file, object files not listed, one uuid in two objects.
use super::{FileReport, Issue};
use crate::to_edt::configuration::CHILD_FEATURES;
use anyhow::Result;
use regex::Regex;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

/// Own rules (no such keys in BSL LS): key, type, severity.
pub const RULES: &[(&str, &str, &str)] = &[
    ("MetadataMissingFile", "ERROR", "CRITICAL"),
    ("MetadataNotListed", "CODE_SMELL", "MAJOR"),
    ("MetadataDuplicateUuid", "ERROR", "CRITICAL"),
];

/// The Russian name of an own rule.
pub fn name(key: &str) -> &'static str {
    match key {
        "MetadataMissingFile" => "Объект указан в конфигурации, но его файла нет",
        "MetadataNotListed" => "Файл объекта есть, но объект не указан в конфигурации",
        "MetadataDuplicateUuid" => "Один uuid у двух объектов",
        _ => "",
    }
}

/// `catalogs` -> `Catalogs`: the folder of a kind in a dump and in an EDT project.
fn folder(feature: &str) -> String {
    match feature {
        "httpServices" => return "HTTPServices".into(),
        "xDTOPackages" => return "XDTOPackages".into(),
        "wsReferences" => return "WSReferences".into(),
        _ => {}
    }
    let mut c = feature.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

fn line_of(text: &str, needle: &str) -> usize {
    text.find(needle).map_or(0, |p| text[..p].matches('\n').count())
}

fn uuid_of(path: &Path, re: &Regex) -> Option<String> {
    let mut buf = vec![0u8; 4096];
    let n = std::io::Read::read(&mut std::fs::File::open(path).ok()?, &mut buf).ok()?;
    let head = String::from_utf8_lossy(&buf[..n]);
    // In a dump the first uuid after <MetaDataObject> is the object's.
    let from = head.find("<MetaDataObject").unwrap_or(0);
    re.captures(&head[from..]).map(|c| c[1].to_string())
}

struct Layout {
    /// Configuration.xml / Configuration.mdo.
    config: PathBuf,
    /// Where the kind folders are.
    root: PathBuf,
    edt: bool,
}

fn layout(input: &Path) -> Option<Layout> {
    if input.join("Configuration.xml").is_file() {
        return Some(Layout { config: input.join("Configuration.xml"), root: input.into(), edt: false });
    }
    for root in [input.join("src"), input.to_path_buf()] {
        let c = root.join("Configuration/Configuration.mdo");
        if c.is_file() {
            return Some(Layout { config: c, root, edt: true });
        }
    }
    None
}

pub fn check(input: &Path) -> Result<Vec<FileReport>> {
    if !crate::check::enabled_any(RULES.iter().chain(super::handlers::RULES).map(|r| r.0)) {
        return Ok(vec![]);
    }
    let Some(l) = layout(input) else { return Ok(vec![]) };
    let text = String::from_utf8_lossy(&std::fs::read(&l.config)?).into_owned();
    let uuid_re = crate::re!(r#"uuid="([0-9a-fA-F-]{36})""#);
    let mut cfg_issues = Vec::new();
    let mut listed: BTreeSet<PathBuf> = BTreeSet::new();
    let mut folders: Vec<String> = Vec::new();
    for (kind, feature) in CHILD_FEATURES {
        let dir = folder(feature);
        folders.push(dir.clone());
        let re = if l.edt {
            Regex::new(&format!(r"<{feature}>{kind}\.([^<]+)</{feature}>")).unwrap()
        } else {
            Regex::new(&format!(r"<{kind}>([^<]+)</{kind}>")).unwrap()
        };
        for c in re.captures_iter(&text) {
            let name = &c[1];
            let file = if l.edt {
                l.root.join(&dir).join(name).join(format!("{name}.mdo"))
            } else {
                l.root.join(&dir).join(format!("{name}.xml"))
            };
            if !file.is_file() {
                let line = line_of(&text, &c[0]);
                cfg_issues.push(Issue {
                    key: "MetadataMissingFile",
                    line,
                    col: 0,
                    end_line: line,
                    end_col: 0,
                    message: format!("{kind}.{name} есть в составе конфигурации, но нет файла {dir}/{}", file.file_name().unwrap().to_string_lossy()),
                    bsl_ls: None,
                    related: vec![],
                });
            }
            listed.insert(file);
        }
    }
    let mut reports = Vec::new();
    // Object files: not listed, and uuids.
    let mut uuids: HashMap<String, PathBuf> = HashMap::new();
    if let Some(u) = uuid_of(&l.config, &uuid_re) {
        uuids.insert(u, l.config.clone());
    }
    for dir in folders {
        let Ok(rd) = std::fs::read_dir(l.root.join(&dir)) else { continue };
        let mut files: Vec<PathBuf> = rd
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                if l.edt {
                    let n = p.file_name()?.to_string_lossy().to_string();
                    let f = p.join(format!("{n}.mdo"));
                    f.is_file().then_some(f)
                } else {
                    (p.extension()? == "xml").then_some(p)
                }
            })
            .collect();
        files.sort();
        for f in files {
            let mut issues = Vec::new();
            if !listed.contains(&f) {
                issues.push(Issue {
                    key: "MetadataNotListed",
                    line: 0,
                    col: 0,
                    end_line: 0,
                    end_col: 0,
                    message: format!("{dir}/{} нет в составе конфигурации", f.file_stem().unwrap().to_string_lossy()),
                    bsl_ls: None,
                    related: vec![],
                });
            }
            if let Some(u) = uuid_of(&f, &uuid_re) {
                if let Some(first) = uuids.get(&u) {
                    issues.push(Issue {
                        key: "MetadataDuplicateUuid",
                        line: 0,
                        col: 0,
                        end_line: 0,
                        end_col: 0,
                        message: format!("uuid {u} уже у {}", first.strip_prefix(&l.root).unwrap_or(first).display()),
                        bsl_ls: None,
                        related: vec![],
                    });
                } else {
                    uuids.insert(u, f.clone());
                }
            }
            if !issues.is_empty() {
                reports.push(FileReport { path: f, issues, methods: vec![] });
            }
        }
    }
    if !cfg_issues.is_empty() {
        reports.insert(0, FileReport { path: l.config.clone(), issues: cfg_issues, methods: vec![] });
    }
    let extension = text.contains("<ConfigurationExtensionPurpose>") || text.contains("<configurationExtensionPurpose>");
    let kinds: Vec<String> = CHILD_FEATURES.iter().map(|(_, f)| folder(f)).collect();
    reports.extend(super::handlers::check(&l.root, l.edt, extension, &kinds));
    Ok(reports)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dump_structure() {
        let d = std::env::temp_dir().join(format!("edtconv-structure-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("Catalogs")).unwrap();
        let obj = |u: &str| format!("<MetaDataObject><Catalog uuid=\"{u}\"></Catalog></MetaDataObject>");
        let u1 = "11111111-1111-1111-1111-111111111111";
        std::fs::write(
            d.join("Configuration.xml"),
            "<MetaDataObject><Configuration uuid=\"00000000-0000-0000-0000-000000000000\">\n<ChildObjects>\n<Catalog>А</Catalog>\n<Catalog>Б</Catalog>\n</ChildObjects></Configuration></MetaDataObject>",
        )
        .unwrap();
        std::fs::write(d.join("Catalogs/А.xml"), obj(u1)).unwrap();
        std::fs::write(d.join("Catalogs/В.xml"), obj(u1)).unwrap();
        let r = check(&d).unwrap();
        let keys: Vec<(&str, usize)> = r.iter().flat_map(|f| f.issues.iter().map(|i| (i.key, i.line))).collect();
        assert_eq!(keys, vec![("MetadataMissingFile", 3), ("MetadataNotListed", 0), ("MetadataDuplicateUuid", 0)]);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
