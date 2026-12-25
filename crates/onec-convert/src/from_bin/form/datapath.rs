//! Data paths `{n, {attribute id}, {0, member uuid}, {-2}…}` → `Список.Колонка` (port of
//! v8-form-export.js dataPath, rawDataPath, composerStep, listTilde for an external file's form).
use super::core::*;
use super::ctx::*;
use crate::to_bin::brace::B;
use crate::to_bin::form::data::t;

/// A name from one of the export's tables: `tv("VALUE_LIST_COLUMNS", "0")`.
pub fn tv(table: &str, key: &str) -> Option<&'static str> {
    t(table).get(key)?.as_str()
}
pub fn tv2(table: &str, k1: &str, k2: &str) -> Option<&'static str> {
    t(table).get(k1)?.get(k2)?.as_str()
}
fn std_field_english(name: &str) -> bool {
    t("STD_FIELD_NAMES").as_object().is_some_and(|m| m.values().any(|v| v.as_str() == Some(name)))
}
fn standard_period_column(id: &str) -> Option<&'static str> {
    match id {
        "0" => Some("Variant"),
        "1" => Some("StartDate"),
        "2" => Some("EndDate"),
        _ => None,
    }
}
fn beginning_date_column(id: &str) -> Option<&'static str> {
    match id {
        "0" => Some("Variant"),
        "1" => Some("Date"),
        _ => None,
    }
}
const STANDARD_BEGINNING_DATE_TYPE: &str = "0387f3a2-7df5-4804-948b-4580a51e4a15";
const ADDED_COLUMN: &str = "5bdad865-f2c5-434b-8041-ba4aad3b6687";

fn neg_digits(s: &str) -> bool {
    s.strip_prefix('-').is_some_and(digits)
}
fn int_like(s: &str) -> bool {
    digits(s.strip_prefix('-').unwrap_or(s))
}

/// The key of a column the form adds: the path before it without the row indexes.
pub fn added_key(v: &[B], i: usize) -> String {
    added_key_of(&v[1..i.min(v.len())])
}

/// The steps of a settings composer below its root.
pub fn composer_step(parts: &[String], at: usize, id: &str) -> Option<String> {
    let depth = parts.len() as i64 - at as i64;
    let bare = |s: &str| -> String {
        let re = crate::re!(r"\[\d+\]$");
        re.replace(s, "").into_owned()
    };
    let p = |k: usize| parts.get(k).map(String::as_str).unwrap_or("");
    if depth == 0 {
        return tv("COMPOSER_SETS", id).map(String::from);
    }
    if bare(p(at)) == "UserSettings" {
        if depth == 1 {
            return tv("USER_SETTINGS_COLUMNS", id).or(tv("USER_SETTINGS_ROW_PARTS", id)).map(String::from);
        }
        if depth == 2 && tv("COMPOSER_AVAILABLE", p(at + 1)).is_some() {
            return if id == "0" {
                tv("COMPOSER_AVAILABLE", p(at + 1)).map(String::from)
            } else {
                tv2("COMPOSER_COLUMNS", p(at + 1), id).map(String::from)
            };
        }
        if depth == 3 && tv("COMPOSER_AVAILABLE", p(at + 1)) == Some(p(at + 2)) {
            return tv("COMPOSER_AVAILABLE_COLUMNS", id).map(String::from);
        }
        return None;
    }
    if p(at) != "Settings" && p(at) != "FixedSettings" {
        return None;
    }
    if depth == 1 {
        return tv("COMPOSER_FIELDS", id).map(String::from);
    }
    let part = bare(p(at + 1));
    if depth == 2 {
        return if id == "0" && tv("COMPOSER_AVAILABLE", &part).is_some() && p(at + 1) == part {
            tv("COMPOSER_AVAILABLE", &part).map(String::from)
        } else {
            tv2("COMPOSER_COLUMNS", &part, id).map(String::from)
        };
    }
    if depth == 3 {
        if tv("COMPOSER_AVAILABLE", &part) == Some(p(at + 2)) {
            return tv("COMPOSER_AVAILABLE_COLUMNS", id).map(String::from);
        }
        if part == "ConditionalAppearance" && p(at + 1) != part {
            return tv2("COMPOSER_ITEM_COLUMNS", p(at + 2), id).map(String::from);
        }
    }
    None
}

