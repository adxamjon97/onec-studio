//! Цвета, шрифты, картинки, источник команд и сборка записи элемента
//! (перенос v8-form-build.js: colorCell, fontCell, colorProp, pictureCell, pictureProp, commandSource*, assemble,
//! buildUserVisible, virtualCompanion).
use super::cells::*;
use super::ctx::Ctx;
use super::data::{item_uuid, t, tx};
use super::rules::{is_record, Skel};
use crate::to_bin::brace::B;
use crate::tree::parse::Element;
use regex::Regex;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::LazyLock;

pub fn tk(s: impl Into<String>) -> B {
    B::T(s.into())
}
fn l(v: Vec<B>) -> B {
    B::L(v)
}
fn is_uuid(s: &str) -> bool {
    static R: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$").unwrap());
    R.is_match(s)
}
/// Обратная таблица: значение -> ключ.
fn invert(v: &Value) -> HashMap<String, String> {
    v.as_object()
        .map(|m| m.iter().filter_map(|(k, x)| x.as_str().map(|x| (x.to_string(), k.clone()))).collect())
        .unwrap_or_default()
}
static STYLE_COLOR_CODE: LazyLock<HashMap<String, String>> = LazyLock::new(|| invert(tx("STYLE_COLORS")));
static STYLE_FONT_CODE: LazyLock<HashMap<String, String>> = LazyLock::new(|| invert(tx("STYLE_FONTS")));
static PALETTE_CODE: LazyLock<HashMap<String, String>> = LazyLock::new(|| invert(tx("PALETTE_COLORS")));
fn str_list(v: &Value) -> Vec<&str> {
    v.as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default()
}

fn style_ref(name: &str, ctx: &Ctx) -> Option<String> {
    if crate::re!(r"^[0-9a-f-]{36}$").is_match(name) {
        return Some(name.into());
    }
    ctx.opts.style_id.as_ref().and_then(|f| f(name))
}

/// `#RRGGBB`, `web:`, `win:`, `style:`, `pal:`, `0:uuid` -> {3, вид, {значение}} (в 8.5 и для палитры - {4, ...}).
pub fn color_cell(v: &str, ctx: &Ctx) -> Option<B> {
    let c = color_cell3(v, ctx)?;
    let palette = v.starts_with("pal:") || v.starts_with("#@0:");
    if ctx.opts.format == "85" || palette {
        let l = c.list().unwrap();
        return Some(l_(vec![tk("4"), l[1].clone(), l[2].clone(), if palette { tk("5") } else { l[1].clone() }]));
    }
    Some(c)
}
fn l_(v: Vec<B>) -> B {
    B::L(v)
}
fn color_cell3(v: &str, ctx: &Ctx) -> Option<B> {
    static HEX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^#([0-9A-Fa-f]{6})$").unwrap());
    static NUM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:style:)?(-?\d+)$").unwrap());
    static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^0:([0-9a-f-]{36})$").unwrap());
    static PAL_ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^#@0:([0-9a-f-]{36})$").unwrap());
    let c3 = |k: &str, inner: Vec<B>| Some(l(vec![tk("3"), tk(k), l(inner)]));
    if v == "auto" {
        return c3("4", vec![tk("0")]);
    }
    if let Some(m) = HEX.captures(v) {
        let rgb = u32::from_str_radix(&m[1], 16).unwrap();
        return c3("0", vec![tk((((rgb & 255) << 16) | (rgb & 0xff00) | (rgb >> 16)).to_string())]);
    }
    if let Some(n) = v.strip_prefix("web:") {
        if let Some(i) = str_list(tx("WEB_COLORS")).iter().position(|x| *x == n) {
            return c3("2", vec![tk((i + 1).to_string())]);
        }
    }
    if let Some(n) = v.strip_prefix("win:") {
        if let Some(i) = str_list(tx("WIN_COLORS")).iter().position(|x| *x == n) {
            return c3("1", vec![tk(i.to_string())]);
        }
    }
    if let Some(n) = v.strip_prefix("pal:") {
        if let Some(code) = PALETTE_CODE.get(n) {
            return c3("4", vec![tk(code.clone())]);
        }
        let id = ctx.opts.palette_id.as_ref().and_then(|f| f(n))?;
        return c3("4", vec![tk("0"), tk(id)]);
    }
    if let Some(m) = NUM.captures(v) {
        if tx("STYLE_COLORS").get(&m[1]).is_none() {
            return c3("3", vec![tk(&m[1])]);
        }
    }
    if let Some(n) = v.strip_prefix("style:") {
        if let Some(code) = STYLE_COLOR_CODE.get(n) {
            return c3("3", vec![tk(code.clone())]);
        }
        let id = style_ref(n, ctx)?;
        return c3("3", vec![tk("0"), tk(id)]);
    }
    if let Some(m) = ID.captures(v) {
        return c3("3", vec![tk("0"), tk(&m[1])]);
    }
    if let Some(m) = PAL_ID.captures(v) {
        return c3("4", vec![tk("0"), tk(&m[1])]);
    }
    None
}

