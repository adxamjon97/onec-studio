//! What a dynamic list's manual query projects, read with the query parser (port of v8-form-export.js
//! legacyListQuerySelect, mainTableSelectAll, listProjection, listProjectionTable, listFieldMasked,
//! listFolderField, listImplicitCatalogField, listFilterSources, renamedStandardListField,
//! projectedListFieldCase).
use super::core::*;
use super::ctx::*;
use super::query::{field_aliased_away, first_union_part, kind_by_name, last_batch_query, query_broken, query_fields_full};
use super::sdbl::{last_select, Expr, Select, Source};
use crate::to_bin::brace::B;
use crate::to_bin::form::data::t;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// STD_FIELD_NAMES: a standard field's English name by its Russian one.
pub fn std_en(ru: &str) -> Option<&'static str> {
    t("STD_FIELD_NAMES").get(ru).and_then(|v| v.as_str())
}
/// STD_FIELD_RUSSIAN: a standard field's Russian name by its English one.
pub fn std_ru(en: &str) -> Option<&'static str> {
    t("STD_FIELD_NAMES").as_object().and_then(|m| m.iter().filter(|(_, v)| v.as_str() == Some(en)).map(|(k, _)| k.as_str()).last())
}
/// STD_FIELD_ENGLISH: the English name of a standard field.
pub fn is_std_en(en: &str) -> bool {
    std_ru(en).is_some()
}

thread_local! {
    static SELECTS: RefCell<HashMap<String, Option<Rc<Select>>>> = RefCell::new(HashMap::new());
}

/// legacyListQuerySelect: the last statement of the query when it is a SELECT.
pub fn list_select(query: &str) -> Option<Rc<Select>> {
    SELECTS.with(|c| {
        if let Some(s) = c.borrow().get(query) {
            return s.clone();
        }
        let s = last_select(query).map(Rc::new);
        let mut m = c.borrow_mut();
        if m.len() > 4096 {
            m.clear();
        }
        m.insert(query.to_string(), s.clone());
        s
    })
}

pub struct Props {
    pub lp: HashMap<String, B>,
}
impl Props {
    pub fn of(owner: &Attr) -> Props {
        Props { lp: list_props(&owner.rec) }
    }
    pub fn cell(&self, k: &str, i: usize) -> String {
        self.lp.get(k).and_then(|m| list(Some(m))).and_then(|m| m.get(i)).map(js).unwrap_or_default()
    }
    pub fn main_id(&self) -> String {
        self.cell("MainTable", 2)
    }
    pub fn category(&self) -> String {
        self.cell("MainTableCategory", 1)
    }
    pub fn query(&self) -> String {
        self.lp.get("QueryText").and_then(|v| list(Some(v))).and_then(|l| str_of(l.get(1))).unwrap_or("").to_string()
    }
    pub fn has_main(&self) -> bool {
        list_has_main_table(&self.lp)
    }
}

/// mainTableSelectAll: the projection selects every field of the main table (None: cannot tell).
pub fn main_table_select_all(query: &str, table: &str) -> Option<bool> {
    if table.is_empty() || !query.contains('*') {
        return Some(false);
    }
    let select = list_select(query)?;
    let mut all = false;
    let mut qualified = HashSet::new();
    for f in &select.fields {
        match &f.expr {
            Expr::Ident(n) if n == "*" => all = true,
            Expr::Compound(p) if p.len() == 2 && p[1] == "*" => {
                qualified.insert(p[0].to_lowercase());
            }
            _ => {}
        }
    }
    let mut uncertain = false;
    for (source, alias) in select.sources() {
        let name = source.table_name();
        let parts: Vec<&str> = name.map(|n| n.split('.').collect()).unwrap_or_default();
        let alias = alias.map(str::to_string).unwrap_or_else(|| parts.last().copied().unwrap_or("").to_string()).to_lowercase();
        if !all && !qualified.contains(&alias) {
            continue;
        }
        if !matches!(source, Source::Table(..)) {
            uncertain = true;
            continue;
        }
        if let Some(kind) = parts.first().and_then(|k| kind_by_name(k)) {
            if parts.len() == 2 && format!("{kind}.{}", parts[1]).to_lowercase() == table.to_lowercase() {
                return Some(true);
            }
        }
    }
    if uncertain { None } else { Some(false) }
}

