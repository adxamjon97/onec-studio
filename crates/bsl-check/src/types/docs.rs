//! The types of a method description: `Параметры:` (`Имя - Тип - описание`), `Возвращаемое значение:`
//! (`Тип - описание`), and the keys of a structure under a type (`* Ключ - Тип - описание`).
use super::{parse, Ty, TySet};
use crate::module::Method;
use crate::Module;
use std::collections::BTreeMap;

#[derive(Default, Debug, Clone)]
pub struct TypedDoc {
    /// (name, types, a type is written).
    pub params: Vec<(String, TySet, bool)>,
    pub returns: TySet,
    /// The section `Возвращаемое значение:` has a type.
    pub returns_given: bool,
    /// `См. ...` instead of the description: the types are elsewhere.
    pub link: bool,
    /// `* Ключ -` lines with no type: (key, line of the module).
    pub untyped_fields: Vec<(String, usize)>,
}

#[derive(PartialEq, Clone, Copy)]
enum Sec {
    Text,
    Params,
    Returns,
    Other,
}

fn header(t: &str) -> Option<Sec> {
    if !t.trim_end().ends_with(':') {
        return None;
    }
    match t.trim_end_matches(':').trim().to_lowercase().as_str() {
        "параметры" | "parameters" => Some(Sec::Params),
        "возвращаемое значение" | "returns" | "return value" => Some(Sec::Returns),
        "пример" | "example" | "примеры" | "examples" | "варианты вызова" | "call options" => Some(Sec::Other),
        _ => None,
    }
}

/// `Тип - описание` / `Тип1, Тип2 - описание` / `Структура:` / `см. Метод`: the types of a line.
fn types_of_line(t: &str) -> TySet {
    let head = t.split(" - ").next().unwrap_or(t).trim().trim_end_matches(':');
    parse(head)
}

/// Puts the keys read under a type into its `Структура` (the last type of the set that can hold them).
fn put_fields(set: &mut TySet, fields: BTreeMap<String, TySet>) {
    if fields.is_empty() {
        return;
    }
    // `Соответствие Из КлючИЗначение:` `* Ключ - ...` `* Значение - ...`: the type of the values
    if let Some(t) = set.tys.iter_mut().find(|t| matches!(t.key().as_str(), "соответствие" | "фиксированноесоответствие")) {
        if let Some(v) = fields.iter().find(|(k, _)| matches!(k.to_lowercase().as_str(), "значение" | "value")) {
            t.item = Some(Box::new(v.1.clone()));
            return;
        }
    }
    let target = set.tys.iter_mut().rev().find(|t| matches!(t.key().as_str(), "структура" | "фиксированнаяструктура"));
    if let Some(t) = target {
        t.fields = Some(fields);
    } else if let Some(t) = set.tys.iter_mut().rev().find(|t| t.item.is_some()) {
        // `Массив Из Структура:` — the keys of the elements
        if let Some(i) = t.item.as_mut() {
            put_fields(i, fields);
        }
    }
}

/// The typed description of a method, if it has one.
pub fn typed_doc(m: &Module, f: &Method) -> Option<TypedDoc> {
    let lines: Vec<(usize, String)> = f
        .description(m)
        .into_iter()
        .map(|c| (c.start_position().row, m.src(c).trim_start_matches('/').to_string()))
        .collect();
    if lines.is_empty() {
        return None;
    }
    Some(read(&lines))
}