/// A field of a dynamic list is written with a tilde where the list cannot check it: without the
/// configuration (an external object) a list by a table, or a manual query whose data set lacks it.
pub fn list_tilde(ctx: &Ctx, owner: &Attr, field: &str) -> bool {
    if owner.fields.is_none() {
        return false;
    }
    let conf = ctx.opts.hooks.is_some();
    let ext = ctx.opts.ext;
    let lp = list_props(&owner.rec);
    let main_id = || lp.get("MainTable").and_then(|m| list(Some(m))).and_then(|m| m.get(2)).map(js).unwrap_or_default();
    let category = || lp.get("MainTableCategory").and_then(|m| list(Some(m))).and_then(|m| m.get(1)).map(js).unwrap_or_default();
    if conf && !owner.manual && owner.main_table && ext == Some(false) && ctx.opts.ref_name(&main_id()).is_none() {
        return true;
    }
    if ext == Some(false) && super::listproj::list_field_masked(ctx, owner, field) {
        return true;
    }
    if let Some(implicit) = super::listproj::list_implicit_catalog_field(ctx, owner, field) {
        return implicit.is_empty();
    }
    if owner.manual && conf && ext != Some(true) {
        return manual_config_tilde(ctx, owner, field, &lp);
    }
    if owner.manual && conf {
        return manual_extension_tilde(ctx, owner, field, &lp);
    }
    if owner.calculated.contains(field) {
        return false;
    }
    if owner.manual && !owner.avail_fields {
        if let Some(q) = &owner.query_text {
            let auto_fill_off = is(lp.get("AutoFillAvailableFields").and_then(|x| at(x, &[1])), "0");
            if auto_fill_off && !crate::re!(r"(?i)\{\s*(?:ВЫБРАТЬ|SELECT)\b").is_match(q) && !lp.contains_key("ServerState") {
                return true;
            }
        }
    }
    if conf && field == "DefaultPicture" && list_has_main_table(&lp)
        && crate::re!(r"^(?:Enum|FilterCriterion)\.").is_match(&ctx.opts.ref_name(&main_id()).unwrap_or_default()) {
            return true;
        }
    if owner.manual {
        return owner.avail.as_ref().is_some_and(|a| !a.contains(field));
    }
    if !conf {
        return true;
    }
    let std_ru = |f: &str| t("STD_FIELD_NAMES").get(f).and_then(|v| v.as_str()).map(String::from);
    let table_has = |t: &str, f: &str| ctx.opts.table_has_field(t, f).unwrap_or(false);
    if ext == Some(true) && owner.main_table && field != "DefaultPicture" && category() == "1" {
        let head = field.split('.').next().unwrap_or("");
        let m = main_id();
        if !field.contains('.') && ctx.opts.table_has_section(&m, head) {
            return false;
        }
        let has = table_has(&m, head) || std_ru(head).is_some_and(|s| table_has(&m, &s));
        return !has;
    }
    if owner.main_table && category() == "1" {
        let m = main_id();
        let mn = ctx.opts.ref_name(&m).unwrap_or_default();
        if ext != Some(true) && crate::re!(r"^Document\.[^.]+$").is_match(&mn) && (field == "PointInTime" || field == "Posted" && ctx.opts.compat > 0 && ctx.opts.compat <= 80308) {
            return false;
        }
        if std_field_english(field) && !table_has(&m, field) && !(field == "Ref" && mn.starts_with("FilterCriterion.")) {
            return true;
        }
        if let Some(s) = std_ru(field) {
            if !table_has(&m, &s) && !table_has(&m, field) {
                return true;
            }
        }
        if !field.contains('.') && field != "DefaultPicture" && std_ru(field).is_none() && !std_field_english(field)
            && crate::re!(r"^(?:Catalog|Document|DocumentJournal|ExchangePlan|InformationRegister|AccumulationRegister|BusinessProcess|Task|ChartOfCharacteristicTypes)\.").is_match(&mn)
            && !table_has(&m, field) && !ctx.opts.table_has_section(&m, field)
        {
            return true;
        }
    }
    false
}