#[derive(Clone, Debug)]
pub struct Case {
    pub name: String,
    pub alias: bool,
    pub source: Option<(String, String)>,
    pub literal: bool,
}

/// listProjection: the first part of the last query, and its fields by name in lower case (None: two
/// fields differ only in case).
pub struct Projection {
    pub projection: String,
    pub union: bool,
    pub cases: HashMap<String, Option<Case>>,
}

pub fn list_projection(query: &str) -> Projection {
    let q = last_batch_query(query);
    let projection = first_union_part(&q);
    let f = query_fields_full(&projection);
    let mut cases: HashMap<String, Option<Case>> = HashMap::new();
    for name in &f.names {
        let key = name.to_lowercase();
        let v = if cases.contains_key(&key) {
            None
        } else {
            Some(Case { name: name.clone(), alias: f.aliases.contains(name), source: f.paths.get(name).cloned(), literal: f.literals.contains(name) })
        };
        cases.insert(key, v);
    }
    Projection { union: projection != q, projection, cases }
}

/// listProjectionTable: the table a source alias of the projection reads (Kind.Name).
pub fn list_projection_table(projection: &str, alias: &str) -> Option<String> {
    let select = list_select(projection)?;
    let mut tables = HashMap::new();
    for (source, a) in select.sources() {
        let Some(name) = source.table_name() else { continue };
        let parts: Vec<&str> = name.split('.').collect();
        if parts.len() != 2 {
            continue;
        }
        if let Some(kind) = kind_by_name(parts[0]) {
            tables.insert(a.unwrap_or(parts[1]).to_lowercase(), format!("{kind}.{}", parts[1]));
        }
    }
    tables.get(&alias.to_lowercase()).cloned()
}

fn conf(ctx: &Ctx) -> bool {
    ctx.opts.hooks.is_some()
}
fn ext(ctx: &Ctx) -> bool {
    ctx.opts.ext == Some(true)
}

/// listFieldMasked: the field is in password mode in the table the list reads it from.
pub fn list_field_masked(ctx: &Ctx, owner: &Attr, field: &str) -> bool {
    if !conf(ctx) || ext(ctx) || field.contains('.') {
        return false;
    }
    if ctx.opts.compat > 0 && ctx.opts.compat < 80312 {
        return false;
    }
    let p = Props::of(owner);
    let main_id = if owner.main_table && p.category() == "1" { Some(p.main_id()) } else { None };
    if !owner.manual {
        return main_id.is_some_and(|m| ctx.opts.list_field_masked(&m, field));
    }
    let Some(q) = owner.query_text.as_deref() else { return false };
    if owner.avail_fields {
        return false;
    }
    let cache = list_projection(q);
    let key = field.to_lowercase();
    if let Some(entry) = cache.cases.get(&key) {
        let Some((alias, member)) = entry.as_ref().and_then(|e| e.source.clone()) else { return false };
        return list_projection_table(&cache.projection, &alias).is_some_and(|tb| ctx.opts.list_field_masked(&tb, &member));
    }
    main_id.is_some_and(|m| {
        ctx.opts.list_field_masked(&m, field) && main_table_select_all(&cache.projection, &ctx.opts.ref_name(&m).unwrap_or_default()) == Some(true)
    })
}

/// listFolderField: a manual list over a catalog reads IsFolder though its query does not select it
/// ("" when the English field of the list owns the column).
pub fn list_folder_field(ctx: &Ctx, owner: &Attr, field: &str) -> Option<String> {
    if field != "IsFolder" && field != "ЭтоГруппа" {
        return None;
    }
    if !owner.manual || ext(ctx) || !conf(ctx) {
        return None;
    }
    let p = Props::of(owner);
    let query = p.query();
    let projection = first_union_part(&last_batch_query(&query));
    let selected = query_fields_full(&projection);
    let table = p.main_id();
    let avail_has = |f: &str| owner.avail.as_ref().is_some_and(|a| a.contains(f));
    let implicit = p.has_main()
        && ctx.opts.ref_name(&table).unwrap_or_default().starts_with("Catalog.")
        && ctx.opts.table_has_field(&table, "IsFolder") == Some(true)
        && !query.is_empty()
        && !selected.has("IsFolder")
        && !selected.has("ЭтоГруппа")
        && !(owner.avail_fields && avail_has("ЭтоГруппа"))
        && !field_aliased_away(&projection, "ЭтоГруппа")
        && !field_aliased_away(&projection, "IsFolder")
        // `НЕОПРЕДЕЛЕНО КАК Ссылка`: the list reads no row of the catalog, so no folder flag either (ST-35)
        && !crate::re!(r"(?i)(?:НЕОПРЕДЕЛЕНО|UNDEFINED)\s+(?:КАК|AS)\s+(?:Ссылка|Ref)(?:$|[^А-Яа-яЁё_0-9A-Za-z])").is_match(&projection)
        && !ctx.opts.hooks.as_ref().is_some_and(|h| query_broken(&**h, &query));
    if !implicit {
        return None;
    }
    if field == "ЭтоГруппа" && owner.fields.as_ref().is_some_and(|f| f.map.iter().any(|(_, n)| n == "IsFolder")) {
        return Some(String::new());
    }
    Some("IsFolder".into())
}

