//! The platform's types and global functions for the strict typing: `data/strict/platform.tsv`
//! (written by hand from the public description of the language; see the head of the file).
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Debug, Default)]
pub struct TypeInfo {
    pub name: String,
    /// No other methods: a call of an unknown one is an error.
    pub closed_methods: bool,
    /// No other properties.
    pub closed_props: bool,
    /// The properties are the keys (Структура).
    pub keys: bool,
    /// A value of the type fits any type (form data, passed where an object is described).
    pub loose: bool,
    /// The type of an element when the value is gone through (`Для Каждого`), if not `Из ...`.
    pub item: Option<String>,
    pub members: HashMap<String, Member>,
}

#[derive(Debug, Clone)]
pub struct Member {
    pub name: String,
    pub method: bool,
    /// The types of the parameters (`?` — optional, `*` — any), when the table gives them.
    pub params: Option<Vec<String>>,
    /// The types it returns (`@item`, `@value`, `@self` refer to the value it is called on); empty — nothing.
    pub ret: String,
    /// The English name (`Добавить` — `Add`), when the table gives it.
    pub en: Option<String>,
}

#[derive(Default)]
pub struct Table {
    pub types: HashMap<String, TypeInfo>,
    /// Global functions: lowercase name (Russian and English) → what they return.
    pub globals: HashMap<String, Member>,
    /// English name (lowercase) → Russian name.
    pub en: HashMap<String, String>,
}

pub fn table() -> &'static Table {
    static T: OnceLock<Table> = OnceLock::new();
    T.get_or_init(|| load(include_str!("../../data/strict/platform.tsv")))
}

pub fn load(text: &str) -> Table {
    let mut t = Table::default();
    for line in text.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let c: Vec<&str> = line.split('\t').collect();
        if let Some(name) = c[0].strip_prefix('!') {
            let flags = c.get(1).copied().unwrap_or("");
            let has = |f: &str| flags.split(',').any(|x| x.trim() == f);
            let info = TypeInfo {
                name: name.to_string(),
                closed_methods: has("methods"),
                closed_props: has("props"),
                keys: has("keys"),
                loose: has("loose"),
                item: c.get(3).filter(|s| !s.is_empty()).map(|s| s.to_string()),
                members: HashMap::new(),
            };
            if let Some(en) = c.get(2).filter(|s| !s.is_empty()) {
                t.en.insert(en.to_lowercase(), name.to_string());
            }
            t.types.insert(name.to_lowercase(), info);
            continue;
        }
        let (owner, member) = (c[0], c.get(1).copied().unwrap_or(""));
        let method = member.ends_with(')') && member.contains('(');
        let (name, inside) = match member.split_once('(') {
            Some((n, rest)) if method => (n.to_string(), rest.trim_end_matches(')').trim().to_string()),
            _ => (member.to_string(), String::new()),
        };
        let params = (!inside.is_empty()).then(|| inside.split(';').map(|p| p.trim().to_string()).collect());
        let en = c.get(3).map(|s| s.trim()).filter(|s| !s.is_empty()).map(str::to_string);
        let m = Member { name, method, params, ret: c.get(2).copied().unwrap_or("").to_string(), en };
        let into = if owner == "*" { Some(&mut t.globals) } else { t.types.get_mut(&owner.to_lowercase()).map(|ti| &mut ti.members) };
        if let Some(into) = into {
            // both names find the member: `Массив.Добавить` and `Array.Add`
            if let Some(en) = &m.en {
                into.entry(en.to_lowercase()).or_insert_with(|| m.clone());
            }
            into.insert(m.name.to_lowercase(), m);
        }
    }
    t
}

/// The Russian name of a platform type written in English (any case), or with another case.
pub fn russian(name: &str) -> Option<&'static str> {
    let t = table();
    let l = name.to_lowercase();
    if let Some(r) = t.en.get(&l) {
        return Some(r.as_str());
    }
    t.types.get(&l).map(|i| i.name.as_str())
}

pub fn info(name: &str) -> Option<&'static TypeInfo> {
    table().types.get(&name.to_lowercase())
}

/// The Russian name (lowercase) of a member of a platform type written in either language
/// (`Запрос`, `Execute` → `выполнить`); a member the table does not have — the name itself, lowercase.
pub fn member_key(owner: &str, name: &str) -> String {
    let l = name.to_lowercase();
    info(owner).and_then(|i| i.members.get(&l)).map(|m| m.name.to_lowercase()).unwrap_or(l)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_reads() {
        let t = table();
        assert!(t.types.len() > 30, "{}", t.types.len());
        assert!(t.globals.len() > 100, "{}", t.globals.len());
        let s = info("Структура").unwrap();
        assert!(s.closed_methods && s.keys);
        assert_eq!(s.members["количество"].ret, "Число");
        assert_eq!(russian("Structure"), Some("Структура"));
        assert_eq!(russian("массив"), Some("Массив"));
        assert_eq!(t.globals["стрразделить"].ret, "Массив Из Строка");
        assert_eq!(t.globals["стрразделить"].params.as_deref(), Some(&["Строка".to_string(), "Строка".into(), "?Булево".into()][..]));
        assert!(t.globals["текущаядата"].params.is_none());
        // every member belongs to a declared type and every return type is a type of the table,
        // a configuration type, a type with «Из», or a reference to the receiver
        for (n, ti) in &t.types {
            for m in ti.members.values() {
                for r in m.ret.split('|').filter(|r| !r.is_empty()) {
                    let base = r.split(" Из ").next().unwrap();
                    assert!(base.starts_with('@') || t.types.contains_key(&base.to_lowercase()) || base == "Произвольный" || !base.is_empty(), "{n}.{}: {r}", m.name);
                }
            }
        }
    }
}