/// `<Font ref faceName height bold italic underline strikeout kind scale/>` -> {7, вид, флаги, ...}.
pub fn font_cell(el: &Element, ctx: &Ctx) -> Option<Vec<B>> {
    let a = |n: &str| attr(el, n);
    let kind = match a("kind")? {
        "Absolute" => 0,
        "WindowsFont" => 1,
        "StyleItem" => 2,
        "AutoFont" => 3,
        _ => return None,
    };
    let mut f = font_cell7(el, ctx, kind)?;
    if ctx.opts.format == "85" {
        f[0] = tk("8");
        if kind == 0 {
            f[2] = tk(if a("scale").is_none() { "63" } else { "575" });
            f.splice(11..16, ["0", "0", "0", "0", "0"].map(tk));
            f.push(tk("0"));
        }
    }
    Some(f)
}
fn js_round10(h: &str) -> String {
    let v: f64 = h.trim().parse().unwrap_or(f64::NAN);
    if v.is_nan() {
        return "NaN".into();
    }
    ((v * 10.0 + 0.5).floor() as i64).to_string()
}
fn font_cell7(el: &Element, ctx: &Ctx, kind: i32) -> Option<Vec<B>> {
    let a = |n: &str| attr(el, n);
    let b = |x: Option<&str>| tk(if x == Some("true") { "1" } else { "0" });
    let w = |x: Option<&str>| tk(if x == Some("true") { "700" } else { "400" });
    if kind == 0 {
        if a("ref").is_some() {
            return None;
        }
        let mut out: Vec<B> = vec![tk("7"), tk("0"), tk("0"), tk(js_round10(a("height").unwrap_or("")))];
        out.extend(["0", "0", "0"].map(tk));
        out.extend([w(a("bold")), b(a("italic")), b(a("underline")), b(a("strikeout"))]);
        out.extend(["1", "3", "2", "1", "34"].map(tk));
        out.push(super::cells::fs(a("faceName").unwrap_or("")));
        out.push(tk("1"));
        out.push(tk(a("scale").unwrap_or("100")));
        return Some(out);
    }
    let mut out = vec![tk("7"), tk(kind.to_string()), tk("0")];
    let mut flags = 0;
    let rf = a("ref").unwrap_or("");
    if kind == 1 {
        let sys = str_list(tx("SYS_FONTS")).iter().position(|x| *x == rf.strip_prefix("sys:").unwrap_or(rf))?;
        out.push(l(vec![tk(sys.to_string())]));
    }
    if kind == 2 {
        static NUM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^-?\d+$").unwrap());
        if NUM.is_match(rf) {
            out.push(l(vec![tk(rf)]));
        } else if rf.starts_with("0:") && is_uuid(&rf[2..].to_lowercase()) {
            out.push(l(vec![tk("0"), tk(rf[2..].to_lowercase())]));
        } else if let Some(n) = rf.strip_prefix("style:") {
            match STYLE_FONT_CODE.get(n) {
                Some(code) => out.push(l(vec![tk(code.clone())])),
                None => out.push(l(vec![tk("0"), tk(style_ref(n, ctx)?)])),
            }
        } else {
            return None;
        }
    }
    if a("height").is_some() {
        flags |= 2;
        out.push(tk(js_round10(a("height").unwrap())));
    }
    if a("bold").is_some() {
        flags |= 4;
        out.push(w(a("bold")));
    }
    for (n, f) in [("italic", 8), ("underline", 16), ("strikeout", 32)] {
        if a(n).is_some() {
            flags |= f;
            out.push(b(a(n)));
        }
    }
    if let Some(face) = a("faceName") {
        flags |= 1;
        out.push(super::cells::fs(face));
    }
    if a("scale").is_some() {
        flags |= 512;
    }
    out[2] = tk(flags.to_string());
    out.push(tk("1"));
    out.push(tk(a("scale").filter(|s| !s.is_empty()).unwrap_or("100")));
    Some(out)
}

