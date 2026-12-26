//! Types of values for the strict typing (`//@strict-types`, as 1C:EDT does it): what a type is, how a
//! type written in a method description reads, and whether two types can meet.
//!
//! * [`platform`]: the platform's types and global functions (`data/strict/platform.tsv`)
//! * [`meta`]: the types of the configuration being checked (catalogs, documents, common modules...)
//! * [`docs`]: the types of a method description (`Параметры:`, `Возвращаемое значение:`, `* Ключ - Тип`)
//! * [`infer`]: the types of expressions and variables through a method, and what is wrong with them
pub mod docs;
pub mod form;
pub mod infer;
pub mod meta;
pub mod platform;
pub mod query;

use std::collections::BTreeMap;

/// The `//@strict-types` mark: a comment line of its own before the code.
pub fn is_strict(text: &str) -> bool {
    text.lines()
        .map(str::trim)
        .take_while(|l| l.is_empty() || l.starts_with("//") || l.starts_with('#') || l.starts_with('&'))
        .any(|l| l.trim_start_matches('/').trim().eq_ignore_ascii_case("@strict-types"))
}


/// One type: `Число`, `Массив Из Строка`, `Структура` with known keys, `СправочникСсылка.Валюты`.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Ty {
    pub name: String,
    /// `Из ...`: the type of the elements (Массив, СписокЗначений) or of the values (Соответствие).
    pub item: Option<Box<TySet>>,
    /// The keys of a Структура (or ФиксированнаяСтруктура) when they are known.
    pub fields: Option<BTreeMap<String, TySet>>,
}

/// A value of one of these types; `any` — the type is not known (nothing is checked then).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct TySet {
    pub tys: Vec<Ty>,
    pub any: bool,
}

impl Ty {
    pub fn named(name: &str) -> Ty {
        Ty { name: canon(name), ..Default::default() }
    }

    /// `Массив Из Строка`, `Структура:` with keys...
    pub fn text(&self) -> String {
        let mut s = self.name.clone();
        if let Some(i) = &self.item {
            if !i.any && !i.tys.is_empty() {
                s += &format!(" Из {}", i.text());
            }
        }
        s
    }

    pub fn key(&self) -> String {
        self.name.to_lowercase()
    }
}

impl TySet {
    pub fn any() -> TySet {
        TySet { tys: vec![], any: true }
    }

    pub fn one(t: Ty) -> TySet {
        TySet { tys: vec![t], any: false }
    }

    pub fn of(name: &str) -> TySet {
        TySet::one(Ty::named(name))
    }

    /// Not known at all, or `Произвольный`: nothing to check against.
    pub fn unknown(&self) -> bool {
        self.any || self.tys.is_empty() || self.tys.iter().any(|t| is_arbitrary(&t.name) || t.name.starts_with(SEE))
    }

    pub fn has(&self, name: &str) -> bool {
        let k = canon(name).to_lowercase();
        self.tys.iter().any(|t| t.key() == k)
    }

    /// Both types: a value of either.
    pub fn union(&self, o: &TySet) -> TySet {
        let mut r = self.clone();
        r.any |= o.any;
        for t in &o.tys {
            if let Some(x) = r.tys.iter_mut().find(|x| x.key() == t.key()) {
                // the same type: the keys of both structures, the elements of both arrays
                if let (Some(a), Some(b)) = (&mut x.fields, &t.fields) {
                    for (k, v) in b {
                        a.entry(k.clone()).and_modify(|e| *e = e.union(v)).or_insert_with(|| v.clone());
                    }
                } else if t.fields.is_none() {
                    x.fields = None;
                }
                if let (Some(a), Some(b)) = (&x.item, &t.item) {
                    x.item = Some(Box::new(a.union(b)));
                }
            } else {
                r.tys.push(t.clone());
            }
        }
        r
    }

    /// Without `Неопределено` and `Null` (after a check that the value is filled).
    pub fn defined(&self) -> TySet {
        TySet { tys: self.tys.iter().filter(|t| !matches!(t.key().as_str(), "неопределено" | "null")).cloned().collect(), any: self.any }
    }

    pub fn text(&self) -> String {
        if self.unknown() {
            return "Произвольный".into();
        }
        self.tys.iter().map(Ty::text).collect::<Vec<_>>().join(", ")
    }
}

fn is_arbitrary(name: &str) -> bool {
    matches!(name.to_lowercase().as_str(), "произвольный" | "arbitrary" | "любой" | "any" | "")
}

/// The Russian name of a type written in English or with another case (`Structure` → `Структура`).
pub fn canon(name: &str) -> String {
    let n = name.trim();
    if let Some(r) = platform::russian(n) {
        return r.to_string();
    }
    // metadata types: CatalogRef.X → СправочникСсылка.X
    if let Some((k, rest)) = n.split_once('.') {
        if let Some(r) = meta::russian_kind(k) {
            return format!("{r}.{rest}");
        }
    }
    n.to_string()
}

/// Can a value of `have` be where `want` is expected? `false` only when both are known and no type
/// of one fits a type of the other.
pub fn meet(have: &TySet, want: &TySet) -> bool {
    if have.unknown() || want.unknown() {
        return true;
    }
    have.tys.iter().any(|h| want.tys.iter().any(|w| fits(h, w)))
}

