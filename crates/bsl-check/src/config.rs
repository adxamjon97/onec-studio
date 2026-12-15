//! The configuration a module belongs to: its root properties (compatibility mode, modality...) and the
//! properties of its metadata object, read from an XML dump (`Configuration.xml`, `CommonModules/Имя.xml`)
//! or an EDT project (`Configuration/Configuration.mdo`, `CommonModules/Имя/Имя.mdo`).
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

/// Root file text by directory (None: no configuration above it).
static ROOTS: LazyLock<Mutex<HashMap<PathBuf, Option<std::sync::Arc<String>>>>> = LazyLock::new(Default::default);

fn root_text(module: &str) -> Option<std::sync::Arc<String>> {
    let p = Path::new(module);
    let mut seen = Vec::new();
    let mut found = None;
    for dir in p.ancestors().skip(1) {
        if let Some(v) = ROOTS.lock().unwrap().get(dir) {
            found = v.clone();
            break;
        }
        seen.push(dir.to_path_buf());
        let candidates = [dir.join("Configuration.xml"), dir.join("Configuration").join("Configuration.mdo")];
        if let Some(f) = candidates.iter().find(|f| f.is_file()) {
            let t = std::fs::read_to_string(f).unwrap_or_default();
            // Only the properties: the object lists that follow can be long.
            let low = t.to_lowercase();
            let cut = ["<childobjects", "<languages>", "<subsystems>", "<catalogs>"].iter().filter_map(|k| low.find(k)).min();
            found = Some(std::sync::Arc::new(t[..cut.unwrap_or(t.len())].to_string()));
            break;
        }
    }
    let mut cache = ROOTS.lock().unwrap();
    for d in seen {
        cache.insert(d, found.clone());
    }
    found
}

/// The configuration root file above a module (`Configuration.xml` or `Configuration/Configuration.mdo`).
pub fn root_file(module: &str) -> Option<PathBuf> {
    // Asked by several rules for every module: remember the answer per folder.
    static CACHE: LazyLock<Mutex<HashMap<PathBuf, Option<PathBuf>>>> = LazyLock::new(Default::default);
    let dir = Path::new(module).parent()?.to_path_buf();
    if let Some(v) = CACHE.lock().unwrap().get(&dir) {
        return v.clone();
    }
    let v = Path::new(module).ancestors().skip(1).find_map(|dir| {
        [dir.join("Configuration.xml"), dir.join("Configuration").join("Configuration.mdo")].into_iter().find(|f| f.is_file())
    });
    CACHE.lock().unwrap().insert(dir, v.clone());
    v
}

/// Names of the configuration's objects of a kind, lower case (`CommonModule`: dump `<CommonModule>Имя</...>`,
/// EDT `<commonModules>CommonModule.Имя</...>`). Empty without a configuration.
pub fn objects(module: &str, kind: &str) -> std::sync::Arc<std::collections::HashSet<String>> {
    static CACHE: LazyLock<Mutex<HashMap<(PathBuf, String), std::sync::Arc<std::collections::HashSet<String>>>>> =
        LazyLock::new(Default::default);
    let Some(root) = root_file(module) else { return Default::default() };
    let key = (root.clone(), kind.to_string());
    if let Some(v) = CACHE.lock().unwrap().get(&key) {
        return v.clone();
    }
    let text = std::fs::read_to_string(&root).unwrap_or_default();
    let mut names = std::collections::HashSet::new();
    let xml_tag = format!("<{kind}>");
    let mut edt_tag = kind.to_string();
    edt_tag[..1].make_ascii_lowercase();
    let edt_tag = format!("<{edt_tag}s>");
    for (open, prefix) in [(xml_tag.as_str(), ""), (edt_tag.as_str(), "")] {
        let mut rest = text.as_str();
        while let Some(i) = rest.find(open) {
            rest = &rest[i + open.len()..];
            let Some(j) = rest.find('<') else { break };
            let v = rest[..j].trim();
            let v = v.strip_prefix(&format!("{kind}.")).unwrap_or(v).strip_prefix(prefix).unwrap_or(v);
            if !v.is_empty() && !v.contains(['\n', ' ']) {
                names.insert(v.to_lowercase());
            }
        }
    }
    let v = std::sync::Arc::new(names);
    CACHE.lock().unwrap().insert(key, v.clone());
    v
}

/// The text of `<Tag>value</Tag>`, the tag in any case (XML dump: `ModalityUseMode`, EDT: `modalityUseMode`).
pub fn tag(text: &str, name: &str) -> Option<String> {
    let low = text.to_lowercase();
    let open = format!("<{}>", name.to_lowercase());
    let i = low.find(&open)? + open.len();
    let j = low[i..].find('<')? + i;
    Some(text[i..j].trim().to_string())
}

/// A property of the configuration the module is in.
pub fn property(module: &str, name: &str) -> Option<String> {
    // Asked for every module: read the configuration once per (root, property).
    static CACHE: LazyLock<Mutex<HashMap<(PathBuf, String), Option<String>>>> = LazyLock::new(Default::default);
    let root = root_file(module)?;
    let key = (root, name.to_string());
    if let Some(v) = CACHE.lock().unwrap().get(&key) {
        return v.clone();
    }
    let v = root_text(module).and_then(|t| tag(&t, name));
    CACHE.lock().unwrap().insert(key, v.clone());
    v
}

/// The configuration's compatibility mode as (8, 3, 10); None without a configuration or with "DontUse".
pub fn compatibility(module: &str) -> Option<(u32, u32, u32)> {
    let v = property(module, "CompatibilityMode")?;
    let nums: Vec<u32> = v.split(|c: char| !c.is_ascii_digit()).filter(|s| !s.is_empty()).filter_map(|s| s.parse().ok()).collect();
    match nums.as_slice() {
        [a, b, c, ..] => Some((*a, *b, *c)),
        _ => None,
    }
}

/// The metadata file of the object a module belongs to (`CommonModules/Имя.xml` or `.../Имя/Имя.mdo`).
pub fn object_file(module: &str) -> Option<PathBuf> {
    let p = Path::new(module);
    let mut dir = p.parent()?;
    if dir.file_name()? == "Ext" {
        dir = dir.parent()?;
    }
    let name = dir.file_name()?.to_str()?;
    let xml = dir.parent()?.join(format!("{name}.xml"));
    let mdo = dir.join(format!("{name}.mdo"));
    [xml, mdo].into_iter().find(|f| f.is_file())
}

/// A property of the module's own metadata object.
pub fn object_property(module: &str, name: &str) -> Option<String> {
    let f = object_file(module)?;
    tag(&std::fs::read_to_string(f).ok()?, name)
}