fn path_at(v: &Value) -> Option<Vec<usize>> {
    v.as_array().map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as usize)).collect())
}
fn joined(c: &[B]) -> String {
    c.iter().map(|x| x.token().map(String::from).unwrap_or_else(|| ser(x))).collect::<Vec<_>>().join(",")
}

/// Цвет или шрифт по COLOR_PATHS: true, если свойство разобрано.
pub fn color_prop(c: &mut B, tag: &str, name: &str, el: &Element, ctx: &mut Ctx) -> bool {
    let Some(pa) = t("COLOR_PATHS").get(tag).and_then(|m| m.get(name)).and_then(path_at) else { return false };
    if tag == "InputField"
        && pa.len() == 3
        && pa[0] == 39
        && pa[1] == 62
        && !ensure_parent(c, &pa, t("MULTIPLE_VALUES_DEFAULT").as_str().unwrap_or(""))
    {
        ctx.note(format!("{tag}.{name}: нет блока множественных значений"));
        return true;
    }
    let is_font = name.ends_with("Font");
    let v = text(Some(el), "");
    let cell = if is_font { font_cell(el, ctx) } else { color_cell(&v, ctx).and_then(|c| c.list().cloned()) };
    let Some(mut cell) = cell else {
        if is_font {
            let attrs: serde_json::Map<String, Value> =
                el.attrs.iter().map(|a| (a.name.clone(), Value::String(a.value.clone()))).collect();
            ctx.note(format!("{tag}.{name} {}", Value::Object(attrs)));
        } else {
            ctx.note(format!("{tag}.{name} {v}"));
        }
        return true;
    };
    let set0 = |cell: &mut Vec<B>, x: &str| {
        if let Some(inner) = cell.get_mut(2).and_then(|c| c.list_mut()) {
            inner[0] = tk(x);
        }
    };
    if tag == "RadioButtonField" && name == "TitleFont" && cell[1].token() == Some("3") && cell[2].token() == Some("0") {
        cell[3] = tk("0");
    }
    if tag == "Button" && name == "BackColor" && v == "auto" {
        set0(&mut cell, "-1");
    }
    let f83 = ctx.opts.format == "83";
    if f83 && tag == "Popup" && name == "BackColor" && v == "auto" {
        set0(&mut cell, "55295");
    }
    if f83 && tag == "LabelDecoration" && name == "TextColor" && v == "auto" {
        set0(&mut cell, "2");
    }
    let old = ctx.opts.compat > 0 && ctx.opts.compat < 80300;
    if f83 && old {
        if is_font && joined(&cell) == "7,3,0,1,100" {
            cell[3] = tk("0");
        }
        if !is_font && (name == "TextColor" || name == "TitleTextColor") && v == "auto" {
            set0(&mut cell, if name == "TitleTextColor" { "-21" } else { "-1" });
        }
    }
    if ctx.opts.format == "85" && old && is_font && joined(&cell) == "8,3,0,1,100" {
        cell = ["7", "3", "0", "0", "100"].map(tk).to_vec();
    }
    if !set_at(c, &pa, B::L(cell)) {
        ctx.note(format!("{tag}.{name}: нет ячейки"));
    }
    true
}

// ---------------------------------------------------------------- картинки

pub fn is_picture(a: &B) -> bool {
    static INT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^-?[0-9]+$").unwrap());
    let Some(l) = a.list() else { return false };
    l.len() >= 9
        && l[0].token() == Some("4")
        && l[4].token().is_some_and(|x| INT.is_match(x))
        && l[5].token().is_some_and(|x| INT.is_match(x))
        && l[1].token().is_some()
        && l[2].list().is_some()
}

