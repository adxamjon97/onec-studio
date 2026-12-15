//! A subsystem's command interface (v8conv web/v8-cf-build.js writeCommandInterface):
//! `{7, (0 | 1, n, rows)×6}`, the sections in their fixed order.
use super::ctx::Ctx;
use super::data::r;
use super::tree::is_uuid;
use crate::to_bin::brace::{s, B};
use crate::to_bin::values::{kid, kids, t};
use crate::tree::parse::{self as xml, Element};
use serde_json::Value;

/// `{0, {0, {"B", common}, n, (role, {"B", v})×n}}`, None when a value is not boolean or a role is unknown.
pub fn visibility_record(ctx: &Ctx, visibility: Option<&Element>) -> Option<B> {
    let boolean = |v: &str| match v {
        "true" => Some(B::L(vec![s("B"), B::from("1")])),
        "false" => Some(B::L(vec![s("B"), B::from("0")])),
        _ => None,
    };
    let common = boolean(&t(visibility, "Common"))?;
    let roles = kids(visibility, "Value");
    let mut values = vec![B::from("0"), common, B::from(roles.len())];
    for role in roles {
        let name = role.attr("name").unwrap_or("");
        let id = ctx.ids.get(name).cloned().or_else(|| is_uuid(name).then(|| name.to_string()))?;
        values.push(B::from(id));
        values.push(boolean(&t(Some(role), ""))?);
    }
    Some(B::L(vec![B::from("0"), B::L(values)]))
}

fn by_value(map: &Value, value: &str) -> Option<String> {
    map.as_object()?.iter().find(|(_, v)| v.as_str() == Some(value)).map(|(k, _)| k.clone())
}

fn is_int(v: &str) -> bool {
    let d = v.strip_prefix('-').unwrap_or(v);
    !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())
}

fn id_of(ctx: &Ctx, name: &str) -> Option<String> {
    ctx.ids.get(name).cloned().or_else(|| is_uuid(name).then(|| name.to_string()))
}

fn command(ctx: &Ctx, name: &str) -> Option<B> {
    if is_int(name) {
        return Some(B::L(vec![B::from(name)]));
    }
    if let Some((code, id)) = name.split_once(':') {
        if is_int(code) && id.len() == 36 && is_uuid(id) && id.bytes().all(|b| b == b'-' || b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
            return Some(B::L(vec![B::from(code), B::from(id)]));
        }
    }
    let Some(i) = name.rfind(".StandardCommand.") else {
        return ctx.ids.get(name).map(|id| B::L(vec![B::from("0"), B::from(id.as_str())]));
    };
    let (owner, cmd) = (&name[..i], &name[i + ".StandardCommand.".len()..]);
    if cmd.is_empty() || cmd.contains('.') {
        return ctx.ids.get(name).map(|id| B::L(vec![B::from("0"), B::from(id.as_str())]));
    }
    let kind: Vec<&str> = owner.split('.').step_by(2).collect();
    let kind = kind.join(".");
    let prefix = format!("{kind} ");
    let key = r(&["ci", "std"]).as_object()?.iter().find(|(k, v)| k.starts_with(&prefix) && v.as_str() == Some(cmd)).map(|(k, _)| k.clone())?;
    let id = ctx.ids.get(owner)?;
    Some(B::L(vec![B::from(&key[prefix.len()..]), B::from(id.as_str())]))
}

fn group(ctx: &Ctx, name: &str) -> Option<String> {
    id_of(ctx, name.strip_prefix('?').unwrap_or(name)).or_else(|| by_value(r(&["ci", "groups"]), name))
}

fn row(ctx: &Ctx, section: &str, el: &Element) -> Option<Vec<B>> {
    let name = el.attr("name").unwrap_or("");
    Some(match section {
        "CommandsVisibility" => vec![command(ctx, name)?, visibility_record(ctx, kid(Some(el), "Visibility"))?],
        "CommandsPlacement" => {
            let reference = command(ctx, name)?;
            let g = group(ctx, &t(Some(el), "CommandGroup"))?;
            let p = t(Some(el), "Placement");
            let placement = match p.strip_prefix('?').filter(|x| is_int(x)) {
                Some(raw) => raw.to_string(),
                None => by_value(r(&["ci", "place"]), &p)?,
            };
            vec![reference, B::from(g), B::from(placement)]
        }
        "CommandsOrder" => {
            let reference = command(ctx, name)?;
            vec![B::from(group(ctx, &t(Some(el), "CommandGroup"))?), reference]
        }
        "SubsystemsOrder" => {
            let n = t(Some(el), "");
            vec![B::from(if n.is_empty() { super::tree::NIL.to_string() } else { id_of(ctx, &n)? })]
        }
        "GroupsOrder" => vec![B::from(group(ctx, &t(Some(el), ""))?)],
        _ => vec![B::from(id_of(ctx, name)?), visibility_record(ctx, kid(Some(el), "Visibility"))?],
    })
}

pub fn write_command_interface(ctx: &mut Ctx, stream: &str, path: &str) {
    let Some(src) = ctx.file_str(path) else { return };
    let doc = match xml::parse(&src) {
        Ok(d) if d.local == "CommandInterface" => d,
        _ => {
            ctx.note(format!("{path}: неверный корень командного интерфейса"));
            return;
        }
    };
    const SECTIONS: [(&str, &str); 6] = [
        ("CommandsVisibility", "Command"),
        ("CommandsPlacement", "Command"),
        ("CommandsOrder", "Command"),
        ("SubsystemsOrder", "Subsystem"),
        ("GroupsOrder", "Group"),
        ("SubsystemsVisibility", "Subsystem"),
    ];
    let mut record = vec![B::from("7")];
    for (section, tag) in SECTIONS {
        let elements = kids(kid(Some(&doc), section), tag);
        if elements.is_empty() {
            record.push(B::from("0"));
            continue;
        }
        record.push(B::from("1"));
        record.push(B::from(elements.len()));
        for el in elements {
            match row(ctx, section, el) {
                Some(cells) => record.extend(cells),
                None => {
                    let what = el.attr("name").map(str::to_string).unwrap_or_else(|| t(Some(el), ""));
                    ctx.note(format!("{path}: не распознана запись {section} {what}"));
                    return;
                }
            }
        }
    }
    super::build::emit(ctx, stream, &B::L(record));
}