fn fits(h: &Ty, w: &Ty) -> bool {
    let (a, b) = (h.key(), w.key());
    if a == b {
        return true;
    }
    // a type the check does not know (a defined type, a form, an external object...) may be anything
    if !known(&h.name) || !known(&w.name) {
        return true;
    }
    // form data goes where the object is described (`Объект` of a form for `СправочникОбъект.X`)
    if platform::info(&h.name).is_some_and(|i| i.loose) || platform::info(&w.name).is_some_and(|i| i.loose) {
        return true;
    }
    // СправочникСсылка.X fits СправочникСсылка and ЛюбаяСсылка
    let base = |s: &str| s.split('.').next().unwrap_or(s).to_string();
    if a.contains('.') && base(&a) == b {
        return true;
    }
    if b == "любаяссылка" && meta::is_ref(&h.name) {
        return true;
    }
    // Число and Строка are both primitive: Фиксированная… fits the mutable one and back (as EDT allows reading)
    matches!((a.as_str(), b.as_str()), ("фиксированнаяструктура", "структура") | ("фиксированныймассив", "массив") | ("фиксированноесоответствие", "соответствие"))
}

/// The check knows this type: the platform's table or a type of the configuration it could read.
pub fn known(name: &str) -> bool {
    platform::table().types.contains_key(&name.to_lowercase()) || meta::known_type(name)
}

/// The types written in a description: `Число, Строка`, `Массив Из Строка`, `СправочникСсылка.Валюты`.
pub fn parse(text: &str) -> TySet {
    let t = text.trim().trim_end_matches(['.', ':', ';']).trim();
    if t.is_empty() {
        return TySet::any();
    }
    let mut out = TySet::default();
    for part in split_top(t) {
        let p = part.trim();
        if p.is_empty() {
            continue;
        }
        // `см. Метод`, `см. ОбщийМодуль.Метод`: the type of what that method returns (resolved later)
        if let Some(r) = see_target(p) {
            out.tys.push(Ty { name: format!("{SEE}{r}"), ..Default::default() });
            continue;
        }
        // `Массив Из Строка`, `Array of String`
        let (head, item) = match of_word(p) {
            Some((i, j)) => (&p[..i], Some(&p[j..])),
            None => (p, None),
        };
        let mut ty = Ty::named(head.trim());
        if let Some(i) = item {
            let it = parse(i);
            // `Соответствие Из КлючИЗначение`: the values are not named here
            let pairs = matches!(ty.key().as_str(), "соответствие" | "фиксированноесоответствие") && it.has("КлючИЗначение");
            ty.item = Some(Box::new(if pairs { TySet::any() } else { it }));
        }
        out.tys.push(ty);
    }
    if out.tys.is_empty() {
        out.any = true;
    }
    out
}

/// The name of a reference type: `@see:Модуль.Метод`.
pub const SEE: &str = "@see:";

/// `см. Модуль.Метод` → `Модуль.Метод`.
fn see_target(p: &str) -> Option<String> {
    let low = p.to_lowercase();
    let rest = if low.starts_with("см.") { &p["см.".len()..] } else if low.starts_with("see ") { &p[4..] } else { return None };
    let r = rest.split_whitespace().next().unwrap_or("").trim_end_matches(['.', ',', ';', ':']);
    (!r.is_empty()).then(|| r.to_string())
}

/// Where ` Из ` / ` of ` is in a type text (bytes of the original text).
fn of_word(t: &str) -> Option<(usize, usize)> {
    for (i, _) in t.char_indices() {
        for w in [" из ", " of "] {
            if t.len() >= i + w.len() && t.is_char_boundary(i + w.len()) && t[i..i + w.len()].to_lowercase() == w {
                return Some((i, i + w.len()));
            }
        }
    }
    None
}

/// `А, Массив Из Б, В` split at the commas: `Из` takes one type (`Массив Из Строка, Неопределено` —
/// an array of strings or Undefined).
fn split_top(t: &str) -> Vec<String> {
    t.split(',').map(str::to_string).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_meets_types() {
        let a = parse("Число, Строка");
        assert_eq!(a.text(), "Число, Строка");
        assert!(meet(&TySet::of("Строка"), &a));
        assert!(!meet(&TySet::of("Булево"), &a));
        let m = parse("Массив Из Строка");
        assert_eq!(m.tys[0].name, "Массив");
        assert_eq!(m.tys[0].item.as_ref().unwrap().text(), "Строка");
        assert_eq!(parse("Structure").tys[0].name, "Структура");
        assert_eq!(parse("CatalogRef.Валюты").tys[0].name, "СправочникСсылка.Валюты");
        // unknown types (defined types, forms) fit anything
        assert!(meet(&TySet::of("ОпределяемыйТип.Организация"), &TySet::of("Число")));
        assert!(meet(&TySet::any(), &TySet::of("Число")));
        assert!(parse("см. ОбщийМодуль.Метод").unknown());
        assert_eq!(parse("Неопределено, см. ОбщийМодуль.Метод").tys[1].name, "@see:ОбщийМодуль.Метод");
    }
}
