//! Standard commands of forms, tables and fields (port of v8-form-export.js tableCommandSet,
//! tableCommandsShown, tableHasCommand, commandName, commandSource, shortcutText for an external file).
use super::core::*;
use super::ctx::*;
use super::datapath::{data_path, tv};
use crate::to_bin::brace::B;
use crate::to_bin::form::data::{names, t};

pub const COMPOSER_UNGROUP_COMMAND: &str = "23802256-7145-47c7-b379-8d60ca1b1262";
const ADD_MULTIPLE_COMMAND: &str = "6db04d66-8367-4b9d-a368-16742c09f654";
const TABLE_SILENT: &[&str] = &[
    "27bd521a-51c6-4fe7-846d-a98f988774b5", "2e86453d-8958-4c9a-a1b4-b15215eedc2e", "342c531d-dc73-458a-8ac4-6a746916a33b",
    "3dd3bd8a-ac1e-44d6-ac83-e7802642a5e2", "4f834c38-add1-45e4-a9f3-cefe3efac5c9", "6886601d-276c-4d3f-af0a-05c586025608",
    "96e0bc70-f8ff-4732-8119-060923203629", "bdefa701-6685-453e-a02a-3683d0cc16d3", "1c00edb8-a826-4855-9bde-94dbc5f620e5",
    "9758d344-4b1d-4dc9-80bd-81060bc18b2a", "fd8f031f-c168-4e1b-8b0c-15eb3057e688", "07c3d8a2-e24d-4d52-b430-f5f7a131429c",
];
const LIST_ONLY_IDS: &[&str] = &[
    "825c1c15-ef8f-47ab-b002-e6b84b3e5b10", "11761e12-cf32-4826-a175-b23213e3b229", "0f8d6d98-2f8b-405a-b8b3-0538e9d95da5", "0e36114c-5b59-4005-9426-374a6c067e4a",
];
const SELECTION_COMMANDS: &[&str] = &["SelectAll", "DeselectAll", "ShowMultipleSelection"];
const COMPOSER_SELECTION_COMMANDS: &[&str] = &["AddAutoSelectedField", "AddSelectedField", "AddSelectedFieldGroup", "GroupSelectedFields", "SetTitle", "UngroupSelectedFields"];
pub const MAIN_TABLE_COMMANDS: &[&str] = &["Change", "ChangeHistory", "Choose", "Copy", "Create", "CreateFolder", "Delete", "HierarchicalList", "LevelDown", "LevelUp", "List", "MoveItem", "SetDeletionMark", "Tree"];
const ROW_SET_COMMANDS: &[&str] = &["Copy", "Create", "CreateFolder", "Delete", "MoveItem", "SetDeletionMark"];
const VIEW_COMMANDS: &[&str] = &["HierarchicalList", "List", "Tree"];
pub const OBJECT_FORM_COMMANDS: &[&str] = &["Copy", "Delete", "SetDeletionMark", "Write", "WriteAndClose"];
const VALUE_LIST_COMMANDS: &[&str] = &["CheckAll", "Pickup", "UncheckAll"];
const DYNAMIC_LIST_COMMANDS: &[&str] = &["DynamicListStandardSettings", "EditList", "ListSettings", "LoadDynamicListSettings", "Refresh", "SaveDynamicListSettings"];
pub const PLAIN_FORM_COMMANDS: &[&str] = &["RestoreValues", "SaveValues", "Abort", "Ignore", "Retry", "No", "Yes", "OK", "Cancel", "Close", "CustomizeForm", "Help", "OpenFromStandaloneServer", "OpenFromMainServer"];
pub const REPORT_FORM_COMMANDS: &[&str] = &["CancelEdit", "ChangeVariant", "EndEdit", "Generate", "LoadReportSettings", "LoadVariant", "NewWindow", "Print", "ReportSettings", "Save", "SaveReportSettings", "SaveVariant", "StandardSettings"];

pub fn table_command(u: &str) -> Option<&'static str> {
    t("TABLE_COMMANDS").get(u)?.as_str()
}
pub fn named_command(u: &str) -> Option<&'static str> {
    names("commands").get(u)?.as_str()
}
pub fn extra_command(u: &str) -> Option<&'static str> {
    t("EXTRA_COMMANDS").get(u)?.as_str()
}
pub fn learned_command(u: &str) -> Option<&'static str> {
    t("LEARNED_COMMANDS").get(u)?.as_str()
}
fn field_command(tag: &str, u: &str) -> Option<&'static str> {
    t("FIELD_COMMANDS").get(tag)?.get(u)?.as_str()
}

/// What the table's data path points at: no data (Undef), not a dynamic list (Null), a list.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ListAttr {
    Undef,
    Null,
    List(usize),
}
pub fn table_list_attr(ctx: &Ctx, dp: Option<&B>) -> ListAttr {
    let Some(dp) = list(dp) else { return ListAttr::Undef };
    if !is_list(dp.get(1)) || is(dp.first(), "0") {
        return ListAttr::Undef;
    }
    if !is(dp.first(), "1") {
        return ListAttr::Null;
    }
    let id = js_opt(at_c(dp, &[1, 0]));
    match ctx.attr_index(&id) {
        None => ListAttr::Undef,
        Some(i) => {
            let r = &ctx.attrs[i].rec;
            if holds(&r[..r.len().min(8)], "65abad24-838b-4987-8b35-ed9e2bd4d9c8") {
                ListAttr::List(i)
            } else {
                ListAttr::Null
            }
        }
    }
}