/// listTilde of an extension's own list by a manual query.
/// A manual query of a configuration's list (listTilde with refName, ext false).
fn manual_config_tilde(ctx: &Ctx, owner: &Attr, field: &str, lp: &std::collections::HashMap<String, B>) -> bool {
    use super::query::{field_aliased_away, first_union_part, last_batch_query, main_table_select_all, query_fields};
    let std_ru = |f: &str| t("STD_FIELD_RUSSIAN_OF").get(f).and_then(|v| v.as_str()).map(String::from).or_else(|| {
        t("STD_FIELD_NAMES").as_object().and_then(|m| m.iter().find(|(_, v)| v.as_str() == Some(f)).map(|(k, _)| k.clone()))
    });
    let std_names = |f: &str| t("STD_FIELD_NAMES").get(f).and_then(|v| v.as_str()).map(String::from);
    let eng = std_field_english(field);
    let has_main = list_has_main_table(lp);
    let main_id = lp.get("MainTable").and_then(|m| list(Some(m))).and_then(|m| m.get(2)).map(js).unwrap_or_default();
    let main_name = if has_main { ctx.opts.ref_name(&main_id).unwrap_or_default() } else { String::new() };
    let prop1 = |k: &str| lp.get(k).and_then(|x| at(x, &[1])).map(js).unwrap_or_default();
    let qtext = lp.get("QueryText").and_then(|v| list(Some(v))).and_then(|l| str_of(l.get(1))).unwrap_or("").to_string();
    let compat = ctx.opts.compat;
    let table_has = |tb: &str, f: &str| ctx.opts.table_has_field(tb, f).unwrap_or(false);
    let list_table_has = |tb: &str, f: &str| table_has(tb, f) || std_names(f).is_some_and(|s| table_has(tb, &s));
    let member_kind = |f: &str| ctx.opts.member_kind(&main_id, f).unwrap_or_default();
    let avail_has = |f: &str| owner.avail.as_ref().is_some_and(|a| a.contains(f));
    let fields_have = |name: &str| owner.fields.as_ref().is_some_and(|f| f.map.iter().any(|(_, n)| n == name));
    let second_is = |name: &str, second: &str| owner.fields.as_ref().is_some_and(|f| f.map.iter().any(|(id, n)| n == name && f.second.get(id).map(String::as_str) == Some(second)));
    let no_dot = !field.contains('.');
    let star = |q: &str| crate::re!(r"\.\s*\*").is_match(q);
    let projection = || first_union_part(&last_batch_query(&qtext));

    if owner.calculated.contains(field) {
        return false;
    }
    // a query that only fills temporary tables (`… ПОМЕСТИТЬ X` and no final ВЫБРАТЬ) gives the list none of the main table's standard fields (ST-35)
    if !owner.avail_fields && eng && !qtext.is_empty() && crate::re!(r"(?i)(?:^|\s)(?:ПОМЕСТИТЬ|INTO)\s").is_match(&projection()) {
        return true;
    }
    if !owner.avail_fields {
        if let Some(q) = &owner.query_text {
            if prop1("AutoFillAvailableFields") == "0" && !crate::re!(r"(?i)\{\s*(?:ВЫБРАТЬ|SELECT)\b").is_match(q) && !lp.contains_key("ServerState") {
                return true;
            }
        }
    }
    if field == "DefaultPicture" && !owner.main_table && compat > 0 && compat <= 80308 {
        return false;
    }
    if field == "DefaultPicture" {
        if has_main && crate::re!(r"^(?:Enum|FilterCriterion)\.").is_match(&main_name) {
            return true;
        }
        return !has_main;
    }
    if owner.broken_query {
        return true;
    }
    // an unaliased resource of a balance table supplies its saved English suffix
    if field.ends_with("Balance") && !avail_has(field) {
        let localized = format!("{}Остаток", &field[..field.len() - "Balance".len()]);
        if avail_has(&localized) {
            if let Some(select) = super::listproj::list_select(&qtext) {
                let mut virt = std::collections::HashSet::new();
                for (src, alias) in select.sources() {
                    let parts: Vec<&str> = src.table_name().map(|n| n.split('.').collect()).unwrap_or_default();
                    if parts.len() == 3 && super::query::kind_by_name(parts[0]) == Some("AccumulationRegister") && crate::re!(r"(?i)^(balance|остатки)$").is_match(parts[2]) {
                        virt.insert(alias.map(|a| a.to_lowercase()));
                    }
                }
                if select.fields.iter().any(|f| matches!(&f.expr, super::sdbl::Expr::Compound(p) if p.len() == 2 && p[1] == localized && f.alias.is_none() && virt.contains(&Some(p[0].to_lowercase())))) {
                    return false;
                }
            }
        }
    }
    if !owner.avail_fields && eng && owner.avail.as_ref().is_some_and(|a| a.contains(field)) {
        return false;
    }
    // a manual query: a standard field under its English name is read from the main table
    if !owner.avail_fields && eng && has_main {
        let std_kinds = crate::re!(r"^(?:Catalog|Document|DocumentJournal|ChartOfCharacteristicTypes|ChartOfAccounts|ChartOfCalculationTypes|ExchangePlan|BusinessProcess|Task|InformationRegister|AccumulationRegister|AccountingRegister|CalculationRegister|Enum)\.");
        if std_kinds.is_match(&main_name) && !table_has(&main_id, field) {
            if field == "LineNumber" && prop1("DynamicalDataSelection") == "0" && second_is(field, "НомерСтроки") {
                // a joined tabular section's line number: not resolved here
            } else if !(field == "Description" && main_name.starts_with("InformationRegister.") && prop1("DynamicalDataSelection") == "1"
                && avail_has("Наименование") && !fields_have("Наименование") && second_is(field, "Наименование"))
            {
                return true;
            }
        }
        if field == "PredefinedDataName" && prop1("DynamicalDataSelection") == "0" && main_name.starts_with("Catalog.") && !qtext.is_empty() {
            let pr = projection();
            let pf = query_fields(&pr);
            if !star(&pr) && !pf.contains(field) && !std_ru(field).is_some_and(|r| pf.contains(&r)) {
                return true;
            }
        }
        // a journal's Posted that the query does not select (ST-34: `ДокументыЕГАИС.Ссылка, …` without Проведен)
        if field == "Posted" && main_name.starts_with("DocumentJournal.") && !qtext.is_empty() {
            let pr = projection();
            let pf = query_fields(&pr);
            if !star(&pr) && !pf.contains(field) && !std_ru(field).is_some_and(|r| pf.contains(&r)) {
                return true;
            }
        }
        if field == "Recorder" && (main_name.starts_with("AccumulationRegister.") || main_name.starts_with("InformationRegister.")) && !qtext.is_empty() {
            let pr = projection();
            if crate::re!(r"(?i)\.(?:Регистратор|Recorder)\s+(?:КАК|AS)\s+").is_match(&pr) {
                let names: Vec<String> = match &owner.avail {
                    Some(a) => a.iter().cloned().collect(),
                    None => query_fields(&pr).into_iter().collect(),
                };
                if !names.iter().any(|n| n.eq_ignore_ascii_case("Recorder")) {
                    return true;
                }
            }
        }
    }
    // a manual query that selects a field under another name
    if !owner.avail_fields && !eng && no_dot && !qtext.is_empty() && field_aliased_away(&qtext, field) {
        return true;
    }
    if owner.main_table && owner.avail_fields && field == "Ссылка" {
        let pr = projection();
        if !star(&pr) && field_aliased_away(&pr, field) {
            return true;
        }
    }
    if !owner.avail_fields && eng {
        if let Some(ru) = std_ru(field) {
            if fields_have(&ru) {
                return !(field == "Description" && !owner.main_table && avail_has(&ru) && compat > 0 && compat <= 80308);
            }
        }
    }
    if !owner.avail_fields && eng && !has_main
        && !qtext.is_empty() {
            let ru = std_ru(field).unwrap_or_default();
            let re = super::super::dyn_re(&format!(r"(?i)(?:НЕОПРЕДЕЛЕНО|UNDEFINED)\s+(?:КАК|AS)\s+{}(?:$|[^А-Яа-яЁё_0-9A-Za-z])", regex::escape(&ru)));
            if re.is_ok_and(|r| r.is_match(&projection())) {
                return true;
            }
            return !query_fields(&qtext).contains(&ru);
        }
    if !owner.avail_fields && field == "Code" && !qtext.is_empty() && has_main && crate::re!(r"^(?:Catalog|Document)\.").is_match(&main_name) {
        let sel = query_fields(&qtext);
        if sel.contains("Ссылка") && !std_ru(field).is_some_and(|r| sel.contains(&r)) && !sel.contains(field) && !star(&qtext) {
            return true;
        }
    }
    if owner.main_table && owner.query_text.is_some() && no_dot && prop1("MainTableCategory") == "1" && main_name.starts_with("AccumulationRegister.")
        && crate::re!(r"^(?:Dimension|Resource)$").is_match(&member_kind(field))
    {
        let pr = projection();
        let cases: std::collections::HashSet<String> = query_fields(&pr).into_iter().map(|f| f.to_lowercase()).collect();
        if !cases.contains(&field.to_lowercase()) && main_table_select_all(&pr, &main_name) == Some(false) {
            return true;
        }
    }
    if !owner.avail_fields && !avail_has(field) && no_dot && !qtext.is_empty() && has_main && prop1("MainTableCategory") == "1" && prop1("AutoFillAvailableFields") != "0" {
        let mq = projection();
        let member = member_kind(field);
        if field == "Posted" && crate::re!(r"^Document\.[^.]+$").is_match(&main_name)
            && (field_aliased_away(&mq, field) || std_ru(field).is_some_and(|r| field_aliased_away(&mq, &r)))
        {
            return true;
        }
        if crate::re!(r"^(?:Catalog|Document|InformationRegister)\.[^.]+$").is_match(&main_name)
            && (member == "Attribute" || member == "Resource" && main_name.starts_with("InformationRegister."))
            && main_table_select_all(&mq, &main_name) == Some(false)
            // 8.5 reads the field the query names even when the saved list of available fields lacks it
            && !(ctx.opts.v85 && query_fields(&mq).contains(field))
        {
            return true;
        }
    }
    if !owner.avail_fields && eng {
        return false;
    }
    // a virtual table of a register gives the query only what it selects
    if no_dot && has_main && prop1("MainTableCategory") != "1" && !member_kind(field).is_empty() && !query_fields(&qtext).contains(field) {
        return true;
    }
    if !owner.avail_fields && has_main && !crate::re!(r"^(?:Catalog|Document)\.").is_match(&main_name) && table_has(&main_id, field.split('.').next().unwrap_or("")) {
        // a manual query that neither selects the field nor all of the main table: the list has no such field
        // (`Таблица.Документ` only in ГДЕ) — the platform writes it with «~» (ST-34)
        let pr = projection();
        let head = field.split('.').next().unwrap_or("");
        // (a member under its own, Russian name; an English one is a standard field the query reads by another name)
        let unselected = owner.manual && !qtext.is_empty() && !crate::re!(r"^[A-Za-z]").is_match(head) && !star(&pr) && main_table_select_all(&pr, &main_name) == Some(false)
            && !query_fields(&pr).iter().any(|f| f.eq_ignore_ascii_case(head));
        if !unselected {
            return false;
        }
    }
    if owner.avail_fields && avail_has(field) {
        let sel = query_fields(&qtext);
        if has_main && !sel.contains(field) && !list_table_has(&main_id, field) {
            return true;
        }
        if has_main && !sel.contains(field) && sel.contains("Ссылка") && no_dot && !crate::re!(r"^[A-Za-z]+$").is_match(field)
            && crate::re!(r"^(?:Catalog|Document)\.").is_match(&main_name)
        {
            let sf = std_names(field).unwrap_or_default();
            let date_header = sf == "Date" && !field_aliased_away(&qtext, field);
            let header = sf == "DeletionMark" || main_name.starts_with("Catalog.") && sf == "IsFolder"
                || main_name.starts_with("Document.") && (date_header || sf == "Posted");
            if !header {
                return true;
            }
        }
        if has_main && !sel.contains(field) && no_dot && main_name.starts_with("InformationRegister.")
            && crate::re!(r"^(?:Attribute|Resource)$").is_match(&member_kind(field)) && !star(&qtext)
        {
            return true;
        }
        if !has_main && !sel.contains(field) && no_dot && !eng {
            return true;
        }
    }
    if owner.avail_fields && !avail_has(field) {
        let sel = query_fields(&qtext);
        if sel.contains(field) {
            return false;
        }
        if prop1("MainTableCategory") == "1" && no_dot && prop1("AutoFillAvailableFields") != "0" {
            let pr = projection();
            if table_has(&main_id, field) && main_table_select_all(&pr, &main_name) == Some(true) {
                return false;
            }
            if field == "Posted" && crate::re!(r"^Document\.[^.]+$").is_match(&main_name) && table_has(&main_id, field)
                && !field_aliased_away(&pr, field) && !std_ru(field).is_some_and(|r| field_aliased_away(&pr, &r))
            {
                return false;
            }
            if main_name.starts_with("InformationRegister.") && member_kind(field) == "Dimension" {
                return false;
            }
        }
        if field == "IsFolder" && sel.contains("Ссылка") && !sel.contains("ЭтоГруппа") && has_main && main_name.starts_with("Catalog.") && table_has(&main_id, field) {
            return false;
        }
    }
    let head0 = field.split('.').next().unwrap_or("");
    if !owner.avail_fields && owner.avail.is_some() && !avail_has(field) && has_main {
        let st = projection();
        let selects = if main_name.is_empty() { None } else { main_table_select_all(&st, &main_name) };
        if selects.unwrap_or_else(|| star(&st)) && list_table_has(&main_id, head0) {
            return false;
        }
    }
    if let Some(side) = crate::re!(r"^(.+?)(Dr|Cr)(\d*)$").captures(if no_dot { field } else { "" }) {
        let base = match &side[1] {
            "ExtDimension" => "Субконто",
            "ExtDimensionType" => "ВидСубконто",
            "Account" => "Счет",
            b => b,
        };
        let side_ru = format!("{base}{}{}", if &side[2] == "Dr" { "Дт" } else { "Кт" }, &side[3]);
        if !owner.avail_fields && avail_has(&side_ru) && main_name.starts_with("AccountingRegister.") {
            return false;
        }
    }
    let Some(avail) = owner.avail.as_ref() else { return false };
    !avail.contains(field) && !(field.contains('.') && (avail.contains(head0) || std_ru(head0).is_some_and(|r| avail.contains(&r))))
}