/// listImplicitCatalogField: the standard name an unprojected header field of a list over its own catalog
/// is read by ("" for none, None when the rule does not apply).
pub fn list_implicit_catalog_field(ctx: &Ctx, owner: &Attr, field: &str) -> Option<String> {
    if let Some(f) = list_folder_field(ctx, owner, field) {
        return Some(f);
    }
    if !owner.manual || !owner.main_table || owner.avail_fields || owner.broken_query || ext(ctx) || !conf(ctx) {
        return None;
    }
    if field != "Ссылка" && field != "ПометкаУдаления" {
        return None;
    }
    let p = Props::of(owner);
    let id = p.main_id();
    let query = p.query();
    let table = ctx.opts.ref_name(&id).unwrap_or_default();
    let standard = std_en(field)?;
    let avail_has = |f: &str| owner.avail.as_ref().is_some_and(|a| a.contains(f));
    if query.is_empty() || p.category() != "1" || !table.starts_with("Catalog.") || ctx.opts.table_has_field(&id, standard) != Some(true)
        || avail_has(field) || avail_has(standard)
    {
        return None;
    }
    let clean = crate::re!(r#""(?:""|[^"])*"|//[^\r\n]*"#).replace_all(&query, " ").into_owned();
    let source = crate::re!(r"(?i)\s(?:ИЗ|FROM)\s+(?:Справочник|Catalog)\.([\p{L}\p{N}_]+)(?:\s+(?:КАК|AS)\s+[\p{L}\p{N}_]+)?\s*$").captures(&clean)?;
    if format!("Catalog.{}", &source[1]).to_lowercase() != table.to_lowercase()
        || crate::re!(r"(?i)(?:СОЕДИНЕНИЕ|JOIN|ОБЪЕДИНИТЬ|UNION)\s|\.\s*\*").is_match(&clean)
        || field_aliased_away(&clean, field)
        || field_aliased_away(&clean, standard)
    {
        return None;
    }
    Some(standard.to_string())
}

/// listFilterSources: the members a composition filter ({ГДЕ …}) names, with their sources' aliases.
fn list_filter_sources(select: &Select, sole: Option<&str>) -> HashMap<String, HashSet<String>> {
    let mut filters: HashMap<String, HashSet<String>> = HashMap::new();
    for ext in &select.extensions {
        let Some(clause) = crate::re!(r"(?is)^\{\s*(?:ГДЕ|WHERE)\s+([^{}]*)\}$").captures(ext) else { continue };
        for item in clause[1].split(',') {
            let Some(path) = crate::re!(r"^\s*([\p{L}_][\p{L}\p{N}_]*)(?:\s*\.\s*([\p{L}_][\p{L}\p{N}_]*))?(?:\s*\.\s*\*)?\s*$").captures(item) else { continue };
            let alias = match path.get(2) {
                Some(_) => Some(path[1].to_lowercase()),
                None => sole.map(str::to_string),
            };
            let Some(alias) = alias else { continue };
            let member = path.get(2).unwrap_or(path.get(1).unwrap()).as_str().to_lowercase();
            filters.entry(member).or_default().insert(alias);
        }
    }
    filters
}

/// renamedStandardListField: the query projects a standard field of the main table under another name
/// ("alias") or binds it to another source by a composition filter ("foreignFilter").
pub fn renamed_standard_list_field(ctx: &Ctx, owner: &Attr, field: &str) -> Option<&'static str> {
    if ext(ctx) || !conf(ctx) || !owner.manual || !owner.main_table || owner.avail_fields || !is_std_en(field)
        || owner.avail.as_ref().is_some_and(|a| a.contains(field))
    {
        return None;
    }
    let p = Props::of(owner);
    let table = ctx.opts.ref_name(&p.main_id()).unwrap_or_default();
    let projection = first_union_part(&last_batch_query(&p.query()));
    if !crate::re!(r"^(Catalog|Document)\.").is_match(&table) || main_table_select_all(&projection, &table) != Some(false) {
        return None;
    }
    let select = list_select(&projection)?;
    let mut selected: HashSet<String> = HashSet::new();
    let mut renamed: HashMap<String, &'static str> = HashMap::new();
    let sole_alias = match select.from.as_slice() {
        [c] if matches!(c.source, Source::Table(..)) && c.joins.is_empty() => {
            Some(c.alias.clone().unwrap_or_else(|| c.source.table_name().unwrap().rsplit('.').next().unwrap_or("").to_string()).to_lowercase())
        }
        _ => None,
    };
    let sole_table = sole_alias.as_ref().is_some_and(|a| list_projection_table(&projection, a).is_some_and(|tb| tb.to_lowercase() == table.to_lowercase()));
    let filters = list_filter_sources(&select, if sole_table { sole_alias.as_deref() } else { None });
    for item in &select.fields {
        if let Some(a) = &item.alias {
            selected.insert(a.clone());
        }
        let (member, source_alias) = match &item.expr {
            Expr::Compound(p) if p.len() == 2 && list_projection_table(&projection, &p[0]).is_some_and(|tb| tb.to_lowercase() == table.to_lowercase()) => {
                (p[1].clone(), Some(p[0].to_lowercase()))
            }
            Expr::Ident(n) if sole_table => (n.clone(), sole_alias.clone()),
            _ => continue,
        };
        let standard = std_en(&member).map(String::from).unwrap_or(member.clone());
        if !is_std_en(&standard) {
            continue;
        }
        let localized = std_ru(&standard).unwrap_or("");
        let fs = if item.alias.as_deref() == Some(localized) {
            filters.get(&member.to_lowercase()).or_else(|| filters.get(&localized.to_lowercase()))
        } else {
            None
        };
        if item.alias.is_none() || fs.is_some_and(|f| source_alias.as_ref().is_some_and(|a| f.contains(a))) {
            selected.insert(standard);
        } else {
            renamed.insert(standard, if fs.is_some() { "foreignFilter" } else { "alias" });
        }
    }
    for n in &selected {
        renamed.remove(n);
    }
    renamed.get(field).copied()
}