/// The excluded standard commands of a table: the first `{n, uuid×n}` list of its record.
pub fn table_command_set(c: &[B]) -> Option<TableSet> {
    for x in c.iter().skip(2) {
        let Some(l) = x.list() else { continue };
        if l.len() < 2 || !digits(tok(l.first())) || num(l.first()) != Some((l.len() - 1) as f64) {
            continue;
        }
        if !l[1..].iter().all(|u| matches!(u, B::T(s) if is_uuid(s))) {
            continue;
        }
        let mut set = TableSet::default();
        let mut list_only = Vec::new();
        for u in &l[1..] {
            let u = js(u);
            if let Some(name) = table_command(&u) {
                set.names.push(name.into());
                if LIST_ONLY_IDS.contains(&u.as_str()) {
                    list_only.push(name.to_string());
                }
                if name == "Delete" {
                    set.delete_ids.push(u.clone());
                }
                if name == "OutputList" {
                    set.output_ids.push(u.clone());
                }
            } else if !TABLE_SILENT.contains(&u.as_str()) {
                return None;
            }
        }
        set.names.sort();
        let names = set.names.clone();
        set.list_only = Some(list_only.into_iter().filter(|n| names.iter().filter(|x| *x == n).count() == 1).collect());
        return Some(set);
    }
    None
}

fn list_kind_unknown(ctx: &Ctx, cc: &[B], name: &str) -> bool {
    if !(MAIN_TABLE_COMMANDS.contains(&name) || matches!(name, "SetDateInterval" | "Post" | "UndoPosting")) {
        return false;
    }
    match table_list_attr(ctx, cc.get(11)) {
        ListAttr::List(i) => {
            let a = &ctx.attrs[i];
            list_has_main_table(&list_props(&a.rec)) || a.manual
        }
        _ => false,
    }
}
fn is_composer_structure_table(path: &str, ty: Option<&str>) -> bool {
    if ty == Some("dcsset:SettingsComposer") {
        return crate::re!(r"^[^.]+\.Settings$").is_match(path);
    }
    ty.is_some_and(|t| t.starts_with("cfg:ReportObject.")) && path.ends_with(".SettingsComposer.Settings")
}
pub fn composer_structure_table(ctx: &Ctx, path: Option<&B>) -> bool {
    let id = js_opt(list(path).and_then(|p| list(p.get(1))).and_then(|l| l.first()));
    let types = ctx.attr(&id).and_then(|a| pattern_type_names(ctx, a.rec.get(5)));
    let ty = types.as_ref().filter(|t| t.len() == 1).and_then(|t| t[0].clone());
    is_composer_structure_table(&data_path(ctx, path).unwrap_or_default(), ty.as_deref())
}
fn single_type(ctx: &Ctx, id: &str) -> Option<String> {
    let t = pattern_type_names(ctx, ctx.attr(id)?.rec.get(5))?;
    if t.len() == 1 { t[0].clone() } else { None }
}

pub fn table_has_command(ctx: &Ctx, cc: &[B], name: &str) -> bool {
    if name == "Choose" {
        if is(cc.get(22), "1") {
            return true;
        }
        let p = data_path(ctx, cc.get(11)).unwrap_or_default();
        let parts: Vec<&str> = p.split('.').collect();
        return parts.len() >= 3 && tv("COMPOSER_AVAILABLE", parts[parts.len() - 2]) == Some(parts[parts.len() - 1]);
    }
    let la = table_list_attr(ctx, cc.get(11));
    let is_list = matches!(la, ListAttr::List(_));
    if is_list && is(cc.get(17), "0") && ROW_SET_COMMANDS.contains(&name) {
        return false;
    }
    if la == ListAttr::Null && DYNAMIC_LIST_COMMANDS.contains(&name) {
        return false;
    }
    let selects_all = name == "SelectAll" && is(cc.get(24), "0") && is(at_c(cc, &[11, 0]), "1");
    if la == ListAttr::Null && (selects_all || VIEW_COMMANDS.contains(&name) || VALUE_LIST_COMMANDS.contains(&name)) {
        let id = js_opt(at_c(cc, &[11, 1, 0]));
        if single_type(ctx, &id).as_deref() == Some("v8:ValueTable") {
            return false;
        }
    }
    true
}

