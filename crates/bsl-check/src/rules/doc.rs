//! Method descriptions (the comment above a method), read the way the 1C standard writes them:
//! `Параметры:` with `Имя - Тип - описание` lines, `Возвращаемое значение:` with type lines,
//! and `См. ...` links.
use crate::module::Method;
use crate::Module;

#[derive(Default, Debug)]
pub struct Doc {
    /// (name, has a type) for each `Имя - Тип ...` line of `Параметры:`, in order.
    pub params: Vec<(String, bool)>,
    /// The lines under `Возвращаемое значение:`.
    pub returns: Vec<String>,
    /// `См. Метод()` / `See Method()`.
    pub links: bool,
}

#[derive(PartialEq)]
enum Section {
    Text,
    Params,
    Returns,
    Other,
}

fn header(t: &str) -> Option<Section> {
    let h = t.trim_end_matches(':').trim().to_lowercase();
    let colon = t.trim_end().ends_with(':');
    match h.as_str() {
        "параметры" | "parameters" if colon => Some(Section::Params),
        "возвращаемое значение" | "returns" | "return value" if colon => Some(Section::Returns),
        "пример" | "example" | "примеры" | "examples" | "варианты вызова" | "call options" if colon => Some(Section::Other),
        _ => None,
    }
}

fn is_link(t: &str) -> bool {
    let l = t.to_lowercase();
    l.starts_with("см.") || l.starts_with("see ")
}

/// `... см. Метод ...` anywhere in the text of the description (BSL LS takes the method as described there).
fn has_link(t: &str) -> bool {
    let l = t.to_lowercase();
    l.split_whitespace().collect::<Vec<_>>().windows(2).any(|w| (w[0] == "см." || w[0] == "see") && w[1].chars().next().is_some_and(|c| c.is_alphabetic()))
}

/// `Имя - Тип - описание`: the name and whether a type follows.
fn param_line(t: &str) -> Option<(String, bool)> {
    let (name, rest) = t.split_once('-')?;
    let name = name.trim();
    if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return None;
    }
    let types = rest.split(" - ").next().unwrap_or("").trim();
    Some((name.to_string(), !types.is_empty()))
}

/// The description of a method, if it has one.
pub fn method_doc(m: &Module, f: &Method) -> Option<Doc> {
    let lines = f.description(m);
    if lines.is_empty() {
        return None;
    }
    let mut doc = Doc::default();
    let mut sec = Section::Text;
    let mut seen_returns = false;
    // the indent of the parameter lines: a deeper line goes on with the description above it
    let mut indent: Option<usize> = None;
    for c in lines {
        let raw = m.src(c).trim_start_matches('/');
        let t = raw.trim();
        if let Some(s) = header(t) {
            // the sections go in their order: «Параметры:» after the returned value is its text
            if !(s == Section::Params && seen_returns) {
                seen_returns |= s == Section::Returns;
                sec = s;
                continue;
            }
        }
        if t.is_empty() {
            continue;
        }
        match sec {
            Section::Params => {
                let depth = raw.len() - raw.trim_start().len();
                if indent.is_some_and(|i| depth > i) {
                    continue;
                }
                if let Some(p) = param_line(t) {
                    indent.get_or_insert(depth);
                    doc.params.push(p);
                } else if is_link(t) && doc.params.is_empty() {
                    doc.links = true;
                }
            }
            Section::Returns => doc.returns.push(t.to_string()),
            Section::Text => doc.links |= is_link(t) || has_link(t),
            Section::Other => {}
        }
    }
    Some(doc)
}
