//! studio: the language of the window — Russian (default), English, Uzbek (the new Latin alphabet: ö, ğ, ş, ç).
//!
//! The Russian text is the key: `tr("Открыть")` gives the text of the chosen language from
//! `i18n/strings.tsv` (`ru<TAB>en<TAB>uz` a line), the Russian one when the line is not there.
//! `trf("Найдено: {}", &[&n])` fills `{}` in order. A test checks that every `tr`/`trf` of the sources has
//! its line, with English and Uzbek.

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    Ru,
    En,
    Uz,
}

impl Lang {
    pub const ALL: [Lang; 3] = [Lang::Ru, Lang::En, Lang::Uz];

    pub fn code(self) -> &'static str {
        match self {
            Lang::Ru => "ru",
            Lang::En => "en",
            Lang::Uz => "uz",
        }
    }

    /// The name of the language in itself.
    pub fn name(self) -> &'static str {
        match self {
            Lang::Ru => "Русский",
            Lang::En => "English",
            Lang::Uz => "Özbekça",
        }
    }

    pub fn by_code(code: &str) -> Lang {
        Lang::ALL.into_iter().find(|l| l.code() == code).unwrap_or_default()
    }
}

static LANG: AtomicU8 = AtomicU8::new(0);

pub fn set(l: Lang) {
    LANG.store(l as u8, Ordering::Relaxed);
}

pub fn lang() -> Lang {
    match LANG.load(Ordering::Relaxed) {
        1 => Lang::En,
        2 => Lang::Uz,
        _ => Lang::Ru,
    }
}

pub const TABLE: &str = include_str!("../i18n/strings.tsv");

/// The lines of the table: Russian → (English, Uzbek).
pub fn table() -> &'static HashMap<&'static str, (&'static str, &'static str)> {
    static T: OnceLock<HashMap<&'static str, (&'static str, &'static str)>> = OnceLock::new();
    T.get_or_init(|| {
        TABLE
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
            .filter_map(|l| {
                let mut p = l.split('\t').map(unescape);
                Some((p.next()?, (p.next()?, p.next()?)))
            })
            .collect()
    })
}