/// The commands a table's command set writes (`c` as stored, `cc` upgraded).
#[allow(clippy::neg_cmp_op_on_partial_ord)] // JS semantics: a NaN must fail the comparison too
pub fn table_commands_shown(ctx: &Ctx, c: &[B], set: TableSet, cc: Option<&[B]>, of_form: bool) -> Vec<String> {
    // a table bound to no data has no commands of its own: the platform writes no command set (ST-35)
    if !of_form && list(cc.unwrap_or(c).get(11)).is_some_and(|d| !(num(d.first()).unwrap_or(f64::NAN) > 0.0)) {
        return Vec::new();
    }
    if ctx.opts.hooks.is_some() {
        return table_commands_shown_conf(ctx, c, set, cc, of_form);
    }
    let mut names = set.names;
    let mut list_only = set.list_only;
    let clear_marks = !ctx.opts.newer_file;
    if !clear_marks || (!ctx.opts.v85 && names.iter().any(|n| n == "DeselectAll")) {
        let v85 = ctx.opts.v85;
        names.retain(|n| (clear_marks || n != "ClearTableMarksAppearance") && (v85 || n != "DeselectAll"));
    }
    let src = cc.unwrap_or(c);
    let path = src.get(11);
    let own = table_list_attr(ctx, path);
    if !of_form && cc.is_some() && own == ListAttr::Null
        && names.iter().any(|n| COMPOSER_SELECTION_COMMANDS.contains(&n.as_str()) || VIEW_COMMANDS.contains(&n.as_str()) || n == "Expand")
    {
        let dp = data_path(ctx, path).unwrap_or_default();
        if let Some(m) = crate::re!(r"^(.*)\.(Order|Filter)$").captures(&dp) {
            let id = js_opt(list(path).and_then(|p| list(p.get(1))).and_then(|l| l.first()));
            let types = ctx.attr(&id).and_then(|a| pattern_type_names(ctx, a.rec.get(5)));
            if let Some(t) = types.filter(|t| t.len() == 1) {
                if is_composer_structure_table(&m[1], t[0].as_deref()) {
                    let order = &m[2] == "Order";
                    names.retain(|n| !COMPOSER_SELECTION_COMMANDS.contains(&n.as_str()) && if order { !VIEW_COMMANDS.contains(&n.as_str()) } else { n != "Expand" });
                }
            }
        }
    }
    if let Some(lo) = list_only.as_ref().filter(|l| !l.is_empty()) {
        if own == ListAttr::Null {
            names.retain(|n| !lo.contains(n));
        }
    }
    if own == ListAttr::Null {
        names.retain(|n| !DYNAMIC_LIST_COMMANDS.contains(&n.as_str()));
    }
    if !of_form && ctx.opts.v85 && matches!(own, ListAttr::List(_)) && !set.output_ids.is_empty() && !set.output_ids.iter().any(|u| u == "825c1c15-ef8f-47ab-b002-e6b84b3e5b10") {
        names.retain(|n| n != "OutputList");
    }
    if is(c.get(24), "0") {
        let keep = ctx.opts.v85 && !of_form && (matches!(own, ListAttr::List(_)) || (is(c.first(), "73") && own == ListAttr::Undef));
        names.retain(|n| !SELECTION_COMMANDS.contains(&n.as_str()) || (keep && (n == "SelectAll" || n == "DeselectAll")));
    }
    if let Some(cc) = cc {
        names.retain(|n| (!VIEW_COMMANDS.contains(&n.as_str()) && !VALUE_LIST_COMMANDS.contains(&n.as_str())) || table_has_command(ctx, cc, n));
        names.retain(|n| !list_kind_unknown(ctx, cc, n));
    }
    if let ListAttr::List(i) = own {
        if list_has_main_table(&list_props(&ctx.attrs[i].rec)) {
            names.retain(|n| !MAIN_TABLE_COMMANDS.contains(&n.as_str()));
        }
    }
    if is(c.get(71), "1") && is(c.get(73), "1") && !matches!(table_list_attr(ctx, src.get(11)), ListAttr::List(_)) {
        names.retain(|n| n != "SearchHistory");
    }
    list_only.take();
    names
}

pub fn field_command_set(c: &[B], tag: &str) -> Option<Vec<String>> {
    let tags = t("FIELD_COMMAND_SET_TAGS");
    if !tags.as_array().is_some_and(|a| a.iter().any(|x| x.as_str() == Some(tag))) {
        return None;
    }
    let is_list = |v: Option<&B>| list(v).is_some_and(|l| l.len() >= 2 && js_opt(l.first()) == (l.len() - 1).to_string() && is_uuid(&js(&l[1])));
    let l = if is_list(c.get(47)) {
        list(c.get(47))
    } else if tag == "SpreadSheetDocumentField" && is(c.first(), "37") && is_list(c.get(48)) {
        list(c.get(48))
    } else {
        None
    }?;
    Some(l[1..].iter().map(js).collect())
}