pub(crate) static STD_PIC: LazyLock<HashMap<String, Vec<String>>> = LazyLock::new(|| {
    static NUM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^-?\d+$").unwrap());
    let mut m = HashMap::new();
    if let Some(u) = t("STD_PICTURE_UUID").as_object() {
        for (k, v) in u {
            if let Some(v) = v.as_str() {
                m.insert(v.to_string(), if NUM.is_match(k) { vec![k.clone()] } else { vec!["0".into(), k.clone()] });
            }
        }
    }
    if let Some(n) = t("STD_PICTURE_NUM").as_object() {
        for (k, v) in n {
            if let Some(v) = v.as_str() {
                m.insert(v.to_string(), vec![k.clone()]);
            }
        }
    }
    m
});

/// `<Picture><xr:Ref|xr:Abs/>...` -> {4, вид, ссылка, "", x, y, прозрачность, [данные,] 0, ""}.
pub fn picture_cell(el: &Element, dir: &str, ctx: &mut Ctx, owner: &str) -> Option<B> {
    let rf = text(Some(el), "Ref");
    let abs = text(Some(el), "Abs");
    let px = el.kid("TransparentPixel");
    let lt = tk(if text(Some(el), "LoadTransparent") == "true" { "1" } else { "0" });
    let x = tk(px.and_then(|p| attr(p, "x")).unwrap_or("-1"));
    let y = tk(px.and_then(|p| attr(p, "y")).unwrap_or("-1"));
    if !rf.is_empty() {
        static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^0:([0-9a-f-]{36})$").unwrap());
        let r: Option<Vec<String>> = if rf == "0" {
            Some(vec!["0".into()])
        } else if let Some(n) = rf.strip_prefix("StdPicture.") {
            STD_PIC.get(n).cloned()
        } else if let Some(m) = ID.captures(&rf) {
            Some(vec!["0".into(), m[1].to_string()])
        } else if let Some(n) = rf.strip_prefix("CommonPicture.") {
            ctx.opts.picture_id.as_ref().and_then(|f| f(n)).map(|id| vec!["0".into(), id])
        } else {
            None
        };
        let Some(r) = r else {
            ctx.note(format!("{owner}: картинка {rf}"));
            return None;
        };
        return Some(l(vec![tk("4"), tk("1"), l(r.into_iter().map(tk).collect()), super::cells::fs(String::new()), x, y, lt, tk("0"), super::cells::fs(String::new())]));
    }
    if !abs.is_empty() {
        let data = ctx.opts.file.as_ref().and_then(|f| f(&format!("{dir}{abs}")));
        let Some(data) = data else {
            ctx.note(format!("{owner}: нет файла картинки {dir}{abs}"));
            return None;
        };
        use base64::Engine;
        let b = base64::engine::general_purpose::STANDARD.encode(data);
        return Some(l(vec![
            tk("4"),
            tk("3"),
            l(vec![tk("0")]),
            super::cells::fs(String::new()),
            x,
            y,
            lt,
            l(vec![B::B64(b)]),
            tk("0"),
            super::cells::fs(String::new()),
        ]));
    }
    ctx.note(format!("{owner}: картинка без ссылки"));
    None
}

/// Свойства-картинки вида в порядке выгрузки.
pub fn picture_props(tag: &str) -> Vec<String> {
    let Some(kind) = t("PROPS").get("kinds").and_then(|k| k.get(tag)) else { return vec![] };
    str_list(&kind["order"])
        .into_iter()
        .filter(|n| {
            n.ends_with("Picture") && *n != "PictureColor" && kind["props"].get(*n).and_then(|p| p["kind"].as_str()) == Some("complex")
        })
        .map(String::from)
        .collect()
}
fn picture_paths(c: &B) -> Vec<Vec<usize>> {
    fn scan(a: &B, p: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        let Some(list) = a.list() else { return };
        for (i, v) in list.iter().enumerate() {
            p.push(i);
            if is_picture(v) {
                out.push(p.clone());
            } else if v.list().is_some() && !is_record(v) {
                scan(v, p, out);
            }
            p.pop();
        }
    }
    let mut out = Vec::new();
    scan(c, &mut Vec::new(), &mut out);
    out
}
fn picture_cells(tag: &str, count: usize) -> Option<HashMap<&'static str, usize>> {
    match (tag, count) {
        ("PictureField", 3) => Some(HashMap::from([("HeaderPicture", 0), ("ValuesPicture", 2)])),
        ("CheckBoxField", 2) => Some(HashMap::from([("HeaderPicture", 0)])),
        _ => None,
    }
}