fn manual_extension_tilde(ctx: &Ctx, owner: &Attr, field: &str, lp: &std::collections::HashMap<String, B>) -> bool {
    use super::query::field_aliased_away;
    let std_ru = |f: &str| t("STD_FIELD_RUSSIAN_OF").get(f).and_then(|v| v.as_str()).map(String::from).or_else(|| {
        t("STD_FIELD_NAMES").as_object().and_then(|m| m.iter().find(|(_, v)| v.as_str() == Some(f)).map(|(k, _)| k.clone()))
    });
    let main_id = || lp.get("MainTable").and_then(|m| list(Some(m))).and_then(|m| m.get(2)).map(js).unwrap_or_default();
    if owner.calculated.contains(field) {
        return false;
    }
    if !owner.avail_fields {
        if let Some(q) = &owner.query_text {
            let auto_fill_off = is(lp.get("AutoFillAvailableFields").and_then(|x| at(x, &[1])), "0");
            if auto_fill_off && !crate::re!(r"(?i)\{\s*(?:ВЫБРАТЬ|SELECT)\b").is_match(q) && !lp.contains_key("ServerState") {
                return true;
            }
        }
    }
    if field == "DefaultPicture" {
        if list_has_main_table(lp) && crate::re!(r"^(?:Enum|FilterCriterion)\.").is_match(&ctx.opts.ref_name(&main_id()).unwrap_or_default()) {
            return true;
        }
        let legacy_picture = ctx.opts.compat > 0 && ctx.opts.compat <= 80318 && !owner.main_table;
        return !list_has_main_table(lp) && !legacy_picture;
    }
    if owner.broken_query {
        return true;
    }
    if !owner.main_table && std_field_english(field) {
        if let (Some(ru), Some(f)) = (std_ru(field), owner.fields.as_ref()) {
            if f.map.iter().any(|(_, n)| *n == ru) {
                return true;
            }
        }
    }
    if !owner.avail_fields && !std_field_english(field) && !field.contains('.') {
        let q = lp.get("QueryText").and_then(|v| list(Some(v))).and_then(|l| str_of(l.get(1))).unwrap_or("");
        if !q.is_empty() && field_aliased_away(q, field) {
            return true;
        }
    }
    if !owner.avail_fields && std_field_english(field) {
        return false;
    }
    let head0 = field.split('.').next().unwrap_or("");
    if let Some(side) = crate::re!(r"^(.+?)(Dr|Cr)(\d*)$").captures(if field.contains('.') { "" } else { field }) {
        let base = match &side[1] {
            "ExtDimension" => "Субконто",
            "ExtDimensionType" => "ВидСубконто",
            "Account" => "Счет",
            b => b,
        };
        let side_ru = format!("{base}{}{}", if &side[2] == "Dr" { "Дт" } else { "Кт" }, &side[3]);
        if !owner.avail_fields && owner.avail.as_ref().is_some_and(|a| a.contains(&side_ru)) && list_has_main_table(lp)
            && ctx.opts.ref_name(&main_id()).is_some_and(|n| n.starts_with("AccountingRegister."))
        {
            return false;
        }
    }
    let Some(avail) = owner.avail.as_ref() else { return false };
    !avail.contains(field) && !(field.contains('.') && (avail.contains(head0) || std_ru(head0).is_some_and(|r| avail.contains(&r))))
}