/// `{N, 409b9a53…}` a form command by id; `{0|item id, uuid}` a standard command.
#[allow(clippy::neg_cmp_op_on_partial_ord)] // JS semantics: a NaN must fail the comparison too
pub fn command_name(ctx: &mut Ctx, v: Option<&B>) -> Option<String> {
    let v = list(v)?;
    if v.len() == 1 && is(v.first(), "0") {
        return Some("0".into());
    }
    if v.len() != 2 {
        return None;
    }
    let (n, u) = (js(&v[0]), js(&v[1]));
    let raw = format!("{n}:{u}");
    if u == ADD_MULTIPLE_COMMAND && !ctx.opts.v85 {
        return Some(raw);
    }
    if u == COMMAND {
        return Some(match ctx.commands.get(&n) {
            Some(c) => format!("Form.Command.{c}"),
            None => raw,
        });
    }
    let in_context_menu = n != "0" && ctx.context_menus.contains(&n);
    let obj_name = if n != "0" && (in_context_menu || !ctx.item_tags.contains_key(&n)) { ctx.opts.ref_name(&u).unwrap_or_default() } else { String::new() };
    let obj_ref = obj_name.split('.').count() == 2 && object_command_kind(obj_name.split('.').next().unwrap()).is_some();
    if in_context_menu && !obj_ref {
        return Some(raw);
    }
    let tag = ctx.item_tags.get(&n).copied();
    let std = if obj_ref {
        None
    } else {
        tag.and_then(|t| field_command(t, &u))
            .or_else(|| named_command(&u))
            .or_else(|| extra_command(&u))
            .or_else(|| table_command(&u))
            .or_else(|| learned_command(&u))
    };
    if std.is_none() && ctx.opts.has_ref_names() {
        // a command of the configuration (or an unresolved reference, written as it is)
        let rn = ctx.opts.ref_name(&u);
        let parts = rn.as_deref().map_or(0, |r| r.split('.').count());
        let kind = rn.as_deref().map(|r| r.split('.').next().unwrap().to_string()).unwrap_or_default();
        if rn.is_some() && parts == 2 && !ctx.opts.has_std_commands(&u) {
            return Some(raw);
        }
        if let (Some(r), true, Some(oc)) = (&rn, n == "0" && parts == 2, open_command(&kind)) {
            return Some(format!("{r}.StandardCommand.{oc}"));
        }
        if let Some(r) = rn.as_ref().filter(|r| r.starts_with("InformationRegister.")) {
            if let Some(k) = n.parse::<usize>().ok().filter(|k| *k >= 3) {
                if let Some(d) = ctx.opts.master_dimension(&u, k - 3) {
                    return Some(format!("{r}.StandardCommand.OpenByValue.{d}"));
                }
            }
        }
        return Some(match rn {
            Some(r) if n == "0" => r,
            Some(r) => match object_command(&r, &n).filter(|_| object_gives_command(ctx, &u, &r, &n)) {
                Some(c) => c,
                None => raw,
            },
            None => raw,
        });
    }
    let Some(std) = std else {
        ctx.note(format!("стандартная команда {u}"));
        return Some(raw);
    };
    let conf = ctx.opts.hooks.is_some();
    if std == "Delete" && conf && ctx.opts.ext == Some(false) {
        let la = if n == "0" {
            ctx.attrs.iter().find(|a| is(a.rec.get(10), "1") && a.is_dynamic_list())
        } else if let ListAttr::List(i) = table_list_attr(ctx, ctx.item_data.get(&n)) {
            Some(&ctx.attrs[i])
        } else {
            None
        };
        let main = la.and_then(|a| list_main_name(ctx, a)).unwrap_or_default();
        let row_delete = if n == "0" { "1cc781aa-f32b-4dc7-996a-6c38c3deda5c" } else { "8d772f97-c0ef-47c0-9cb0-efea28c61341" };
        if u == row_delete && crate::re!(r"^(Catalog|Document)\.").is_match(&main) {
            return Some(raw);
        }
        if n != "0" && u == "ec576e13-1e76-4c33-98aa-a33204514227" && main.starts_with("InformationRegister.") {
            return Some(raw);
        }
    }
    if n == "0" && conf {
        if std == "CustomizeForm" && ctx.not_customizable {
            return Some(raw);
        }
        if std == "Reread" && ctx.opts.ext == Some(false) && ctx.main_attr.is_none() {
            return Some(raw);
        }
        let main_type = ctx.main_type.clone().unwrap_or_default();
        if std == "Generate" && ctx.opts.ext == Some(false)
            && (main_type.len() != 1 || !main_type[0].as_deref().is_some_and(|t| crate::re!(r"^cfg:ReportObject(?:\.|$)").is_match(t)))
        {
            return Some(raw);
        }
        if !list_form_command_available(ctx, std) {
            return Some(raw);
        }
        if u == "bdefa701-6685-453e-a02a-3683d0cc16d3" && main_type.first().and_then(|t| t.as_deref()) != Some("cfg:DynamicList") && ctx.opts.ext != Some(true) {
            return Some(raw);
        }
        if OBJECT_FORM_COMMANDS.contains(&std) && ctx.main_attr.is_none() {
            return Some(raw);
        }
        if list(ctx.form_excluded.as_ref()).is_some_and(|l| l.iter().skip(1).any(|x| js(x) == u)) {
            return Some(raw);
        }
        let only_table = named_command(&u).is_none() && extra_command(&u).is_none() && learned_command(&u).is_none() && table_command(&u).is_some();
        return Some(if only_table { "0".into() } else { format!("Form.StandardCommand.{std}") });
    }
    if n == "0" {
        if ctx.main_type.as_ref().is_some_and(|t| t.len() == 1 && t[0].is_none()) && (std == "Reread" || OBJECT_FORM_COMMANDS.contains(&std)) {
            return Some(raw);
        }
        if std == "CustomizeForm" && ctx.not_customizable {
            return Some(raw);
        }
        if OBJECT_FORM_COMMANDS.contains(&std) && ctx.main_attr.is_none() {
            return Some(raw);
        }
        let only_table = named_command(&u).is_none() && extra_command(&u).is_none() && learned_command(&u).is_none() && table_command(&u).is_some();
        return Some(if only_table { "0".into() } else { format!("Form.StandardCommand.{std}") });
    }
    let owner = ctx.items.get(&n).cloned();
    if owner.is_some() && std == "Ungroup" && u != COMPOSER_UNGROUP_COMMAND && composer_structure_table(ctx, ctx.item_data.get(&n)) {
        return Some(raw);
    }
    if ctx.field_excluded.get(&n).is_some_and(|e| e.contains(&u)) {
        return Some(raw);
    }
    let Some(owner) = owner else { return Some(raw) };
    if let Some(t) = tag {
        // a label field has no list output of its own (ST-35)
        if t != "Table" && !t.ends_with("Field") || t == "LabelField" && std == "OutputList" {
            return Some(raw);
        }
    }
    if ctx.tooltips.contains(&n) {
        return Some(raw);
    }
    if tag == Some("Table") && list(ctx.item_data.get(&n)).is_some_and(|d| !(num(d.first()).unwrap_or(f64::NAN) > 0.0)) {
        return Some(raw);
    }
    if ctx.opts.hooks.is_some() {
        if let Some(cells) = ctx.item_cells.get(&n) {
            if !table_has_command_conf(ctx, cells, std) {
                return Some(raw);
            }
            if ctx.opts.ext == Some(true) && VIEW_COMMANDS.contains(&std) {
                if let ListAttr::List(i) = table_list_attr(ctx, cells.get(11)) {
                    let a = &ctx.attrs[i];
                    if a.manual && a.fields.as_ref().is_some_and(|f| !f.map.iter().any(|(_, x)| x == "Родитель" || x == "Parent")) && !list_selects_parent(a) {
                        return Some(raw);
                    }
                }
            }
        }
        if let Some(ex) = ctx.excluded.get(&n) {
            // 8.5: a table that excludes its Delete names no other Delete either (demo 8.5.1: `5:ec576e13…`)
            let delete_excluded = ex.delete_ids.contains(&u) || ctx.opts.v85 && !ex.delete_ids.is_empty();
            if if std == "Delete" { delete_excluded } else { ex.names.iter().any(|x| x == std) } {
                return Some(raw);
            }
        }
        return Some(format!("Form.Item.{owner}.StandardCommand.{std}"));
    }
    if let Some(cells) = ctx.item_cells.get(&n) {
        if list_kind_unknown(ctx, cells, std) {
            return Some(raw);
        }
    }
    Some(format!("Form.Item.{owner}.StandardCommand.{std}"))
}