pub fn picture_prop(c: &mut B, tag: &str, name: &str, el: &Element, ctx: &mut Ctx, item_name: &str) -> bool {
    let props = picture_props(tag);
    let Some(j) = props.iter().position(|p| p == name) else { return false };
    let at: Option<Vec<usize>> = if tag == "InputField" {
        let mut at = t("INPUT_FIELD_PICTURES").get(name).and_then(path_at);
        if name == "MultipleValuesPicture" {
            if let Some(p) = &at {
                if !ensure_parent(c, p, t("MULTIPLE_VALUES_DEFAULT").as_str().unwrap_or("")) {
                    at = None;
                }
            }
        }
        at.filter(|p| get_at(c, p).is_some_and(is_picture))
    } else if tag == "Button" && name == "BackPicture" && head(c) == "34" {
        Some(vec![52])
    } else {
        let paths = picture_paths(c);
        let idx = match picture_cells(tag, paths.len()) {
            Some(pm) => pm.get(name).copied(),
            None => Some(j),
        };
        idx.and_then(|i| paths.get(i).cloned())
    };
    let Some(at) = at else {
        ctx.note(format!("{tag}.{name}: нет ячейки картинки"));
        return true;
    };
    if let Some(cell) = picture_cell(el, &format!("Items/{item_name}/"), ctx, &format!("{tag}.{name}")) {
        set_at(c, &at, cell);
    }
    true
}

// ---------------------------------------------------------------- источник команд

fn source_at(tag: &str) -> Option<usize> {
    match tag {
        "CommandBar" => Some(2),
        "ButtonGroup" => Some(1),
        "Popup" => Some(2),
        _ => None,
    }
}
fn form_source() -> String {
    t("FORM_SOURCE_UUID").as_str().unwrap_or(item_uuid()).to_string()
}
fn command_source_pair(v: &str, ctx: &Ctx) -> Option<B> {
    static RAW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(-?\d+):([0-9a-f-]{36})$").unwrap());
    let f = form_source();
    if v == "Form" {
        return Some(l(vec![tk("0"), tk(f)]));
    }
    if let Some(n) = v.strip_prefix("Item.") {
        if let Some(id) = ctx.all_item_ids.get(n) {
            return Some(l(vec![tk(id.clone()), tk(f)]));
        }
    }
    if let Some(m) = RAW.captures(v) {
        return Some(l(vec![tk(&m[1]), tk(&m[2])]));
    }
    t("COMMAND_SOURCES")
        .as_object()
        .and_then(|g| g.iter().find(|(_, x)| x.as_str() == Some(v)).map(|(u, _)| l(vec![tk("0"), tk(u.clone())])))
}
pub fn clear_command_source(c: &mut B, tag: &str) {
    if let Some(at) = source_at(tag) {
        if let Some(b) = c.list_mut().and_then(|l| l.get_mut(20)).and_then(|x| x.list_mut()) {
            while b.len() <= at {
                b.push(crate::to_bin::brace::hole());
            }
            b[at] = l(vec![tk("0")]);
        }
    }
}
pub fn command_source_prop(c: &mut B, tag: &str, v: &str, ctx: &mut Ctx) {
    let pair = command_source_pair(v, ctx);
    let at = source_at(tag);
    let ok = at.is_some() && c.list().and_then(|l| l.get(20)).is_some_and(|x| x.list().is_some()) && pair.is_some();
    if !ok {
        ctx.note(format!("{tag}.CommandSource {v}"));
        return;
    }
    let b = c.list_mut().unwrap()[20].list_mut().unwrap();
    let at = at.unwrap();
    while b.len() <= at {
        b.push(crate::to_bin::brace::hole());
    }
    b[at] = pair.unwrap();
}

/// Дочерний элемент: класс и запись.
pub struct Child {
    pub cls: String,
    pub rec: B,
}

