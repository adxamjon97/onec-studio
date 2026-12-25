//! Colours and fonts of form elements (port of v8-template-xml.js colorText, fontText, fontAttrs; MIT).
use super::core::*;
use crate::to_bin::brace::B;
use crate::to_bin::form::data::tx;

fn n(x: Option<&B>) -> f64 {
    match x {
        None => f64::NAN,
        Some(b) => {
            let s = js(b);
            let s = s.trim();
            if s.is_empty() { 0.0 } else { s.parse().unwrap_or(f64::NAN) }
        }
    }
}
fn txt(x: Option<&B>) -> String {
    match x {
        Some(B::S(s)) => s.clone(),
        None => String::new(),
        Some(b) => js(b),
    }
}
fn boolx(x: Option<&B>) -> &'static str {
    if js_opt(x) == "1" { "true" } else { "false" }
}
fn idx(name: &str, i: f64) -> Option<String> {
    if i.is_nan() || i < 0.0 {
        return None;
    }
    tx(name).get(i as usize)?.as_str().map(String::from)
}
fn key(name: &str, k: &str) -> Option<String> {
    tx(name).get(k)?.as_str().map(String::from)
}
fn num_text(v: f64) -> String {
    if v.fract() == 0.0 { format!("{}", v as i64) } else { format!("{v}") }
}

/// A colour cell `{n, kind, {value…}}` as a form writes it; None for an automatic one.
/// `names`: id → the full name of a configuration object (a style item), none for an external file.
pub fn color_text(c: Option<&B>, names: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let c = list(c)?;
    if c.len() < 3 {
        return None;
    }
    let v = list(c.get(2))?;
    let kind = n(c.get(1));
    if kind == 0.0 {
        let bgr = n(v.first()) as i64;
        return Some(format!("#{:02X}{:02X}{:02X}", bgr & 255, (bgr >> 8) & 255, (bgr >> 16) & 255));
    }
    if kind == 1.0 {
        return idx("WIN_COLORS", n(v.first())).map(|x| format!("win:{x}"));
    }
    if kind == 2.0 {
        return idx("WEB_COLORS", n(v.first()) - 1.0).map(|x| format!("web:{x}"));
    }
    if kind == 3.0 {
        if v.len() > 1 {
            let id = js(&v[1]);
            return Some(match names(&id) {
                Some(nm) => format!("style:{}", nm.strip_prefix("StyleItem.").unwrap_or(&nm)),
                None => format!("0:{id}"),
            });
        }
        let v0 = js_opt(v.first());
        if let Some(s) = key("STYLE_COLORS", &v0) {
            return Some(format!("style:{s}"));
        }
        return Some(if digits(v0.strip_prefix('-').unwrap_or(&v0)) { v0 } else { format!("style:{v0}") });
    }
    if kind == 4.0 {
        if v.len() > 1 {
            let id = js(&v[1]);
            return match names(&id) {
                Some(nm) if nm.starts_with("PaletteColor.") => Some(format!("pal:{}", &nm[13..])),
                _ if is_uuid(&id) => Some(format!("#@0:{id}")),
                _ => None,
            };
        }
        if n(v.first()) > 0.0 || is(c.get(3), "5") {
            return key("PALETTE_COLORS", &num_text(n(v.first()))).map(|x| format!("pal:{x}"));
        }
    }
    None
}

/// The attributes of `<Font …/>` from its cell; None for the automatic font.
pub fn font_text(f: Option<&B>, names: &dyn Fn(&str) -> Option<String>, raw_style_ref: bool, compatibility: f64) -> Option<String> {
    let f = list(f)?;
    if f.len() < 3 || (n(f.get(1)) == 3.0 && (n(f.get(2)) == 0.0 || n(f.get(2)).is_nan())) || n(f.get(1)) == 4.0 {
        return None;
    }
    Some(font_attrs(f, names, compatibility, raw_style_ref))
}