/// The source of the commands of a button group, a command bar or a popup.
pub fn command_source(ctx: &Ctx, rec: &[B]) -> Option<String> {
    let keep_raw = ctx.opts.ext == Some(false) || ctx.opts.v85;
    let sources = |u: &str| t("COMMAND_SOURCES").get(u).and_then(|v| v.as_str()).map(String::from);
    for i in 2..rec.len() {
        let e = &rec[i];
        let flagged = is(rec.get(i - 1), "1");
        if let (true, Some(l)) = (flagged, e.list()) {
            if (is(l.first(), "7") || is(l.first(), "8")) && l.len() > 4 {
                if let Some(p) = list(l.get(2)).filter(|p| p.len() == 2) {
                    let (k7, u7) = (js(&p[0]), js(&p[1]));
                    if u7 == ITEM {
                        return if k7 == "0" {
                            Some("Form".into())
                        } else if let Some(nm) = ctx.items.get(&k7) {
                            Some(format!("Item.{nm}"))
                        } else if keep_raw {
                            Some(format!("{k7}:{u7}"))
                        } else {
                            None
                        };
                    }
                    if let Some(s) = sources(&u7) {
                        return Some(s);
                    }
                }
            }
        }
        let Some(l) = e.list() else { continue };
        if !flagged || l.len() > 4 || !(is(l.first(), "1") || is(l.first(), "2")) {
            continue;
        }
        let mut pr = None;
        for x in &l[1..] {
            if let Some(p) = x.list().filter(|p| p.len() == 2) {
                let u = js(&p[1]);
                if u.len() == 36 && u.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
                    pr = Some(p);
                }
            }
        }
        let Some(pr) = pr else { continue };
        let (k, u) = (js(&pr[0]), js(&pr[1]));
        if u == ITEM {
            if k == "0" {
                return Some("Form".into());
            }
            let nm = ctx.items.get(&k);
            if nm.is_some() && !ctx.item_tags.contains_key(&k) && ctx.tooltips.contains(&k) {
                return Some(format!("{k}:{u}"));
            }
            return match nm {
                Some(nm) => Some(format!("Item.{nm}")),
                None if keep_raw => Some(format!("{k}:{u}")),
                None => None,
            };
        }
        return sources(&u);
    }
    None
}

#[allow(clippy::neg_cmp_op_on_partial_ord)] // JS semantics: a NaN must fail the comparison too
pub fn shortcut_text(ctx: &mut Ctx, cell: Option<&B>) -> Option<String> {
    let c = list(cell)?;
    let k = num(c.get(1)).unwrap_or(f64::NAN);
    if !(k > 0.0) {
        return None;
    }
    let k = k as i64;
    let m = num(c.get(2)).unwrap_or(0.0) as i64;
    let named = t("SHORTCUT_KEYS").as_object().and_then(|o| o.iter().find(|(_, v)| v.as_i64() == Some(k)).map(|(n, _)| n.clone()));
    let name = named.or_else(|| match k {
        48..=57 | 65..=90 => Some(((k as u8) as char).to_string()),
        96..=105 => Some(format!("Num {}", k - 96)),
        106..=111 if k != 108 => Some(format!("Num {}", &"*+ -./"[(k - 106) as usize..(k - 105) as usize])),
        112..=123 => Some(format!("F{}", k - 111)),
        _ => None,
    });
    let Some(name) = name else {
        ctx.note(format!("Shortcut: клавиша {k}"));
        return None;
    };
    Some(format!(
        "{}{}{}{name}",
        if m & 8 != 0 { "Ctrl+" } else { "" },
        if m & 16 != 0 { "Alt+" } else { "" },
        if m & 4 != 0 { "Shift+" } else { "" }
    ))
}

fn object_command_kind(kind: &str) -> Option<&'static [(&'static str, &'static str)]> {
    Some(match kind {
        "Catalog" => &[("1", "Create"), ("3", "CreateBasedOn"), ("4", "OpenByValue")],
        "ChartOfCharacteristicTypes" => &[("2", "Create")],
        "Document" => &[("1", "Create"), ("2", "CreateBasedOn")],
        "ExchangePlan" | "BusinessProcess" | "Task" => &[("2", "CreateBasedOn")],
        "InformationRegister" => &[("2", "OpenByRecorder")],
        "AccumulationRegister" | "AccountingRegister" | "CalculationRegister" => &[("1", "OpenByRecorder")],
        "CommonForm" => &[("100", "Open")],
        _ => return None,
    })
}
pub fn open_command(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "Catalog" | "Document" | "DocumentJournal" | "InformationRegister" | "AccumulationRegister" | "AccountingRegister" | "CalculationRegister" | "ChartOfAccounts"
        | "ChartOfCharacteristicTypes" | "ChartOfCalculationTypes" | "ExchangePlan" | "BusinessProcess" | "Task" => "OpenList",
        "DataProcessor" | "Report" => "Open",
        "FilterCriterion" => "OpenByValue",
        _ => return None,
    })
}
pub fn object_command(name: &str, n: &str) -> Option<String> {
    let k = object_command_kind(name.split('.').next()?)?;
    k.iter().find(|(c, _)| *c == n).map(|(_, c)| format!("{name}.StandardCommand.{c}"))
}
/// the object has the command: one to create on a basis needs a basis, a catalog's list by the value needs owners
pub fn object_gives_command(ctx: &Ctx, u: &str, rn: &str, n: &str) -> bool {
    let c = object_command(rn, n).unwrap_or_default();
    if c.ends_with(".CreateBasedOn") && ctx.opts.has_based_on(u) == Some(false) {
        return false;
    }
    if rn.starts_with("InformationRegister.") && c.ends_with(".OpenByRecorder") && ctx.opts.table_has_field(u, "Recorder") == Some(false) {
        return false;
    }
    if crate::re!(r"^Catalog\..*\.OpenByValue$").is_match(&c) {
        if let Some(ow) = ctx.opts.owners_of(u) {
            if ow.is_empty() {
                return false;
            }
        }
    }
    true
}