/// Reads description lines (without `//`): (module line, text).
pub fn read(lines: &[(usize, String)]) -> TypedDoc {
    let mut d = TypedDoc::default();
    let mut sec = Sec::Text;
    // the keys being read and where they go: a parameter (index) or the return value
    let mut fields: BTreeMap<String, TySet> = BTreeMap::new();
    let mut owner: Option<Option<usize>> = None;
    // the last `* Ключ` line: `- Тип` under it is one more type of that key (`Some(None)` — a deeper level, skipped)
    let mut last_field: Option<Option<String>> = None;
    let flush = |d: &mut TypedDoc, owner: &mut Option<Option<usize>>, fields: &mut BTreeMap<String, TySet>| {
        if let Some(o) = owner.take() {
            let f = std::mem::take(fields);
            match o {
                Some(i) => {
                    if let Some(p) = d.params.get_mut(i) {
                        put_fields(&mut p.1, f);
                    }
                }
                None => put_fields(&mut d.returns, f),
            }
        }
        fields.clear();
    };
    for (row, raw) in lines {
        let t = raw.trim();
        if t.is_empty() {
            continue;
        }
        if let Some(s) = header(t) {
            last_field = None;
            flush(&mut d, &mut owner, &mut fields);
            sec = s;
            continue;
        }
        // `* Ключ - Тип - описание` (one star: the first level; deeper levels are skipped)
        if let Some(rest) = t.strip_prefix('*') {
            if rest.starts_with('*') || owner.is_none() {
                last_field = Some(None);
                continue;
            }
            let (name, after) = rest.split_once('-').unwrap_or((rest, ""));
            // `*Код (Число), *Тело (Строка).` — not the `* Ключ - Тип` form: the first word is the key
            let name = name.trim().split(|c: char| c.is_whitespace() || c == '(' || c == ',').next().unwrap_or("").to_string();
            let ty_text = after.split(" - ").next().unwrap_or("").trim();
            if ty_text.is_empty() {
                d.untyped_fields.push((name.clone(), *row));
            }
            last_field = Some(Some(name.clone()));
            fields.insert(name, if ty_text.is_empty() { TySet::any() } else { parse(ty_text.trim_end_matches(':')) });
            continue;
        }
        // `//          - СписокЗначений - ...`: one more type of the parameter or the return value above
        if let Some(rest) = t.strip_prefix('-') {
            let ty_text = rest.trim().split(" - ").next().unwrap_or("").trim().trim_end_matches(':');
            if !ty_text.is_empty() {
                let ty = parse(ty_text);
                match &last_field {
                    Some(Some(k)) => {
                        if let Some(f) = fields.get_mut(k) {
                            *f = if f.unknown() { ty } else { f.union(&ty) };
                        }
                        continue;
                    }
                    Some(None) => continue,
                    None => {}
                }
                match (sec, owner) {
                    (Sec::Params, Some(Some(i))) => {
                        if let Some(p) = d.params.get_mut(i) {
                            p.1 = if p.2 { p.1.union(&ty) } else { ty };
                            p.2 = true;
                        }
                        continue;
                    }
                    (Sec::Returns, _) if d.returns_given => {
                        d.returns = d.returns.union(&ty);
                        owner = Some(None);
                        continue;
                    }
                    _ => {}
                }
            }
        }
        let low = t.to_lowercase();
        match sec {
            Sec::Params => {
                if let Some((name, rest)) = t.split_once('-') {
                    let name = name.trim();
                    if !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_') {
                        last_field = None;
                        flush(&mut d, &mut owner, &mut fields);
                        let ty = rest.split(" - ").next().unwrap_or("").trim();
                        let given = !ty.is_empty();
                        d.params.push((name.to_string(), if given { parse(ty.trim_end_matches(':')) } else { TySet::any() }, given));
                        owner = Some(Some(d.params.len() - 1));
                        continue;
                    }
                }
                if (low.starts_with("см.") || low.starts_with("see ")) && d.params.is_empty() {
                    d.link = true;
                }
            }
            Sec::Returns => {
                // continuation lines of a description do not start with a type: only the first line counts,
                // and the lines `Тип - ...` of a list of variants
                if !d.returns_given || t.contains(" - ") || t.ends_with(':') {
                    last_field = None;
                    flush(&mut d, &mut owner, &mut fields);
                    let ty = types_of_line(t);
                    if !ty.unknown() || low.starts_with("см.") || low.starts_with("произвольный") {
                        d.returns = if d.returns_given { d.returns.union(&ty) } else { ty };
                        d.returns_given = true;
                        owner = Some(None);
                    }
                }
            }
            Sec::Text => d.link |= low.starts_with("см.") || low.starts_with("see "),
            Sec::Other => {}
        }
    }
    flush(&mut d, &mut owner, &mut fields);
    d
}