pub fn foreign_member(ctx: &Ctx, owner: Option<&Attr>, id: &str) -> bool {
    let Some(pv) = owner.and_then(|o| o.rec.get(5)) else { return false };
    let Some(p) = list(Some(pv)) else { return false };
    if str_of(p.first()) == Some("Pattern")
        && p.len() > 1
        && p[1..].iter().all(|t| matches!(t.list().and_then(|l| str_of(l.first())), Some("B" | "D" | "N" | "S")))
    {
        return true;
    }
    if ctx.opts.hooks.is_none() {
        return false;
    }
    let mut ids = Vec::new();
    super::core::uuids(pv, &mut ids);
    if ids.len() != 1 {
        return false;
    }
    let tn = ctx.opts.type_name(&ids[0]).unwrap_or_default();
    let rn = ctx.opts.ref_name(id).unwrap_or_default();
    let (Some(t), Some(m)) = (
        crate::re!(r"^cfg:(\w+?)(?:Ref|Object)\.([^.]+)$").captures(&tn),
        crate::re!(r"^(\w+)\.([^.]+)\.(?:Attribute|TabularSection)\.[^.]+$").captures(&rn),
    ) else {
        return false;
    };
    let kinds = crate::re!(r"^(Catalog|Document|DataProcessor|ChartOfCharacteristicTypes|ChartOfAccounts|ChartOfCalculationTypes|ExchangePlan|BusinessProcess|Task)$");
    if !kinds.is_match(&t[1]) || !kinds.is_match(&m[1]) {
        return false;
    }
    t[1] != m[1] || t[2] != m[2]
}