const VALUE_ROW_COMMANDS: &[&str] = &["Add", "EndEdit", "MoveDown", "MoveUp", "ShowRowRearrangement", "SortListAsc", "SortListDesc"];
const DYNAMIC_LIST_SETTINGS: &[&str] = &["DynamicListStandardSettings", "LoadDynamicListSettings", "SaveDynamicListSettings"];

fn list_main_name(ctx: &Ctx, a: &Attr) -> Option<String> {
    let p = list_props(&a.rec);
    if !list_has_main_table(&p) {
        return None;
    }
    let id = p.get("MainTable").and_then(|m| list(Some(m))).and_then(|m| m.get(2)).map(js).unwrap_or_default();
    Some(ctx.opts.ref_name(&id).unwrap_or_default())
}
fn list_main_id(a: &Attr) -> String {
    list_props(&a.rec).get("MainTable").and_then(|m| list(Some(m))).and_then(|m| m.get(2)).map(js).unwrap_or_default()
}
pub fn list_allows_create_folder(ctx: &Ctx, a: &Attr) -> bool {
    if !list_has_main_table(&list_props(&a.rec)) {
        return true;
    }
    let id = list_main_id(a);
    ctx.opts.ref_name(&id).is_none() || ctx.opts.table_has_field(&id, "IsFolder") != Some(false)
}
pub fn list_allows_date_interval(ctx: &Ctx, a: &Attr) -> bool {
    let p = list_props(&a.rec);
    if !list_has_main_table(&p) {
        return false;
    }
    let id = list_main_id(a);
    let name = ctx.opts.ref_name(&id).unwrap_or_default();
    let kind = name.split('.').next().unwrap_or("");
    if crate::re!(r"^(Catalog|ChartOf|ExchangePlan)").is_match(kind) {
        return false;
    }
    let cat = p.get("MainTableCategory").and_then(|x| at(x, &[1])).map(js).unwrap_or_default();
    if kind == "AccumulationRegister" && super::listset::virtual_table(kind, &cat) == Some("Balance") {
        return ctx.opts.compat > 0 && ctx.opts.compat <= 80310;
    }
    if kind != "InformationRegister" {
        return true;
    }
    ctx.opts.table_has_field(&id, "Period") != Some(false)
}
fn list_selects_parent(a: &Attr) -> bool {
    let p = list_props(&a.rec);
    let Some(q) = p.get("QueryText").and_then(|v| list(Some(v))).and_then(|l| str_of(l.get(1))) else { return false };
    let head = crate::re!(r"\s(?:ИЗ|FROM)\s").split(q).next().unwrap_or("");
    crate::re!(r"(?m)\.(?:Родитель|Parent)\s*(?:,|$)").is_match(head)
}
pub fn list_cannot_post(ctx: &Ctx, a: &Attr) -> bool {
    let Some(name) = list_main_name(ctx, a) else { return false };
    if name.split('.').next() == Some("DocumentJournal") {
        return ctx.opts.journal_cannot_post(&list_main_id(a));
    }
    name.split('.').next() == Some("Document") && ctx.opts.table_has_field(&list_main_id(a), "Posted") == Some(false)
}