/// projectedListFieldCase: the spelling under which the projection gives the list's field (None: as it is).
pub fn projected_list_field_case(ctx: &Ctx, owner: &Attr, field: &str, secondary: Option<&str>) -> Option<String> {
    if !conf(ctx) || !owner.manual || owner.avail_fields || owner.broken_query || field.contains('.') {
        return None;
    }
    let q = owner.query_text.as_deref()?;
    if list_field_masked(ctx, owner, field) {
        return None;
    }
    let cache = list_projection(q);
    if ext(ctx) {
        let standard = std_en(field)?;
        if standard != "Ref" && standard != "Period" {
            return None;
        }
        let selected = cache.cases.get(&field.to_lowercase()).cloned().flatten();
        let Some(sel) = selected else { return None };
        if cache.union || sel.alias || cache.cases.contains_key(&standard.to_lowercase()) {
            return None;
        }
        let (alias, _) = sel.source?;
        let tb = list_projection_table(&cache.projection, &alias)?;
        return (ctx.opts.table_has_field(&tb, standard) == Some(true)).then(|| standard.to_string());
    }
    let key = field.to_lowercase();
    if let Some(Some(entry)) = cache.cases.get(&key) {
        let table = if !entry.alias { entry.source.as_ref().and_then(|s| list_projection_table(&cache.projection, &s.0)) } else { None };
        let name = table.and_then(|tb| ctx.opts.table_field_case(&tb, &entry.name)).unwrap_or(entry.name.clone());
        return (name != field || entry.name != field).then_some(name);
    }
    if cache.cases.contains_key(&key) || !owner.main_table {
        return None;
    }
    let p = Props::of(owner);
    let main_id = p.main_id();
    let canonical = ctx.opts.table_field_case(&main_id, field);
    if let Some(sec) = secondary {
        if matches!(field, "Code" | "Description" | "DeletionMark") && std_ru(field) == Some(sec) {
            if let Some(Some(joined)) = cache.cases.get(&sec.to_lowercase()) {
                if let Some((alias, member)) = joined.source.as_ref().filter(|s| s.1.to_lowercase() == sec.to_lowercase()) {
                    let _ = member;
                    let table = list_projection_table(&cache.projection, alias);
                    let main = ctx.opts.ref_name(&main_id);
                    if let (Some(main), Some(table)) = (main, table) {
                        if table.starts_with("Catalog.") && table.to_lowercase() != main.to_lowercase() && ctx.opts.table_has_field(&table, field) == Some(true) {
                            if !joined.alias {
                                return Some(field.to_string());
                            }
                            if !(ctx.opts.compat > 0 && ctx.opts.compat <= 80310) {
                                return Some(joined.name.clone());
                            }
                        }
                    }
                }
            }
        }
    }
    let main = ctx.opts.ref_name(&main_id).unwrap_or_default();
    canonical.filter(|_| main_table_select_all(&cache.projection, &main) == Some(true))
}