/// DataPath cells → the path the export writes; None when it cannot name it.
#[allow(clippy::neg_cmp_op_on_partial_ord)] // JS semantics: a NaN must fail the comparison too
pub fn data_path(ctx: &Ctx, v: Option<&B>) -> Option<String> {
    let v = list(v)?;
    let v1 = list(v.get(1))?;
    let n = num(v.first()).unwrap_or(f64::NAN);
    // the current row of a table: {n, {item id, form item source}, {column}…}
    if v1.len() == 2 && is(v1.get(1), ITEM) && n > 1.0 {
        let item = js(&v1[0]);
        let tn = ctx.items.get(&item)?;
        let td = list(ctx.item_data.get(&item))?;
        let td0 = num(td.first()).unwrap_or(f64::NAN);
        if !(td0 > 0.0) || td == v {
            return None;
        }
        let base = data_path(ctx, Some(&B::L(td.clone())))?;
        let (td0, n) = (td0 as usize, n as usize);
        let mut cells = vec![B::T(((td0 + n) as i64 - 1).to_string())];
        cells.extend(td[1..(td0 + 1).min(td.len())].iter().cloned());
        cells.extend(v[2..(n + 1).min(v.len())].iter().cloned());
        let full = data_path(ctx, Some(&B::L(cells)))?;
        let b = base.strip_prefix('~').unwrap_or(&base).to_string();
        let tilde = full.starts_with('~');
        let halves: Vec<&str> = if tilde { full[1..].split('~').collect() } else { vec![full.as_str()] };
        let pre = format!("{b}.");
        if !halves.iter().all(|h| h.starts_with(&pre)) {
            return None;
        }
        return Some(
            halves
                .iter()
                .map(|h| format!("{}Items.{tn}.CurrentData.{}", if tilde { "~" } else { "" }, &h[pre.len()..]))
                .collect(),
        );
    }
    if n.is_nan() {
        return None;
    }
    let n = n.max(0.0) as usize;
    let mut parts: Vec<String> = Vec::new();
    let mut owner: Option<&Attr> = None;
    let (mut second, mut second_at) = (String::new(), -1i64);
    let mut composer_at: i64 = -1;
    for i in 1..=n {
        let p = list(v.get(i))?;
        if p.len() == 1 {
            let id = js(&p[0]);
            let Some(o) = owner else {
                let o = ctx.attr(&id)?;
                owner = Some(o);
                parts.push(o.name.clone());
                continue;
            };
            if let Some(n) = o.added_names.get(&format!("{}/{id}", added_key(v, i))) {
                parts.push(n.clone());
                continue;
            }
            if composer_at > 0 {
                if let Some(c) = composer_step(&parts, composer_at as usize, &id) {
                    parts.push(c);
                    continue;
                }
            }
            let prev = list(v.get(i - 1));
            if i == 3 && tv("VALUE_LIST_COLUMNS", &id).is_some() {
                if let Some(prev0) = prev.filter(|p| p.len() == 1).map(|p| js(&p[0])) {
                    if o.columns.contains_key(&prev0) {
                        let column = o.cols.iter().find(|c| js_opt(c.list().and_then(|l| l.get(1))) == prev0);
                        let types = column.and_then(|c| pattern_type_names(ctx, c.list().and_then(|l| l.get(5))));
                        if types.is_some_and(|t| t.len() == 1 && t[0].as_deref() == Some("v8:ValueListType")) {
                            parts.push(tv("VALUE_LIST_COLUMNS", &id).unwrap().into());
                            continue;
                        }
                    }
                }
            }
            if let Some(c) = o.columns.get(&id) {
                parts.push(c.clone());
                continue;
            }
            // a column of an object's value list attribute: {0, member uuid}, {1} → Объект.Список.Presentation
            if let (Some(c), Some(pm)) = (tv("VALUE_LIST_COLUMNS", &id), prev.filter(|p| p.len() == 2 && is(p.first(), "0"))) {
                if ctx.opts.metadata_member_type(&js(&pm[1])).as_deref() == Some("v8:ValueListType") {
                    parts.push(c.into());
                    continue;
                }
            }
            if o.is_settings_composer() {
                if let Some(c) = composer_step(&parts, 1, &id) {
                    parts.push(c);
                    continue;
                }
            }
            if let (Some(c), true) = (tv("VALUE_LIST_COLUMNS", &id), o.is_value_list()) {
                parts.push(c.into());
                continue;
            }
            if i == 2 {
                if let Some(c) = beginning_date_column(&id) {
                    if list(o.rec.get(5)).is_some_and(|p| p.iter().any(|x| is(x.list().and_then(|l| l.get(1)), STANDARD_BEGINNING_DATE_TYPE))) {
                        parts.push(c.into());
                        continue;
                    }
                }
                if let (Some(c), true) = (standard_period_column(&id), o.is_standard_period()) {
                    parts.push(c.into());
                    continue;
                }
            }
            if let Some(c) = tv("VALUE_LIST_COLUMNS", &id) {
                if i > 2 && prev.is_some() && o.added_value_lists.contains(&format!("{}/{}", added_key(v, i - 1), js_opt(prev.and_then(|p| p.first())))) {
                    parts.push(c.into());
                    continue;
                }
            }
            if let (Some(c), true) = (tv("GANTT_COLUMNS", &id), parts.len() == 1 && o.is_gantt_chart()) {
                parts.push(c.into());
                continue;
            }
            if id == "100000000" {
                parts.push("RowsCount".into());
                continue;
            }
            if neg_digits(&id) && ctx.opts.has_ref_names() {
                let uuids = |b: &B| -> Vec<String> {
                    crate::re!(r"[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}").find_iter(&ser(b)).map(|m| m.as_str().to_string()).collect()
                };
                if i > 2 {
                    if let Some(pv) = list(v.get(i - 1)) {
                        let mut ref_col: Option<B> = None;
                        if pv.len() == 1 {
                            ref_col = o.cols.iter().find(|x| list(Some(x)).is_some_and(|x| js_opt(x.get(1)) == js(&pv[0]))).cloned();
                        }
                        if is(pv.get(1), "5bdad865-f2c5-434b-8041-ba4aad3b6687") {
                            if let Some(r) = o.added_records.get(&format!("{}/{}", added_key(v, i - 1), js(&pv[0]))) {
                                ref_col = Some(r.clone());
                            }
                        }
                        let ids = ref_col.as_ref().and_then(|c| list(Some(c))).and_then(|c| c.get(5)).map(uuids).unwrap_or_default();
                        match ctx.opts.member_of_types(&ids, &id) {
                            Some(Err(())) => return None,
                            Some(Ok(m)) => {
                                parts.push(m);
                                continue;
                            }
                            None => {}
                        }
                    }
                }
                if i == 2 || parts[1..].iter().all(|p| p == "Ref") {
                    if let Some(t) = o.rec.get(5).filter(|t| t.list().is_some()) {
                        match ctx.opts.member_of_types(&uuids(t), &id) {
                            Some(Err(())) => return None,
                            Some(Ok(m)) => {
                                parts.push(m);
                                continue;
                            }
                            None => {}
                        }
                    }
                }
            }
            let is_list = o.fields.is_some() || o.is_dynamic_list();
            if i == 2 && is_list {
                if let Some(m) = tv("DYNAMIC_LIST_MEMBERS", &id) {
                    parts.push(m.into());
                    if id == "-6" {
                        composer_at = parts.len() as i64;
                    }
                    continue;
                }
            }
            let v2_single = list(v.get(2)).filter(|l| l.len() == 1);
            let row_step = i == 4 && is(list(v.get(3)).and_then(|l| l.get(1)), COLLECTION_ROW_SOURCE);
            if (i == 3 || row_step) && is_list {
                if let Some(c) = v2_single
                    .and_then(|l| tv("DYNAMIC_LIST_MEMBERS", &js(&l[0])))
                    .and_then(|m| tv2("COMPOSER_COLUMNS", m, &id))
                {
                    parts.push(c.into());
                    continue;
                }
            }
            let standard_member = neg_digits(&id);
            if standard_member && i == 2 && ctx.opts.external_object {
                let types = pattern_type_names(ctx, o.rec.get(5));
                if types.is_some_and(|t| t.len() == 1 && t[0].is_none()) {
                    return None;
                }
            }
            if standard_member {
                if let Some(mut sm) = ctx.opts.member_at(p, v.get(i - 1)) {
                    // a dynamic list over a register without a recorder: its -3 is the list's own grouping
                    if sm == "Recorder" && i == 2 && o.fields.is_some() {
                        let gp = list_props(&o.rec);
                        if list_has_main_table(&gp) {
                            let t = gp.get("MainTable").and_then(|m| m.list()).and_then(|m| m.get(2)).map(js).unwrap_or_default();
                            if ctx.opts.table_has_field(&t, "Recorder") == Some(false) {
                                sm = "Group".into();
                            }
                        }
                    }
                    parts.push(sm);
                    continue;
                }
            }
            if id == "-8" {
                parts.push("RegisterRecords".into());
                continue;
            }
            if let Some(fields) = &o.fields {
                if let Some(stored) = fields.get(&id) {
                    let mut field_name = stored.to_string();
                    let mut field_tilde = list_tilde(ctx, o, &field_name);
                    let secondary = fields.second.get(&id);
                    let projected = if i == 2 { super::listproj::projected_list_field_case(ctx, o, &field_name, secondary.map(String::as_str)) } else { None };
                    let renamed = if i == 2 && projected.is_none() { super::listproj::renamed_standard_list_field(ctx, o, &field_name) } else { None };
                    if let Some(pc) = projected {
                        field_name = pc;
                        field_tilde = false;
                    } else if let Some(rn) = renamed {
                        let avail_second = secondary.is_some_and(|s| o.avail.as_ref().is_some_and(|a| a.contains(s)));
                        if rn == "alias" && avail_second {
                            field_name = secondary.unwrap().clone();
                            field_tilde = false;
                        } else {
                            field_tilde = true;
                        }
                    }
                    let reference = super::listproj::projected_list_reference_path(ctx, o, &field_name);
                    if reference == Some(Err(())) {
                        field_tilde = true;
                    }
                    if !field_tilde {
                        if let Some(Ok(r)) = reference {
                            field_name = r;
                        } else if let Some(f) = super::listproj::list_implicit_catalog_field(ctx, o, &field_name).filter(|f| !f.is_empty()) {
                            field_name = f;
                        }
                    }
                    if field_tilde {
                        parts[0] = format!("~{}", o.name);
                    }
                    if parts.len() > 1 {
                        let folded = parts[1..].join(".");
                        if stored.starts_with(&format!("{folded}.")) {
                            if !second.is_empty() && second_at == parts.len() as i64 {
                                second.push_str(&stored[folded.len()..]);
                                second_at = 2;
                            }
                            parts.truncate(1);
                        }
                    }
                    if let Some(secondary) = secondary.filter(|_| (ctx.opts.hooks.is_none() || field_tilde) && (!o.manual || ((ctx.opts.hooks.is_some() || o.main_table) && std_field_english(stored)))) {
                        second = format!("~{}.{}", o.name, secondary);
                        second_at = parts.len() as i64 + 1;
                    }
                    parts.push(field_name);
                    continue;
                }
            }
            return None;
        }
        // a row of a collection by its index: {n, e67e2953…} → [n]
        if p.len() == 2 && is(p.get(1), COLLECTION_ROW_SOURCE) && digits(&js(&p[0])) && !parts.is_empty() {
            let last = parts.last_mut().unwrap();
            last.push_str(&format!("[{}]", js(&p[0])));
            continue;
        }
        if p.len() == 2 && is(p.get(1), ADDED_COLUMN) {
            if let Some(o) = owner {
                if let Some(c) = o.added_names.get(&format!("{}/{}", added_key(v, i), js(&p[0]))) {
                    parts.push(c.clone());
                    continue;
                }
            }
        }
        if p.len() == 2 && is(p.first(), "0") && js(&p[1]) == tv_str("REPORT_COMPOSER") {
            parts.push("SettingsComposer".into());
            composer_at = parts.len() as i64;
            continue;
        }
        let tot = p.len() == 2 && is(p.first(), "101000000");
        let member = if tot { ctx.opts.member_at(&[B::T("0".into()), p[1].clone()], v.get(i - 1)) } else { ctx.opts.member_at(p, v.get(i - 1)) }?;
        if i == 2 && !tot && is(p.first(), "0") && foreign_member(ctx, owner, &js(&p[1])) {
            return None;
        }
        parts.push(if tot { format!("Total{member}") } else { member });
        if !tot && ctx.opts.composer(p) {
            composer_at = parts.len() as i64;
        }
    }
    let mut out = parts.join(".");
    if !second.is_empty() && second_at == parts.len() as i64 {
        out.push_str(&second);
    }
    Some(out)
}
fn tv_str(name: &str) -> &'static str {
    t(name).as_str().unwrap_or("")
}