/// tableHasCommand with the configuration's names.
fn table_has_command_conf(ctx: &Ctx, cc: &[B], name: &str) -> bool {
    let keep_disabled = ctx.opts.compat > 0 && ctx.opts.compat <= 80308;
    let cfg = ctx.opts.ext == Some(false);
    if name == "Choose" {
        if is(cc.get(22), "1") || keep_disabled {
            return true;
        }
        let p = data_path(ctx, cc.get(11)).unwrap_or_default();
        let parts: Vec<&str> = p.split('.').collect();
        return parts.len() >= 3 && tv("COMPOSER_AVAILABLE", parts[parts.len() - 2]) == Some(parts[parts.len() - 1]);
    }
    let la = table_list_attr(ctx, cc.get(11));
    let list_a = if let ListAttr::List(i) = la { Some(&ctx.attrs[i]) } else { None };
    let main = list_a.and_then(|a| list_main_name(ctx, a));
    let has_main = main.is_some();
    let main_s = main.clone().unwrap_or_default();
    if let Some(a) = list_a {
        if name == "SetDeletionMark" && crate::re!(r"^(?:InformationRegister|AccumulationRegister)\.").is_match(&main_s) {
            return false;
        }
        if cfg && !keep_disabled && has_main && (VIEW_COMMANDS.contains(&name) || name == "LevelDown" || name == "LevelUp") && main_s.starts_with("InformationRegister.") {
            return false;
        }
        if cfg && has_main && (VIEW_COMMANDS.contains(&name) || matches!(name, "LevelDown" | "LevelUp" | "MoveItem"))
            && crate::re!(r"^Catalog\.[^.]+$").is_match(&main_s) && ctx.opts.table_has_field(&list_main_id(a), "Parent") == Some(false)
        {
            return false;
        }
        if name == "CreateFolder" && !list_allows_create_folder(ctx, a) {
            return false;
        }
        // a virtual table of a register (`AccumulationRegister.X.Balance`) is read only and flat: the platform
        // keeps no such commands (ST-35: ibcmd 8.5.4 «Неверное имя команды элемента формы»)
        if matches!(name, "Copy" | "Create" | "Delete" | "HierarchicalList" | "LevelDown" | "LevelUp" | "List" | "Tree")
            && main_s.split('.').next().is_some_and(|k| {
                let cat = list_props(&a.rec).get("MainTableCategory").and_then(|m| list(Some(m))).and_then(|m| m.get(1)).map(js).unwrap_or_default();
                k.ends_with("Register") && super::listset::virtual_table(k, &cat).is_some()
            })
        {
            return false;
        }
    }
    // CheckAll/UncheckAll belong to a value list only (a value tree has none: ST-35)
    if VALUE_LIST_COMMANDS.contains(&name) && name != "Pickup" && la == ListAttr::Null && is(at_c(cc, &[11, 0]), "1") {
        let id = js_opt(at_c(cc, &[11, 1, 0]));
        if single_type(ctx, &id).is_some_and(|t| t != "v8:ValueListType") {
            return false;
        }
    }
    let mode82 = ctx.opts.compat > 0 && ctx.opts.compat < 80300;
    if cfg && la == ListAttr::Null && name == "SearchHistory" && is(at_c(cc, &[11, 0]), "1")
        && (mode82 || ctx.opts.v85 && is(cc.first(), "55") && is(cc.get(73), "1"))
    {
        let id = js_opt(at_c(cc, &[11, 1, 0]));
        if single_type(ctx, &id).as_deref() == Some("v8:ValueTable") {
            return false;
        }
    }
    if let Some(a) = list_a {
        if mode82 && DYNAMIC_LIST_SETTINGS.contains(&name) {
            return false;
        }
        if is(cc.get(17), "0") && !keep_disabled && ROW_SET_COMMANDS.contains(&name) {
            return false;
        }
        if !has_main && (MAIN_TABLE_COMMANDS.contains(&name) || VALUE_ROW_COMMANDS.contains(&name)) {
            return false;
        }
        if !keep_disabled && (name == "Post" || name == "UndoPosting") && list_cannot_post(ctx, a) {
            return false;
        }
        if ctx.opts.ext == Some(true) && name == "MoveItem" && a.manual && a.fields.is_some()
            && !a.fields.as_ref().is_some_and(|f| f.map.iter().any(|(_, n)| n == "Родитель" || n == "Parent"))
            && !list_selects_parent(a)
        {
            return false;
        }
        if (name == "Post" || name == "UndoPosting") && !crate::re!(r"^(?:Document|DocumentJournal)\.").is_match(&main_s) {
            return false;
        }
        if name == "SetDateInterval" && !list_allows_date_interval(ctx, a) {
            return false;
        }
    }
    if la == ListAttr::Null && DYNAMIC_LIST_COMMANDS.contains(&name) {
        return false;
    }
    let selects_all = name == "SelectAll" && is(cc.get(24), "0") && is(at_c(cc, &[11, 0]), "1");
    if la == ListAttr::Null && (selects_all || VIEW_COMMANDS.contains(&name) || VALUE_LIST_COMMANDS.contains(&name)) {
        let id = js_opt(at_c(cc, &[11, 1, 0]));
        if single_type(ctx, &id).as_deref() == Some("v8:ValueTable") {
            return false;
        }
    }
    if list_a.is_some() && name == "ClearTableMarksAppearance" {
        return ctx.opts.v85 && (ctx.opts.compat == 0 || ctx.opts.compat >= 80501);
    }
    true
}