/// `\n` of the table is a line break.
fn unescape(s: &'static str) -> &'static str {
    if s.contains("\\n") { Box::leak(s.replace("\\n", "\n").into_boxed_str()) } else { s }
}

/// The text in a language.
pub fn tr_in(l: Lang, ru: &'static str) -> &'static str {
    if l == Lang::Ru {
        return ru;
    }
    match table().get(ru) {
        Some((en, uz)) => {
            let s = if l == Lang::En { *en } else { *uz };
            if s.is_empty() {
                untranslated(ru);
                ru
            } else {
                s
            }
        }
        None => {
            untranslated(ru);
            ru
        }
    }
}

/// STUDIO_I18N=1: every text with no translation, once, to stderr (to find them in the running window).
fn untranslated(ru: &'static str) {
    static TRACE: OnceLock<bool> = OnceLock::new();
    static SEEN: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
    if !*TRACE.get_or_init(|| std::env::var_os("STUDIO_I18N").is_some()) {
        return;
    }
    if let Ok(mut seen) = SEEN.lock() {
        if !seen.contains(&ru) {
            seen.push(ru);
            eprintln!("untranslated: {ru}");
        }
    }
}

/// The text in the chosen language.
pub fn tr(ru: &'static str) -> &'static str {
    tr_in(lang(), ru)
}

/// The text with `{}` filled in order.
pub fn trf(ru: &'static str, args: &[&dyn Display]) -> String {
    let mut out = String::new();
    let mut parts = tr(ru).split("{}");
    if let Some(first) = parts.next() {
        out.push_str(first);
    }
    for (i, p) in parts.enumerate() {
        if let Some(a) = args.get(i) {
            out.push_str(&a.to_string());
        }
        out.push_str(p);
    }
    out
}

/// The `tr("…")` and `trf("…"` texts of a source file.
pub fn keys_in(src: &str) -> Vec<String> {
    let mut out = Vec::new();
    for pat in ["tr(\"", "trf(\""] {
        let mut rest = src;
        while let Some(i) = rest.find(pat) {
            let before = rest[..i].chars().last();
            rest = &rest[i + pat.len()..];
            if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                continue;
            }
            let mut s = String::new();
            let mut chars = rest.chars();
            while let Some(c) = chars.next() {
                match c {
                    '\\' => match chars.next() {
                        Some('n') => s.push('\n'),
                        Some('"') => s.push('"'),
                        Some('\\') => s.push('\\'),
                        Some(o) => s.push(o),
                        None => {}
                    },
                    '"' => break,
                    c => s.push(c),
                }
            }
            out.push(s);
        }
    }
    out
}

/// studio: what is left of the old Uzbek spelling in `text`: ó ǵ, the apostrophes of oʻ gʻ, and words with
/// sh/ch that should be ş/ç. Names that are not Uzbek words (commands, programs) are let through.
pub fn uz_leftovers(text: &str) -> Vec<String> {
    const NOT_UZBEK: &[&str] = &["check", "edtconv", "bash", "sh", "chrome", "cache", "shift"];
    let mut out = Vec::new();
    // ʼ (tutuq belgisi: maʼlumot) stays in the new alphabet
    for c in ['ó', 'Ó', 'ǵ', 'Ǵ', 'ʻ', '‘'] {
        if text.contains(c) {
            out.push(c.to_string());
        }
    }
    for old in ["o'", "g'", "O'", "G'"] {
        if text.contains(old) {
            out.push(old.to_string());
        }
    }
    for w in text.split(|c: char| !c.is_alphanumeric()) {
        let low = w.to_lowercase();
        if (low.contains("sh") || low.contains("ch")) && !NOT_UZBEK.contains(&low.as_str()) {
            out.push(w.to_string());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn falls_back_to_russian_and_fills() {
        assert_eq!(tr_in(Lang::En, "нет такой строки"), "нет такой строки");
        assert_eq!(tr_in(Lang::Ru, "Открыть"), "Открыть");
        assert_eq!(tr_in(Lang::En, "Открыть"), "Open");
        assert_eq!(tr_in(Lang::Uz, "Открыть"), "Oçiş");
        assert_eq!(uz_leftovers("Bólim oʻqish Hisobot"), ["ó", "ʻ", "oʻqish"]);
        assert!(uz_leftovers("Bölim öqiş edtconv check").is_empty());
        assert_eq!(Lang::by_code("uz"), Lang::Uz);
        assert_eq!(Lang::by_code("??"), Lang::Ru);
        assert_eq!(keys_in(r#"a(tr("x"), trf("y {}", &[&1]), attr("no"))"#), ["x", "y {}"]);
    }

    #[test]
    fn table_lines_are_whole_and_uzbek_is_new_latin() {
        for (n, l) in TABLE.lines().enumerate().filter(|(_, l)| !l.trim().is_empty() && !l.starts_with('#')) {
            let p: Vec<&str> = l.split('\t').collect();
            assert_eq!(p.len(), 3, "line {}: {l}", n + 1);
            assert!(p.iter().all(|x| !x.trim().is_empty()), "line {}: {l}", n + 1);
            let uz = p[2];
            // the new alphabet: ö ğ ş ç, no oʻ gʻ o' g'
            // ö ğ ş ç only: no ó ǵ, no oʻ gʻ o' g', no sh/ch (words that are not Uzbek are allowed)
            let left = uz_leftovers(uz);
            assert!(left.is_empty(), "line {}: «{uz}» has {left:?}", n + 1);
            assert_eq!(p[0].matches("{}").count(), p[1].matches("{}").count(), "line {}", n + 1);
            assert_eq!(p[0].matches("{}").count(), p[2].matches("{}").count(), "line {}", n + 1);
        }
    }

    /// Every text of the window has its English and Uzbek line.
    #[test]
    fn every_text_of_the_sources_is_translated() {
        let mut missing = Vec::new();
        for dir in [concat!(env!("CARGO_MANIFEST_DIR"), "/src"), concat!(env!("CARGO_MANIFEST_DIR"), "/../../apps/onec-studio/src")] {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("i18n.rs") {
                    for k in keys_in(&std::fs::read_to_string(&p).unwrap()) {
                        if !table().contains_key(k.as_str()) {
                            missing.push(format!("{}: {k}", p.file_name().unwrap().to_string_lossy()));
                        }
                    }
                }
            }
        }
        missing.sort();
        missing.dedup();
        assert!(missing.is_empty(), "no translation ({}):\n{}", missing.len(), missing.join("\n"));
    }

    /// No Russian text of the window built with `format!` past the translation (use `trf`).
    #[test]
    fn no_russian_format_in_the_window() {
        // texts for logs and data names, not for the window
        const ALLOWED: &[&str] = &["{name}: {:.2} с, кадров: {}", "Подсистемы/{path}"];
        let mut found = Vec::new();
        for dir in [concat!(env!("CARGO_MANIFEST_DIR"), "/src")] {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.extension().is_none_or(|x| x != "rs") {
                    continue;
                }
                let text = std::fs::read_to_string(&p).unwrap();
                let code = text.split("#[cfg(test)]").next().unwrap_or("");
                for part in code.split("format!(").skip(1) {
                    let lit = part.trim_start();
                    let Some(rest) = lit.strip_prefix('"') else { continue };
                    let body: String = rest.chars().take_while(|c| *c != '"').collect();
                    if body.chars().any(|c| ('а'..='я').contains(&c.to_lowercase().next().unwrap_or(c)))
                        && !ALLOWED.contains(&body.as_str())
                    {
                        found.push(format!("{}: {body}", p.file_name().unwrap().to_string_lossy()));
                    }
                }
            }
        }
        assert!(found.is_empty(), "format! with Russian text, use trf:\n{}", found.join("\n"));
    }
}
