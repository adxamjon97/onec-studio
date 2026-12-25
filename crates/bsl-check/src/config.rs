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
    type Names = std::sync::Arc<std::collections::HashSet<String>>;
    static CACHE: LazyLock<Mutex<HashMap<(PathBuf, String), Names>>> = LazyLock::new(Default::default);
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
    // Before: the whole file lowercased for every tag (8 tags per module of a common module: 12% of a check).
    // Tag names are ASCII: compare `<name>` ignoring ASCII case right in the text, no copy.
    let (t, n) = (text.as_bytes(), name.as_bytes());
    let mut from = 0;
    while let Some(p) = t[from..].iter().position(|&b| b == b'<') {
        let at = from + p + 1;
        let end = at + n.len();
        if t.get(at..end).is_some_and(|x| x.eq_ignore_ascii_case(n)) && t.get(end) == Some(&b'>') {
            let i = end + 1;
            let j = t[i..].iter().position(|&b| b == b'<')? + i;
            return Some(text[i..j].trim().to_string());
        }
        from = at;
    }
    None
}

/// A property of the configuration the module is in.
pub fn property(module: &str, name: &str) -> Option<String> {
    // Asked for every module: read the configuration once per (root, property).
    type Cache = Mutex<HashMap<(PathBuf, String), Option<String>>>;
    static CACHE: LazyLock<Cache> = LazyLock::new(Default::default);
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
    version_of(&property(module, "CompatibilityMode")?)
}

/// The compatibility mode of an extension (`ConfigurationExtensionCompatibilityMode`), as (8, 3, 16).
pub fn extension_compatibility(module: &str) -> Option<(u32, u32, u32)> {
    version_of(&property(module, "ConfigurationExtensionCompatibilityMode")?)
}

fn version_of(v: &str) -> Option<(u32, u32, u32)> {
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

/// Names (lower case) of the attributes of the form a form module belongs to, from its `Form.xml`
/// (XML dump: `Forms/Ф/Ext/Form.xml` beside `Form/Module.bsl`) or `Form.form` (EDT: beside `Module.bsl`).
/// Empty when the form file is not found.
pub fn form_attributes(module: &str) -> std::sync::Arc<std::collections::HashSet<String>> {
    use std::collections::HashSet;
    use std::sync::Arc;
    static CACHE: LazyLock<Mutex<HashMap<PathBuf, Arc<HashSet<String>>>>> = LazyLock::new(Default::default);
    let p = Path::new(module);
    let Some(dir) = p.parent() else { return Default::default() };
    let file = [dir.join("Form.form"), dir.with_extension("xml")].into_iter().find(|f| f.is_file());
    let Some(file) = file else { return Default::default() };
    if let Some(v) = CACHE.lock().unwrap().get(&file) {
        return v.clone();
    }
    let t = std::fs::read_to_string(&file).unwrap_or_default();
    let mut names = HashSet::new();
    if file.extension().is_some_and(|e| e == "form") {
        // <attributes><name>X</name> (columns of a table attribute are inside it as <columns><name>)
        let mut rest = t.as_str();
        while let Some(i) = rest.find("<attributes>") {
            rest = &rest[i + 12..];
            let head = rest.trim_start();
            if let Some(n) = head.strip_prefix("<name>").and_then(|h| h.split_once("</name>")) {
                names.insert(n.0.trim().to_lowercase());
            }
        }
    } else {
        let mut rest = t.as_str();
        while let Some(i) = rest.find("<Attribute name=\"") {
            rest = &rest[i + 17..];
            if let Some((n, _)) = rest.split_once('"') {
                names.insert(n.to_lowercase());
            }
        }
    }
    let v = Arc::new(names);
    CACHE.lock().unwrap().insert(file, v.clone());
    v
}

#[cfg(test)]
mod tag_tests {
    use super::tag;

    #[test]
    fn finds_the_tag_in_any_case() {
        let t = "<Properties>\n\t<Name>Общий</Name>\n\t<Global>false</Global>\n\t<SERVER> true </SERVER><serverCall>true</serverCall>\n</Properties>";
        assert_eq!(tag(t, "Global").as_deref(), Some("false"));
        assert_eq!(tag(t, "server").as_deref(), Some("true"));
        assert_eq!(tag(t, "ServerCall").as_deref(), Some("true"));
        assert_eq!(tag(t, "Name").as_deref(), Some("Общий"));
        assert_eq!(tag(t, "Privileged"), None);
        assert_eq!(tag(t, "Serv"), None);
        assert_eq!(tag("<Global>true", "Global"), None);
        assert_eq!(tag("<Glob", "Global"), None);
    }
}