/// tableCommandsShown with the configuration's names.
fn table_commands_shown_conf(ctx: &Ctx, c: &[B], set: TableSet, cc: Option<&[B]>, of_form: bool) -> Vec<String> {
    let mut names = set.names;
    let cfg = ctx.opts.ext == Some(false);
    let v85 = ctx.opts.v85;
    let clear_marks = !ctx.opts.newer_file && (!cfg || v85);
    if !clear_marks || (!v85 && names.iter().any(|n| n == "DeselectAll")) {
        names.retain(|n| (clear_marks || n != "ClearTableMarksAppearance") && (v85 || n != "DeselectAll"));
    }
    let src = cc.unwrap_or(c);
    let path = src.get(11);
    let own = table_list_attr(ctx, path);
    if !of_form && cc.is_some() && own == ListAttr::Null
        && names.iter().any(|n| COMPOSER_SELECTION_COMMANDS.contains(&n.as_str()) || VIEW_COMMANDS.contains(&n.as_str()) || n == "Expand")
    {
        let dp = data_path(ctx, path).unwrap_or_default();
        if let Some(m) = crate::re!(r"^(.*)\.(Order|Filter)$").captures(&dp) {
            let id = js_opt(list(path).and_then(|p| list(p.get(1))).and_then(|l| l.first()));
            let types = ctx.attr(&id).and_then(|a| pattern_type_names(ctx, a.rec.get(5)));
            if let Some(t) = types.filter(|t| t.len() == 1) {
                if is_composer_structure_table(&m[1], t[0].as_deref()) {
                    let order = &m[2] == "Order";
                    names.retain(|n| !COMPOSER_SELECTION_COMMANDS.contains(&n.as_str()) && if order { !VIEW_COMMANDS.contains(&n.as_str()) } else { n != "Expand" });
                }
            }
        }
    }
    if of_form && cfg && cc.is_some_and(|cc| is(cc.get(17), "0")) && ctx.opts.compat >= 80300 && ctx.opts.compat <= 80308 {
        names.retain(|n| !ROW_SET_COMMANDS.contains(&n.as_str()));
    }
    if let Some(lo) = set.list_only.as_ref().filter(|l| !l.is_empty()) {
        if own == ListAttr::Null {
            names.retain(|n| !lo.contains(n));
        }
    }
    if ctx.opts.external_object && own == ListAttr::Null {
        names.retain(|n| !DYNAMIC_LIST_COMMANDS.contains(&n.as_str()));
    }
    let cf83 = cfg && !v85;
    let own_a = if let ListAttr::List(i) = own { Some(&ctx.attrs[i]) } else { None };
    if !of_form && (v85 || cf83) && own_a.is_some() && !set.output_ids.is_empty() && !set.output_ids.iter().any(|u| u == "825c1c15-ef8f-47ab-b002-e6b84b3e5b10") {
        names.retain(|n| n != "OutputList");
    }
    if is(c.get(24), "0") {
        let keep = v85 && !of_form && (own_a.is_some() || (is(c.first(), "73") && own == ListAttr::Undef));
        names.retain(|n| !SELECTION_COMMANDS.contains(&n.as_str()) || (keep && (n == "SelectAll" || n == "DeselectAll")));
    }
    let legacy_cf85 = cfg && v85 && is(c.first(), "55");
    let main = own_a.and_then(|a| list_main_name(ctx, a)).unwrap_or_default();
    if !of_form && !set.delete_ids.is_empty() {
        let mode82 = ctx.opts.compat > 0 && ctx.opts.compat < 80300;
        let register_list = (cf83 || legacy_cf85) && main.starts_with("InformationRegister.");
        let value_rows85 = own == ListAttr::Null && cfg && v85 && is(list(path).and_then(|p| p.first()), "1") && {
            let id = js_opt(list(path).and_then(|p| list(p.get(1))).and_then(|l| l.first()));
            ctx.attr(&id).and_then(|a| pattern_type_names(ctx, a.rec.get(5))).is_some_and(|t| t.len() == 1 && t[0].as_deref().is_some_and(|x| x == "v8:ValueTable" || x == "v8:ValueTree"))
        };
        let expected = if register_list || (mode82 || cf83 || value_rows85) && own == ListAttr::Null {
            Some("8d772f97-c0ef-47c0-9cb0-efea28c61341")
        } else if (mode82 || cf83 || legacy_cf85) && crate::re!(r"^(Catalog|Document)\.").is_match(&main) {
            Some("ec576e13-1e76-4c33-98aa-a33204514227")
        } else {
            None
        };
        let no_main = own_a.is_some_and(|a| !list_has_main_table(&list_props(&a.rec)));
        if cf83 && no_main || expected.is_some_and(|e| !set.delete_ids.iter().any(|d| d == e)) {
            names.retain(|n| n != "Delete");
        }
    }
    if !of_form && (legacy_cf85 || cf83 && is(c.first(), "55")) && main.starts_with("InformationRegister.") {
        names.retain(|n| !VIEW_COMMANDS.contains(&n.as_str()) && !crate::re!(r"^(CreateFolder|LevelDown|LevelUp|MoveItem)$").is_match(n));
    }
    if let Some(cc) = cc {
        names.retain(|n| table_has_command_conf(ctx, cc, n));
    }
    if let Some(a) = own_a {
        if cfg {
            names.retain(|n| n != "Add");
        }
        let lp = list_props(&a.rec);
        let has_main = list_has_main_table(&lp);
        let ddr1 = lp.get("DynamicalDataSelection").and_then(|x| at(x, &[1])).map(js);
        if !of_form && !v85 && !has_main && ddr1.as_deref() == Some("1") {
            names.retain(|n| n != "SelectAll");
        }
        if !of_form && cfg && is(c.first(), "49") && a.manual && !has_main {
            names.retain(|n| n != "CopyToClipboard");
        }
        if !has_main {
            names.retain(|n| !MAIN_TABLE_COMMANDS.contains(&n.as_str()) || n == "Choose");
        }
    }
    if is(c.get(71), "1") && is(c.get(73), "1") && !matches!(table_list_attr(ctx, src.get(11)), ListAttr::List(_)) {
        names.retain(|n| n != "SearchHistory");
    }
    names
}

/// listFormCommandAvailable: a form over its main dynamic list has the commands its list has
fn list_form_command_available(ctx: &Ctx, name: &str) -> bool {
    let Some(mi) = ctx.main_attr else { return true };
    if ctx.main_type.as_ref().and_then(|t| t.first().cloned().flatten()).as_deref() != Some("cfg:DynamicList") {
        return true;
    }
    let a = &ctx.attrs[mi];
    if name == "SetDateInterval" {
        return list_allows_date_interval(ctx, a);
    }
    if ctx.opts.ext == Some(false) && name == "SelectAll" {
        return false;
    }
    if !MAIN_TABLE_COMMANDS.contains(&name) {
        return true;
    }
    if name == "Choose" {
        let tables: Vec<&Vec<B>> = ctx.item_cells.values().filter(|c| matches!(table_list_attr(ctx, c.get(11)), ListAttr::List(i) if i == mi)).collect();
        if !tables.is_empty() {
            return tables.iter().any(|c| table_has_command_conf(ctx, c, name));
        }
    }
    let p = list_props(&a.rec);
    if !list_has_main_table(&p) {
        return false;
    }
    if name == "CreateFolder" {
        return list_allows_create_folder(ctx, a);
    }
    let id = list_main_id(a);
    if !ctx.opts.ref_name(&id).is_some_and(|n| n.starts_with("Catalog.")) {
        return true;
    }
    if VIEW_COMMANDS.contains(&name) || matches!(name, "LevelDown" | "LevelUp" | "MoveItem") {
        return ctx.opts.table_has_field(&id, "Parent") != Some(false);
    }
    true
}