/// Вернуть то, что вынимал canon(): детей на выученное место, спутников после их флагов.
pub fn assemble(
    c: &B,
    sk: &Skel,
    children: &[Child],
    companions: &[(String, B)],
    visibility: Option<B>,
    visibility_at: usize,
) -> Option<B> {
    struct Ins {
        at: usize,
        set: String,
        add: Vec<B>,
    }
    let mut inserts: Vec<Ins> = Vec::new();
    if !children.is_empty() {
        if sk.items < 0 {
            return None;
        }
        inserts.push(Ins {
            at: sk.items as usize,
            set: children.len().to_string(),
            add: children.iter().flat_map(|ch| [tk(ch.cls.clone()), ch.rec.clone()]).collect(),
        });
    }
    for (t, rec) in companions {
        if let Some(f) = sk.flag(t) {
            inserts.push(Ins { at: f, set: "1".into(), add: vec![rec.clone()] });
        }
    }
    inserts.sort_by(|a, b| b.at.cmp(&a.at));
    let mut out = c.list()?.clone();
    for x in inserts {
        out[x.at] = tk(x.set);
        let tail = out.split_off(x.at + 1);
        out.extend(x.add);
        out.extend(tail);
    }
    if let Some(v) = visibility {
        out[visibility_at] = tk("1");
        out.insert(visibility_at + 1, v);
    }
    Some(B::L(out))
}

/// `<UserVisible>`: {0, {0, {"B", общая}, n, (роль, {"B", значение})×n}}.
pub fn build_user_visible(el: &Element, tag: &str, ctx: &mut Ctx) -> Option<B> {
    let common = text(Some(el), "Common");
    let roles: Vec<&Element> = el.kids_named("Value").collect();
    if !(common == "true" || common == "false") || el.children.len() != roles.len() + 1 {
        ctx.note(format!("{tag}.UserVisible не переводится"));
        return None;
    }
    let bv = |v: bool| l(vec![super::cells::fs("B"), tk(if v { "1" } else { "0" })]);
    let mut block = vec![tk("0"), bv(common == "true"), tk(roles.len().to_string())];
    for r in roles {
        let name = attr(r, "name").unwrap_or("");
        let value = text(Some(r), "");
        let id = if name.is_empty() {
            Some("00000000-0000-0000-0000-000000000000".to_string())
        } else if is_uuid(name) {
            Some(name.to_string())
        } else if name.starts_with("Role.") {
            ctx.opts.ref_id.as_ref().and_then(|f| f(name))
        } else {
            None
        };
        match id.filter(|i| is_uuid(i)) {
            Some(id) if value == "true" || value == "false" => {
                block.push(tk(id));
                block.push(bv(value == "true"));
            }
            _ => {
                ctx.note(format!("{tag}.UserVisible: {name}"));
                return None;
            }
        }
    }
    Some(l(vec![tk("0"), l(block)]))
}

/// Части, которые выгрузка показывает без записи: их пустые имена не материализуются.
pub fn virtual_companion(el: &Element, owner: &Element, generated_child: bool) -> bool {
    static POS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[1-9]\d*$").unwrap());
    let name = attr(el, "name");
    if name != Some("") && !(generated_child && name.is_some_and(|n| POS.is_match(n))) {
        return false;
    }
    if !el.text.trim().is_empty() || el.attrs.iter().any(|a| a.local != "name" && a.local != "id" && !a.name.starts_with("xmlns")) {
        return false;
    }
    let tag = el.local.as_str();
    if tag == "ContextMenu" || tag == "AutoCommandBar" || tag == "ExtendedTooltip" {
        return el.children.is_empty();
    }
    let ty = match tag {
        "SearchStringAddition" => "SearchStringRepresentation",
        "ViewStatusAddition" => "ViewStatusRepresentation",
        "SearchControlAddition" => "SearchControl",
        _ => return false,
    };
    if name != Some("") {
        return false;
    }
    let Some(source) = el.kid("AdditionSource") else { return false };
    if source.attrs.iter().any(|a| !a.name.starts_with("xmlns"))
        || source.children.len() != 2
        || text(Some(source), "Item") != attr(owner, "name").unwrap_or("")
        || text(Some(source), "Type") != ty
    {
        return false;
    }
    if source
        .children
        .iter()
        .any(|p| (p.local != "Item" && p.local != "Type") || !p.children.is_empty() || p.attrs.iter().any(|a| !a.name.starts_with("xmlns")))
    {
        return false;
    }
    el.children.iter().all(|p| {
        std::ptr::eq(p, source) || ((p.local == "ContextMenu" || p.local == "ExtendedTooltip") && virtual_companion(p, el, true))
    })
}