/// requiredListFieldUnavailable: a field the list always reads is written with a tilde (UseAlways).
pub fn required_list_field_unavailable(ctx: &Ctx, owner: Option<&Attr>, p: &Props, field: &str, secondary: Option<&str>) -> bool {
    let Some(owner) = owner else { return false };
    let unavailable = super::datapath::list_tilde(ctx, owner, field);
    if field == "DefaultPicture" || ext(ctx) || !conf(ctx) {
        return unavailable;
    }
    let table_id = if p.category() == "1" { p.main_id() } else { String::new() };
    let table = if table_id.is_empty() { String::new() } else { ctx.opts.ref_name(&table_id).unwrap_or_default() };
    let document = crate::re!(r"^Document\.[^.]+$").is_match(&table);
    if !owner.manual {
        return if field == "Posted" && document { false } else { unavailable };
    }
    let Some(qt) = p.lp.get("QueryText").and_then(|v| list(Some(v))).and_then(|l| str_of(l.get(1))) else { return unavailable };
    let qt = qt.to_string();
    let legacy = ctx.opts.ext == Some(false) && ctx.opts.compat > 0 && ctx.opts.compat <= 80308;
    let avail_has = |f: &str| owner.avail.as_ref().is_some_and(|a| a.contains(f));
    if unavailable {
        if !owner.broken_query && !table.is_empty() && secondary.is_none() && owner.avail_fields && avail_has(field) && ctx.opts.table_has_section(&table_id, field) {
            let proj = list_projection(owner.query_text.as_deref().unwrap_or(""));
            if let Some(select) = list_select(&proj.projection) {
                if select.fields.iter().any(|c| {
                    matches!(&c.expr, Expr::Compound(parts) if c.alias.is_none() && parts.len() == 3 && parts[2] == "*"
                        && parts[1].to_lowercase() == field.to_lowercase()
                        && list_projection_table(&proj.projection, &parts[0]).is_some_and(|tb| tb.to_lowercase() == table.to_lowercase()))
                }) {
                    return false;
                }
            }
        }
        if !owner.broken_query && !table.is_empty() && field == "DataVersion" {
            let vp = first_union_part(&last_batch_query(&qt));
            let vf = query_fields_full(&vp);
            if secondary == Some("ВерсияДанных") && vf.has("ВерсияДанных") {
                return false;
            }
            if let Some((alias, member)) = vf.paths.get("ВерсияДанных") {
                if secondary.is_none() && legacy && table.starts_with("Catalog.") && member == "ВерсияДанных"
                    && list_projection_table(&vp, alias).is_some_and(|tb| tb.to_lowercase() == table.to_lowercase())
                {
                    return false;
                }
            }
        }
        if !owner.broken_query && owner.main_table && p.category() == "3" && (field == "Ref" || field == "IsFolder") && secondary.is_some() && secondary == std_ru(field)
            && ctx.opts.ref_name(&p.main_id()).is_some_and(|n| crate::re!(r"^InformationRegister\.[^.]+$").is_match(&n))
        {
            let sf = query_fields_full(&qt);
            if sf.has(field) || sf.has(secondary.unwrap()) {
                return false;
            }
        }
        return true;
    }
    if field != "Type" && !field.contains('.') && crate::re!(r"^DocumentJournal\.[^.]+$").is_match(&table) && !is_std_en(field) && std_en(field).is_none()
        && ctx.opts.table_has_field(&table_id, field) == Some(true)
    {
        let jq = first_union_part(&last_batch_query(&qt));
        if !query_fields_full(&jq).has(field) && main_table_select_all(&jq, &table) == Some(false) {
            return true;
        }
    }
    if secondary.is_none() && (field == "Code" || field == "Ref") && crate::re!(r"^Catalog\.[^.]+$").is_match(&table) {
        let cq = first_union_part(&last_batch_query(&qt));
        let cf = query_fields_full(&cq);
        let translated = std_ru(field).unwrap_or("");
        let source = cf.paths.get(translated).map(|p| p.1.clone());
        if !cf.has(field) && cf.aliases.contains(translated) && source.as_deref().is_some_and(|s| s == field || s == translated)
            && main_table_select_all(&cq, &table) == Some(false)
        {
            let outer = list_select(&cq);
            let hit = match &outer {
                None => true,
                Some(o) => o.fields.iter().any(|c| {
                    let member = match &c.expr {
                        Expr::Compound(p) => p.last().cloned(),
                        _ => None,
                    };
                    c.alias.as_deref() == Some(translated) && member.as_deref().is_some_and(|m| m == field || m == translated)
                }),
            };
            if hit {
                return true;
            }
        }
    }
    if legacy && field == "Ref" && crate::re!(r"^Catalog\.[^.]+$").is_match(&table) {
        if let Some(outer) = list_select(&qt) {
            let reference = crate::re!(r"(?i)^(?:Ref|Ссылка)$");
            let renamed = outer.fields.iter().any(|f| {
                f.alias.as_deref().is_some_and(|a| !reference.is_match(a)) && matches!(&f.expr, Expr::Compound(p) if reference.is_match(p.last().unwrap()))
            });
            let projected = outer.fields.iter().any(|f| {
                let n = f.alias.clone().or_else(|| match &f.expr {
                    Expr::Ident(n) => Some(n.clone()),
                    Expr::Compound(p) => p.last().cloned(),
                    _ => None,
                });
                n.is_some_and(|n| crate::re!(r"(?i)^(?:Ref|Ссылка|\*)$").is_match(&n))
            });
            if renamed && !projected {
                return true;
            }
        }
    }
    let register_dimension = ctx.opts.ext == Some(false) && ctx.opts.compat > 0 && ctx.opts.compat < 80300
        && crate::re!(r"^InformationRegister\.[^.]+$").is_match(&table) && ctx.opts.member_kind(&table_id, field).as_deref() == Some("Dimension");
    let task = crate::re!(r"^Task\.[^.]+$").is_match(&table);
    if (register_dimension || task) && !owner.calculated.contains(field) {
        let sq = first_union_part(&last_batch_query(&qt));
        let proj = query_fields_full(&sq);
        let primary = field.to_lowercase();
        let localized = if legacy { std_ru(field) } else { None };
        let alternate = if task { secondary.or(localized).map(|s| s.to_lowercase()) } else { None };
        let projected = proj.names.iter().any(|n| {
            let l = n.to_lowercase();
            l == primary || Some(&l) == alternate.as_ref()
        });
        if !projected && main_table_select_all(&sq, &table) == Some(false) {
            return true;
        }
    }
    let folder = field == "IsFolder" && secondary.is_none() && table.starts_with("Catalog.");
    if !folder && (!owner.avail_fields || std_en(field).is_none()) {
        return false;
    }
    let query = first_union_part(&last_batch_query(&super::query::strings_and_comments(&qt)));
    if folder {
        let sf = query_fields_full(&query);
        return !sf.has("IsFolder") && sf.aliases.contains("ЭтоГруппа")
            && sf.paths.get("ЭтоГруппа").is_some_and(|p| crate::re!(r"(?i)^(?:ЭтоГруппа|IsFolder)$").is_match(&p.1));
    }
    let auto_off = p.cell("AutoFillAvailableFields", 1) == "0";
    if let Some(sel) = crate::re!(r"(?i)\{\s*(?:ВЫБРАТЬ|SELECT)\s+([^{}]*)\}").captures(&query) {
        if auto_off && !crate::re!(r"^\s*\*\s*(?:,|$)").is_match(&sel[1]) {
            let cleaned = crate::re!(r"\.\s*\*(\s*(?:,|$))").replace_all(&sel[1], "$1");
            let fields = query_fields_full(&format!("SELECT {cleaned}"));
            return !fields.has(field) && !std_en(field).is_some_and(|e| fields.has(e));
        }
    }
    if crate::re!(r"\.\s*\*").is_match(&query) {
        return false;
    }
    let sel = query_fields_full(&query);
    !sel.has(field) && sel.paths.values().any(|p| p.1 == field)
}