fn font_attrs(f: &[B], names: &dyn Fn(&str) -> Option<String>, compatibility: f64, raw_style_ref: bool) -> String {
    let kind = n(f.get(1));
    if kind == 0.0 {
        let (mut face, mut at) = (String::new(), 0usize);
        for (k, x) in f.iter().enumerate().skip(3) {
            if let B::S(s) = x {
                face = s.clone();
                at = k;
                break;
            }
        }
        let scale = f.get(at + 2).map(js).unwrap_or_else(|| "100".into());
        return format!(
            " faceName=\"{}\" height=\"{}\" bold=\"{}\" italic=\"{}\" underline=\"{}\" strikeout=\"{}\" kind=\"Absolute\" scale=\"{scale}\"",
            esc_attr(&face),
            num_text(n(f.get(3)) / 10.0),
            if n(f.get(7)) >= 600.0 { "true" } else { "false" },
            boolx(f.get(8)),
            boolx(f.get(9)),
            boolx(f.get(10))
        );
    }
    let flags = n(f.get(2));
    let flags = if flags.is_nan() { 0 } else { flags as i64 };
    let mut at2 = 3;
    let mut out = String::new();
    if kind == 1.0 || kind == 2.0 {
        let r = f.get(at2).and_then(|x| x.list()).cloned().unwrap_or_default();
        at2 += 1;
        let id = r.last().map(js).unwrap_or_default();
        if kind == 1.0 {
            let sys = idx("SYS_FONTS", n(r.last())).unwrap_or(id.clone());
            out += &format!(" ref=\"sys:{sys}\"");
        } else if r.len() == 1 && key("STYLE_FONTS", &id).is_none() {
            out += &format!(" ref=\"{}\"", esc_attr(&id));
        } else if raw_style_ref && r.len() == 2 && is(r.first(), "0") && names(&id).is_none() {
            out += &format!(" ref=\"0:{}\"", esc_attr(&id));
        } else {
            let name = if r.len() > 1 {
                names(&id).map(|x| x.strip_prefix("StyleItem.").unwrap_or(&x).to_string()).unwrap_or(id.clone())
            } else {
                key("STYLE_FONTS", &id).unwrap_or_default()
            };
            out += &format!(" ref=\"style:{}\"", esc_attr(&name));
        }
    }
    let mut fields: Vec<(&str, Option<B>)> = Vec::new();
    for (name, bit) in [("height", 2), ("bold", 4), ("italic", 8), ("underline", 16), ("strikeout", 32)] {
        if flags & bit != 0 {
            fields.push((name, f.get(at2).cloned()));
            at2 += 1;
        }
    }
    if is(f.first(), "6") && flags & 64 != 0 {
        at2 += 1;
    }
    let face = if flags & 1 != 0 {
        let x = f.get(at2).cloned();
        at2 += 1;
        x
    } else {
        None
    };
    let field = |k: &str| fields.iter().find(|(x, _)| *x == k).and_then(|(_, v)| v.clone());
    if let Some(fc) = face {
        out += &format!(" faceName=\"{}\"", esc_attr(&txt(Some(&fc))));
    }
    if let Some(h) = field("height") {
        out += &format!(" height=\"{}\"", num_text(n(Some(&h)) / 10.0));
    }
    if let Some(b) = field("bold") {
        out += &format!(" bold=\"{}\"", if n(Some(&b)) >= 600.0 { "true" } else { "false" });
    }
    for k in ["italic", "underline", "strikeout"] {
        if let Some(x) = field(k) {
            out += &format!(" {k}=\"{}\"", boolx(Some(&x)));
        }
    }
    let kinds = ["Absolute", "WindowsFont", "StyleItem", "AutoFont"];
    let kn = if kind >= 0.0 && (kind as usize) < 4 && kind.fract() == 0.0 { kinds[kind as usize].to_string() } else { num_text(kind) };
    out += &format!(" kind=\"{kn}\"");
    let scale = f.get(at2 + 1);
    let omit = is(scale, "100") && compatibility > 0.0 && compatibility < 80307.0;
    if flags & 512 != 0 && !omit {
        out += &format!(" scale=\"{}\"", js_opt(scale));
    }
    out
}