/// A path the export cannot name, written as its cells (ibcmd: `1000001/0:uuid/-4`).
#[allow(clippy::neg_cmp_op_on_partial_ord)] // JS semantics: a NaN must fail the comparison too
pub fn raw_data_path(ctx: &Ctx, v: Option<&B>) -> Option<String> {
    let v = list(v)?;
    let v1 = list(v.get(1));
    let id0 = v1.and_then(|l| l.first()).map(js).unwrap_or_default();
    if is(v.first(), "1") && v1.is_some_and(|l| l.len() == 1) && digits(&id0) && ctx.attr(&id0).is_none() {
        return Some(id0);
    }
    if !(num(v.first()).unwrap_or(f64::NAN) > 1.0) || !v1.is_some_and(|l| l.len() == 1) {
        return None;
    }
    if ctx.opts.unresolved_type.is_some() {
        return None;
    }
    let known = ctx.attr(&id0)?;
    if !known.name.is_empty() && is(v.first(), "2") {
        if let Some(l) = list(v.get(2)).filter(|l| l.len() == 1) {
            if is(l.first(), "10000000") {
                let tilde = known.fields.is_some() && list_tilde(ctx, known, "DefaultPicture");
                return Some(format!("{}{}.DefaultPicture", if tilde { "~" } else { "" }, known.name));
            }
        }
    }
    let n = num(v.first()).unwrap_or(0.0) as usize;
    let mut out = vec![id0];
    for i in 2..=n {
        let s = list(v.get(i))?;
        // with its configuration a member's positive number is one the object no longer has: the path is dropped
        if ctx.opts.hooks.is_some() && s.len() == 1 && crate::re!(r"^[1-9]\d*$").is_match(&js(&s[0])) {
            return None;
        }
        if s.len() == 1 && int_like(&js(&s[0])) {
            out.push(js(&s[0]));
            continue;
        }
        let ok = s.len() == 2 && {
            let u = js(&s[1]);
            u.len() >= 9 && u.as_bytes()[8] == b'-' && u[..8].bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
        };
        if !ok {
            return None;
        }
        out.push(format!("{}:{}", js(&s[0]), js(&s[1])));
    }
    Some(out.join("/"))
}

/// A table over a value table attribute or a tabular section of the object: it has a row filter.
pub fn filterable(ctx: &Ctx, v: &[B]) -> bool {
    match num(v.first()) {
        Some(1.0) => ctx
            .attr(&js_opt(list(v.get(1)).and_then(|l| l.first())))
            .is_some_and(|a| holds(&a.rec[..a.rec.len().min(13)], "acf6192e-81ca-46ef-93a6-5a6968b78663")),
        Some(2.0) => ctx.opts.tabular(v.get(2)),
        _ => false,
    }
}