/// projectedListReferencePath: a list field through a reference (Ref.Статус): Some(Ok) the path it is
/// read by, Some(Err) a step the referenced tables do not have (the field is unavailable), None unknown.
pub fn projected_list_reference_path(ctx: &Ctx, owner: &Attr, field: &str) -> Option<Result<String, ()>> {
    let dot = field.find('.')?;
    if ext(ctx) || !conf(ctx) || owner.broken_query {
        return None;
    }
    let parts: Vec<&str> = field.split('.').collect();
    if parts.iter().any(|p| !crate::re!(r"^[\p{L}_][\p{L}\p{N}_]*$").is_match(p)) {
        return None;
    }
    let head = parts[0];
    let mut member = head.to_string();
    let mut table: Option<String> = None;
    let mut entry: Option<Case> = None;
    let p = Props::of(owner);
    let main_name = || if p.category() == "1" { ctx.opts.ref_name(&p.main_id()) } else { None };
    if owner.manual && owner.query_text.as_deref().is_some_and(|q| !q.is_empty()) {
        let cache = list_projection(owner.query_text.as_deref().unwrap());
        let key = head.to_lowercase();
        if cache.union {
            return None;
        }
        entry = cache.cases.get(&key).cloned().flatten().or_else(|| std_ru(head).and_then(|r| cache.cases.get(&r.to_lowercase()).cloned().flatten()));
        if entry.as_ref().is_some_and(|e| e.literal) {
            return Some(Err(()));
        }
        if let Some((alias, m)) = entry.as_ref().and_then(|e| e.source.clone()) {
            table = list_projection_table(&cache.projection, &alias);
            member = m;
        } else if !cache.cases.contains_key(&key) && owner.main_table {
            table = main_name().filter(|t| main_table_select_all(&cache.projection, t) == Some(true));
        }
    } else if !owner.manual && owner.main_table {
        table = main_name();
    }
    let table = table?;
    let schema = ctx.opts.query_table_fields(&table, None);
    if !owner.manual && parts.len() == 2 {
        let section = schema.as_ref().and_then(|s| s.tabular.get(&member.to_lowercase())).and_then(|v| v.first().cloned());
        if let Some(cols) = section.and_then(|s| ctx.opts.query_table_fields(&s, None)).and_then(|s| s.list_columns.clone()) {
            return if cols.contains(&parts[1].to_lowercase()) { None } else { Some(Err(())) };
        }
    }
    let mut types: Vec<String> = schema.as_ref().and_then(|s| s.types.get(&member.to_lowercase())).cloned().filter(|t| !t.is_empty())?;
    for i in 1..parts.len() {
        let mut next: Vec<String> = Vec::new();
        let name = parts[i].to_lowercase();
        for ty in &types {
            let target = crate::re!(r"^cfg:([A-Za-z0-9_]+)Ref\.([^.]+)$").captures(ty).and_then(|r| ctx.opts.query_table_fields(&format!("{}.{}", &r[1], &r[2]), None));
            let target = target?;
            if !target.fields.contains_key(&name) {
                continue;
            }
            if i == parts.len() - 1 {
                let implicit = match &entry {
                    Some(e) => !e.alias && !owner.avail_fields,
                    None => !owner.manual && table.starts_with("DocumentJournal."),
                };
                return if implicit && head == "Ссылка" && crate::re!(r"(?i)^(?:Ссылка|Ref)$").is_match(&member) { Some(Ok(format!("Ref{}", &field[dot..]))) } else { None };
            }
            let desc = target.types.get(&name).filter(|d| !d.is_empty())?;
            for d in desc {
                if !next.contains(d) {
                    next.push(d.clone());
                }
            }
        }
        if next.is_empty() {
            return Some(Err(()));
        }
        types = next;
    }
    None
}