/// The export methods of a module text with the types of their descriptions (for the calls from other
/// modules: `ОбщийМодуль.Метод(...)`).
pub fn exports(text: &str) -> Vec<super::meta::Export> {
    let m = Module::parse("", text);
    m.methods()
        .into_iter()
        .filter(|f| f.is_export())
        .map(|f| {
            let doc = typed_doc(&m, &f).unwrap_or_default();
            let params = f
                .params()
                .into_iter()
                .filter_map(|p| p.child_by_field_name("name"))
                .map(|p| {
                    let n = m.src(p).to_string();
                    let ty = doc.params.iter().find(|d| d.0.eq_ignore_ascii_case(&n) || d.0.to_lowercase() == n.to_lowercase()).map(|d| d.1.clone()).unwrap_or_else(TySet::any);
                    (n, ty)
                })
                .collect();
            super::meta::Export {
                name: m.src(f.name()).to_string(),
                function: f.is_function(),
                params,
                returns: if doc.returns_given { doc.returns } else { TySet::any() },
            }
        })
        .collect()
}

/// A type written in a comment after a statement: `М = Новый Массив; // Массив Из Строка`.
pub fn trailing(comment: &str) -> Option<TySet> {
    let t = comment.trim_start_matches('/').trim();
    let first = t.split_whitespace().next()?;
    let base = first.trim_end_matches([',', ';', ':']);
    if super::known(&super::canon(base)) || super::meta::split_type(&super::canon(base)).is_some() {
        Some(parse(t.split(" - ").next().unwrap_or(t)))
    } else {
        None
    }
}

#[allow(dead_code)]
fn _ty(_: Ty) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(text: &str) -> TypedDoc {
        let lines: Vec<(usize, String)> = text.lines().enumerate().map(|(i, l)| (i, l.trim_start_matches('/').to_string())).collect();
        read(&lines)
    }

    #[test]
    fn reads_types_and_keys() {
        let d = doc("// Описание.\n// Параметры:\n//  А - Число, Строка - первое.\n//  Б - Структура:\n//   * Ключ - Булево - ключ.\n//   * Без -\n//  В - описание без типа\n// Возвращаемое значение:\n//  Массив Из Строка - строки.\n");
        assert_eq!(d.params.len(), 3);
        assert_eq!(d.params[0].1.text(), "Число, Строка");
        let f = d.params[1].1.tys[0].fields.as_ref().unwrap();
        assert_eq!(f["Ключ"].text(), "Булево");
        assert_eq!(d.untyped_fields.len(), 1);
        assert_eq!(d.untyped_fields[0].0, "Без");
        // «описание без типа»: the first word is taken as a type the check does not know
        assert!(d.params[2].2);
        assert!(d.returns_given);
        assert_eq!(d.returns.text(), "Массив Из Строка");
        let d = doc("// Возвращаемое значение:\n//  Структура:\n//  * Имя - Строка - имя.\n");
        assert_eq!(d.returns.tys[0].fields.as_ref().unwrap().len(), 1);
    }

    #[test]
    fn reads_types_on_the_next_lines() {
        // the types of a parameter and of the return value one a line: `- Тип - описание`
        let d = doc("// Параметры:\n//  Список - Массив\n//         - СписокЗначений - коллекция.\n//  Б - Число - б.\n// Возвращаемое значение:\n//  Строка - текст\n//  - Неопределено - нет.\n");
        assert_eq!(d.params[0].1.text(), "Массив, СписокЗначений");
        assert_eq!(d.params[1].1.text(), "Число");
        assert_eq!(d.returns.text(), "Строка, Неопределено");
        // under a key: one more type of the key, not of the value
        let d = doc("// Возвращаемое значение:\n//  Структура:\n//   * Ждать - Число\n//           - Неопределено - сколько ждать.\n//   * Имя - Строка - имя.\n");
        assert_eq!(d.returns.text(), "Структура");
        let f = d.returns.tys[0].fields.as_ref().unwrap();
        assert_eq!((f["Ждать"].text(), f["Имя"].text()), ("Число, Неопределено".to_string(), "Строка".to_string()));
    }
}
