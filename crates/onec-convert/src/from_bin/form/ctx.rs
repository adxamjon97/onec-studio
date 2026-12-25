//! What a form's export keeps while it walks the records: the options of the file, the attributes,
//! commands and items by id, the notes (port of v8-form-export.js Ctx, readAttributes, listFields,
//! listProps, patternTypeNames, typeXml).
use super::core::*;
use crate::to_bin::brace::B;
use std::collections::{HashMap, HashSet};

/// What a configuration's form asks of the configuration (v8-cf-export.js formOptions); an external
/// file's form has none of it.
pub trait Hooks: super::query::Tables {
    /// a member of a path by its ref; prev: the step before it
    fn member(&self, p: &[B], prev: Option<&B>) -> Option<String>;
    /// an object's full name, or a predefined item's
    fn ref_name(&self, id: &str) -> Option<String>;
    /// an object's full name, a predefined item's by the type it belongs to
    fn ref_name_typed(&self, id: &str, _type_id: &str) -> Option<String> {
        self.ref_name(id)
    }
    /// the register's dimension of the form's object's reference type
    fn dimension_of(&self, _register_id: &str) -> Option<String> {
        None
    }
    /// an object's standard commands exist
    fn has_std_commands(&self, _id: &str) -> bool {
        true
    }
    /// the object has something to be based on; None when its record does not say
    fn has_based_on(&self, _id: &str) -> Option<bool> {
        None
    }
    /// a catalog's owners; None: none read
    fn owners_of(&self, _id: &str) -> Option<Vec<String>> {
        None
    }
    /// a name of this export alone (an extension: not one only its parent has)
    fn local_ref_name(&self, id: &str) -> Option<String> {
        self.ref_name(id)
    }
    /// memberOfType: the standard member of a type by its negative code; Some(Err): the type lacks it
    fn member_of_type(&self, _type_id: &str, _code: &str) -> Option<Result<String, ()>> {
        None
    }
    /// the register's k-th master dimension (from 0)
    fn master_dimension(&self, _register_id: &str, _k: usize) -> Option<String> {
        None
    }
    /// constantsUseAlways: the constants a constants set reads always by default (their short names)
    fn constants_use_always(&self, _v85: bool) -> Option<Vec<String>> {
        None
    }
    /// a constant whose value is a value storage
    fn constant_value_is_storage(&self, _id: &str) -> bool {
        false
    }
    /// a journal none of whose documents can post
    fn journal_cannot_post(&self, _id: &str) -> bool {
        false
    }
    /// documentCanPost: the document of an object type posts (its own export's knowledge); None: not known
    fn document_can_post(&self, _type: &str) -> Option<bool> {
        None
    }
    /// the configuration's script variant (Russian, English)
    fn script_variant(&self) -> Option<String> {
        None
    }
    /// a type's own entry before the names (typeEntry): the configuration's any reference
    fn type_entry(&self, _id: &str) -> Option<(String, String)> {
        None
    }
    /// what a member of a table is (Dimension, Resource, Attribute…); None: none such
    fn member_kind(&self, _table: &str, _field: &str) -> Option<String> {
        None
    }
    /// a metadata member's platform type of its own (v8:ValueListType, v8:StandardPeriod…), by its uuid
    fn metadata_member_type(&self, _id: &str) -> Option<String> {
        None
    }
    /// a table (uuid or full name) has the field
    fn table_has_field(&self, table: &str, field: &str) -> bool;
    /// a table (uuid or full name) has a tabular section of that name
    fn table_has_section(&self, table: &str, name: &str) -> bool;
    /// a configuration's list hides the field (password mode); an extension's never does
    fn list_field_masked(&self, _table: &str, _field: &str) -> bool {
        false
    }
    /// a top-level object (Catalog.X) is in the configuration (None: not known)
    fn object_exists(&self, _full: &str) -> Option<bool> {
        None
    }
    /// a predefined item of a kind that has them (None: the kind has none)
    fn predefined_value_exists(&self, _kind: &str, _object: &str, _item: &str) -> Option<bool> {
        None
    }
    /// the tables (lower case) a reference member of a table points to
    fn query_reference_targets(&self, _table: &str, _field: &str) -> Option<Vec<String>> {
        None
    }
    /// what a query can read of a table (queryTableFields of a configuration; None: not known)
    fn query_table_fields(&self, _table: &str, _source_class: Option<&str>) -> Option<std::sync::Arc<TableSchema>> {
        None
    }
    /// a member's present name when the given one differs from it in case alone
    fn table_field_case(&self, _table: &str, _field: &str) -> Option<String> {
        None
    }
}

/// What a query reads of a table: its members by lower-case name, the reference types of members
/// (cfg:CatalogRef.X), the tabular sections, a section's list columns; `unavailable`: no such data.
#[derive(Default, Clone, Debug)]
pub struct TableSchema {
    pub name: String,
    pub fields: HashMap<String, String>,
    pub types: HashMap<String, Vec<String>>,
    pub tabular: HashMap<String, Vec<String>>,
    pub list_columns: Option<HashSet<String>>,
    pub unavailable: bool,
    pub balance_members: Vec<(String, String)>,
}

/// The options of a form's export: an external file's (v8-export.js formOptions) or, with `hooks`, a
/// configuration's.
#[derive(Default, Clone)]
pub struct Opts {
    pub v85: bool,
    pub version: String,
    pub newer_file: bool,
    /// Designer drops an unresolved type for this default (`"0"`); ibcmd keeps its id (None)
    pub unresolved_type: Option<String>,
    pub option_ids: bool,
    /// the object's members by uuid, its types by id, its tabular sections
    pub members: std::sync::Arc<HashMap<String, String>>,
    pub types: std::sync::Arc<HashMap<String, String>>,
    pub tabular: std::sync::Arc<HashSet<String>>,
    pub composers: std::sync::Arc<HashSet<String>>,
    /// the form declares no composition schema namespace (compatibility before 8.3.19)
    pub no_dcssch: bool,
    /// the form belongs to an external object (an external file)
    pub external_object: bool,
    /// the export of a configuration: `Some(false)` a configuration's, `Some(true)` an extension's
    pub ext: Option<bool>,
    pub compat: u32,
    /// a form an extension borrows: its events are `{n, (event, "before")×n, 1, 0, …}` with call types
    pub adopted: bool,
    /// the base form of a borrowed one (BaseForm)
    pub base_form: bool,
    pub hooks: Option<std::rc::Rc<dyn Hooks>>,
}
impl Opts {
    /// A step of a data path: a standard member by code, or a member of the object.
    pub fn member(&self, p: &[B]) -> Option<String> {
        self.member_at(p, None)
    }
    pub fn member_at(&self, p: &[B], prev: Option<&B>) -> Option<String> {
        if let Some(h) = &self.hooks {
            return h.member(p, prev);
        }
        if p.len() == 1 {
            return (js(&p[0]) == "-2").then(|| "LineNumber".to_string());
        }
        if is(p.first(), "0") {
            return self.members.get(&js_opt(p.get(1))).cloned();
        }
        None
    }
    pub fn ref_name(&self, id: &str) -> Option<String> {
        self.hooks.as_ref().and_then(|h| h.ref_name(id))
    }
    pub fn ref_name_typed(&self, id: &str, type_id: &str) -> Option<String> {
        self.hooks.as_ref().and_then(|h| h.ref_name_typed(id, type_id))
    }
    pub fn local_ref_name(&self, id: &str) -> Option<String> {
        self.hooks.as_ref().and_then(|h| h.local_ref_name(id))
    }
    pub fn dimension_of(&self, id: &str) -> Option<String> {
        self.hooks.as_ref().and_then(|h| h.dimension_of(id))
    }
    pub fn has_std_commands(&self, id: &str) -> bool {
        self.hooks.as_ref().is_none_or(|h| h.has_std_commands(id))
    }
    pub fn has_based_on(&self, id: &str) -> Option<bool> {
        self.hooks.as_ref().and_then(|h| h.has_based_on(id))
    }
    pub fn owners_of(&self, id: &str) -> Option<Vec<String>> {
        self.hooks.as_ref().and_then(|h| h.owners_of(id))
    }
    pub fn member_kind(&self, table: &str, field: &str) -> Option<String> {
        self.hooks.as_ref().and_then(|h| h.member_kind(table, field))
    }
    pub fn metadata_member_type(&self, id: &str) -> Option<String> {
        self.hooks.as_ref().and_then(|h| h.metadata_member_type(id))
    }
    pub fn constants_use_always(&self, v85: bool) -> Option<Vec<String>> {
        self.hooks.as_ref().and_then(|h| h.constants_use_always(v85))
    }
    pub fn constant_value_is_storage(&self, id: &str) -> bool {
        self.hooks.as_ref().is_some_and(|h| h.constant_value_is_storage(id))
    }
    pub fn journal_cannot_post(&self, id: &str) -> bool {
        self.hooks.as_ref().is_some_and(|h| h.journal_cannot_post(id))
    }
    pub fn document_can_post(&self, ty: &str) -> Option<bool> {
        self.hooks.as_ref().and_then(|h| h.document_can_post(ty))
    }
    pub fn master_dimension(&self, register_id: &str, k: usize) -> Option<String> {
        self.hooks.as_ref().and_then(|h| h.master_dimension(register_id, k))
    }
    /// standardMemberOfTypes: the first of the types that has the member
    pub fn member_of_types(&self, ids: &[String], code: &str) -> Option<Result<String, ()>> {
        let h = self.hooks.as_ref()?;
        let mut disabled = false;
        for id in ids {
            match h.member_of_type(id, code) {
                Some(Ok(m)) => return Some(Ok(m)),
                Some(Err(())) => disabled = true,
                None => {}
            }
        }
        disabled.then_some(Err(()))
    }
    pub fn query_table_fields(&self, table: &str, source_class: Option<&str>) -> Option<std::sync::Arc<TableSchema>> {
        self.hooks.as_ref().and_then(|h| h.query_table_fields(table, source_class))
    }
    pub fn table_field_case(&self, table: &str, field: &str) -> Option<String> {
        self.hooks.as_ref().and_then(|h| h.table_field_case(table, field))
    }
    pub fn list_field_masked(&self, table: &str, field: &str) -> bool {
        self.hooks.as_ref().is_some_and(|h| h.list_field_masked(table, field))
    }
    pub fn has_ref_names(&self) -> bool {
        self.hooks.is_some()
    }
    pub fn table_has_field(&self, table: &str, field: &str) -> Option<bool> {
        self.hooks.as_ref().map(|h| h.table_has_field(table, field))
    }
    pub fn table_has_section(&self, table: &str, name: &str) -> bool {
        self.hooks.as_ref().is_some_and(|h| h.table_has_section(table, name))
    }
    pub fn type_name(&self, id: &str) -> Option<String> {
        self.types.get(id).cloned()
    }
    pub fn tabular(&self, p: Option<&B>) -> bool {
        list(p).is_some_and(|p| p.len() == 2 && is(p.first(), "0") && self.tabular.contains(&js(&p[1])))
    }
    pub fn composer(&self, p: &[B]) -> bool {
        p.len() == 2 && is(p.first(), "0") && self.composers.contains(&js(&p[1]))
    }
}

/// The field table of a dynamic list: id → name, the other language's name by id.
#[derive(Default, Clone, Debug)]
pub struct ListFields {
    pub map: Vec<(String, String)>,
    pub second: HashMap<String, String>,
}
impl ListFields {
    pub fn get(&self, id: &str) -> Option<&str> {
        self.map.iter().find(|(k, _)| k == id).map(|(_, v)| v.as_str())
    }
}

#[derive(Default, Clone, Debug)]
pub struct Added {
    pub path: B,
    pub cols: Vec<B>,
}

#[derive(Default, Clone, Debug)]
pub struct Attr {
    pub rec: Vec<B>,
    pub id: String,
    pub name: String,
    /// column id → name, and the column records
    pub columns: HashMap<String, String>,
    pub cols: Vec<B>,
    pub fields: Option<ListFields>,
    pub manual: bool,
    pub main_table: bool,
    pub query_text: Option<String>,
    pub calculated: HashSet<String>,
    /// the fields of the data set (None: not known)
    pub avail: Option<HashSet<String>>,
    pub avail_fields: bool,
    /// the query names what the configuration does not have: the list has no data set
    pub broken_query: bool,
    pub added_names: HashMap<String, String>,
    pub added_records: HashMap<String, B>,
    pub added_value_lists: HashSet<String>,
    pub added: Vec<Added>,
}
impl Attr {
    pub fn is_main(&self) -> bool {
        is(self.rec.get(10), "1")
    }
    fn head(&self, n: usize) -> &[B] {
        &self.rec[..self.rec.len().min(n)]
    }
    pub fn is_value_list(&self) -> bool {
        holds(self.head(13), "4772b3b4-f4a3-49c0-a1a5-8cb5961511a3")
    }
    pub fn is_dynamic_list(&self) -> bool {
        holds(self.head(13), "65abad24-838b-4987-8b35-ed9e2bd4d9c8")
    }
    pub fn is_settings_composer(&self) -> bool {
        holds(self.head(13), "cab0d12b-3c88-4993-8edc-8c3827cadc7d")
    }
    pub fn is_standard_period(&self) -> bool {
        self.rec.get(5).is_some_and(|p| holds(std::slice::from_ref(p), "2fdc88ec-7c9b-43cd-8ba5-873f043bdd88"))
    }
    pub fn is_gantt_chart(&self) -> bool {
        holds(self.head(6), "3a6e63bf-16aa-42eb-b48c-2fff9670ad2f")
    }
}

/// The table's excluded standard commands (tableCommandSet).
#[derive(Default, Clone, Debug)]
pub struct TableSet {
    pub names: Vec<String>,
    pub list_only: Option<Vec<String>>,
    pub delete_ids: Vec<String>,
    pub output_ids: Vec<String>,
}

#[derive(Default)]
pub struct Ctx {
    pub opts: Opts,
    pub tree: Vec<B>,
    pub notes: Vec<String>,
    pub files: Vec<(String, Vec<u8>)>,
    pub attrs: Vec<Attr>,
    pub commands: HashMap<String, String>,
    pub items: HashMap<String, String>,
    pub excluded: HashMap<String, TableSet>,
    pub field_excluded: HashMap<String, Vec<String>>,
    pub item_data: HashMap<String, B>,
    pub item_tags: HashMap<String, &'static str>,
    pub item_cells: HashMap<String, Vec<B>>,
    pub context_menus: HashSet<String>,
    pub tooltips: HashSet<String>,
    pub main_attr: Option<usize>,
    pub main_type: Option<Vec<Option<String>>>,
    pub form83: bool,
    pub not_customizable: bool,
    pub form_excluded: Option<B>,
    pub next_companion_id: Option<i64>,
    pub row_action_panels: Option<Vec<(String, String)>>,
    /// a list's settings group the form no longer has: (item id, line) to name once its panel is known
    pub unresolved_list_groups: Vec<(String, usize)>,
    pub item_by_name: Option<HashMap<String, String>>,
    pub companion_names: Option<HashSet<String>>,
    pub next_companion_name: Option<u64>,
}
impl Ctx {
    pub fn note(&mut self, t: impl Into<String>) {
        let t = t.into();
        if !self.notes.contains(&t) {
            self.notes.push(t);
        }
    }
    pub fn attr(&self, id: &str) -> Option<&Attr> {
        self.attrs.iter().find(|a| a.id == id)
    }
    pub fn attr_index(&self, id: &str) -> Option<usize> {
        self.attrs.iter().position(|a| a.id == id)
    }
    /// The attributes in the order of `Object.keys` (numeric ids ascending).
    pub fn attrs_sorted(&self) -> Vec<&Attr> {
        let mut v: Vec<&Attr> = self.attrs.iter().collect();
        v.sort_by(|a, b| key_order(&a.id, &b.id));
        v
    }
    pub fn has_main_attr(&self) -> bool {
        self.attrs.iter().any(|a| a.is_main())
    }
}
/// The order of JS object keys: array indexes ascending first, then the rest as inserted.
pub fn key_order(a: &str, b: &str) -> std::cmp::Ordering {
    match (a.parse::<u32>(), b.parse::<u32>()) {
        (Ok(x), Ok(y)) if digits(a) && digits(b) => x.cmp(&y),
        (Ok(_), _) if digits(a) => std::cmp::Ordering::Less,
        (_, Ok(_)) if digits(b) => std::cmp::Ordering::Greater,
        _ => std::cmp::Ordering::Equal,
    }
}

/// The properties of a dynamic list: `"Key",{kind, value}` anywhere in its record, the first of each.
pub fn list_props(rec: &[B]) -> HashMap<String, B> {
    fn walk(a: &[B], out: &mut HashMap<String, B>) {
        for (i, x) in a.iter().enumerate() {
            if let B::L(l) = x {
                walk(l, out);
                continue;
            }
            if let (B::S(k), Some(v @ B::L(_))) = (x, a.get(i + 1)) {
                let ok = k.len() > 1
                    && k.as_bytes()[0].is_ascii_uppercase()
                    && k.bytes().all(|b| b.is_ascii_alphanumeric());
                if ok && !out.contains_key(k) {
                    out.insert(k.clone(), v.clone());
                }
            }
        }
    }
    let mut out = HashMap::new();
    walk(rec, &mut out);
    // 8.5 keeps an empty server state in every list: nothing to translate
    if out.get("ServerState").and_then(|v| list(Some(v))).and_then(|l| str_of(l.get(1))).is_some_and(server_state_is_empty) {
        out.remove("ServerState");
    }
    out
}

/// The server state of a dynamic list (41 C1, then chunks 9A n / 9B lo hi of its XML) holds no field.
pub fn server_state_is_empty(b64: &str) -> bool {
    server_state_text(b64).is_some_and(|text| text.contains("<UniversalListServerOnlyState") && text.trim_end().ends_with("/>") && !text.contains("<Field") && !text.contains("<Parameter"))
}

/// The XML of a dynamic list's server state.
pub fn server_state_text(b64: &str) -> Option<String> {
    use base64::Engine;
    let raw = base64::engine::general_purpose::STANDARD.decode(b64.chars().filter(|c| !c.is_whitespace()).collect::<String>()).ok()?;
    if raw.get(..2) != Some(&[0x41, 0xc1]) {
        return None;
    }
    let (mut i, mut body) = (2, Vec::new());
    while i < raw.len() {
        let (n, h) = match raw[i] {
            0x9a if i + 1 < raw.len() => (raw[i + 1] as usize, 2),
            0x9b if i + 2 < raw.len() => (raw[i + 1] as usize | (raw[i + 2] as usize) << 8, 3),
            _ => break,
        };
        body.extend_from_slice(raw.get(i + h..i + h + n).unwrap_or(&[]));
        i += h + n;
    }
    Some(String::from_utf8_lossy(&body).trim_start_matches('\u{feff}').to_string())
}
pub fn list_has_main_table(p: &HashMap<String, B>) -> bool {
    list(p.get("MainTable")).is_some_and(|mt| mt.len() >= 3 && js(&mt[2]) != NIL)
}

/// `"FieldsMapItemId<i>",{"N",n},"FieldsMapItemName<i>",{"S",name}` → the field table.
fn list_fields(rec: &[B]) -> Option<ListFields> {
    let mut ids: Vec<(String, String)> = Vec::new();
    let mut names: HashMap<String, String> = HashMap::new();
    let mut second: HashMap<String, String> = HashMap::new();
    let mut found = false;
    fn walk(a: &[B], ids: &mut Vec<(String, String)>, names: &mut HashMap<String, String>, second: &mut HashMap<String, String>, found: &mut bool) {
        for (i, x) in a.iter().enumerate() {
            if let B::L(l) = x {
                walk(l, ids, names, second, found);
                continue;
            }
            let (B::S(k), Some(B::L(next))) = (x, a.get(i + 1)) else { continue };
            let rest = k.strip_prefix("FieldsMapItem").or_else(|| k.strip_prefix("FiledsMapItem"));
            let Some(rest) = rest else { continue };
            let (kind, n) = if let Some(n) = rest.strip_prefix("Id") {
                ("Id", n)
            } else if let Some(n) = rest.strip_prefix("Name") {
                ("Name", n)
            } else if let Some(n) = rest.strip_prefix("SecondaryName") {
                ("SecondaryName", n)
            } else {
                continue;
            };
            if !digits(n) {
                continue;
            }
            let val = next.get(1);
            match kind {
                "Id" => ids.push((n.to_string(), js_opt(val))),
                "Name" => {
                    names.insert(n.to_string(), str_of(val).map(String::from).unwrap_or_else(|| js_opt(val)));
                }
                _ => {
                    if let Some(s) = str_of(val).filter(|s| !s.is_empty()) {
                        second.insert(n.to_string(), s.to_string());
                    }
                }
            }
            *found = true;
        }
    }
    walk(rec, &mut ids, &mut names, &mut second, &mut found);
    if !found {
        return None;
    }
    // Object.keys(ids) order: numeric index keys ascending
    ids.sort_by(|a, b| key_order(&a.0, &b.0));
    let mut out = ListFields::default();
    for (k, id) in &ids {
        if let Some(n) = names.get(k) {
            if let Some(e) = out.map.iter_mut().find(|(x, _)| x == id) {
                e.1 = n.clone();
            } else {
                out.map.push((id.clone(), n.clone()));
            }
        }
        if let Some(s) = second.get(k) {
            out.second.insert(id.clone(), s.clone());
        }
    }
    out.map.sort_by(|a, b| key_order(&a.0, &b.0));
    Some(out)
}

/// A query naming an object of the configuration: without it the data set is not known.
fn config_table(q: &str) -> bool {
    crate::re!(r"(?i)(?:^|[^A-Za-z0-9_\x{0400}-\x{04FF}.])(?:Справочник|Документ|Документы|ЖурналДокументов|Перечисление|ПланВидовХарактеристик|ПланСчетов|ПланВидовРасчета|РегистрСведений|РегистрНакопления|РегистрБухгалтерии|РегистрРасчета|БизнесПроцесс|Задача|ПланОбмена|Константа|Catalog|Document|DocumentJournal|Enum|ChartOfCharacteristicTypes|ChartOfAccounts|ChartOfCalculationTypes|InformationRegister|AccumulationRegister|AccountingRegister|CalculationRegister|BusinessProcess|Task|ExchangePlan|Constant)\.").is_match(q)
}

pub fn read_attributes(ctx: &mut Ctx) {
    let Some(a) = list(ctx.tree.get(3)).cloned() else { return };
    let n = num(a.get(1)).unwrap_or(0.0).max(0.0) as usize;
    for i in 0..n {
        let Some(r) = list(a.get(2 + i)) else { continue };
        let mut item = Attr {
            rec: r.clone(),
            id: js_opt(at_c(r, &[1, 0])),
            name: str_of(r.get(3)).unwrap_or("").to_string(),
            ..Default::default()
        };
        let nc = if digits(&js_opt(r.get(13))) { num(r.get(13)).unwrap_or(0.0) as usize } else { 0 };
        for c in 0..nc {
            let Some(col) = list(r.get(14 + c)) else { continue };
            let Some(cn) = str_of(col.get(3)) else { continue };
            item.columns.insert(js_opt(col.get(1)), cn.to_string());
            item.cols.push(B::L(col.clone()));
        }
        item.fields = list_fields(r);
        let lp = list_props(r);
        if item.fields.is_none() && lp.contains_key("ManualQuery") {
            item.fields = Some(ListFields::default());
        }
        if item.fields.is_some() {
            item.manual = is(at(lp.get("ManualQuery").unwrap_or(&B::T(String::new())), &[1]), "1");
            item.main_table = list_has_main_table(&lp);
            let main_id = lp.get("MainTable").and_then(|m| list(Some(m))).and_then(|m| m.get(2)).map(js).unwrap_or_default();
            let category = lp.get("MainTableCategory").and_then(|m| list(Some(m))).and_then(|m| m.get(1)).map(js).unwrap_or_default();
            // a list by its table reads a member renamed only in case by its present name
            if !item.manual && item.main_table && ctx.opts.hooks.is_some() && category == "1" {
                if let Some(f) = item.fields.as_mut() {
                    for (_, cur) in f.map.iter_mut() {
                        if let Some(fixed) = ctx.opts.table_field_case(&main_id, cur) {
                            if fixed != *cur && !ctx.opts.list_field_masked(&main_id, cur) {
                                *cur = fixed;
                            }
                        }
                    }
                }
            }
            let query = if item.manual { lp.get("QueryText").and_then(|q| str_of(at(q, &[1]))).map(String::from) } else { None };
            if lp.contains_key("ServerState") {
                ctx.note(format!("{}: состояние сервера динамического списка пока не разбирается", item.name));
            }
            if let (Some(q), true) = (query.as_deref().filter(|q| !q.is_empty()), ctx.opts.hooks.is_some()) {
                let projection = super::query::last_batch_query(&super::query::strings_and_comments(q));
                let limited = !(ctx.opts.compat > 0 && ctx.opts.compat < 80319) && super::query::query_has_outer_row_limit(&projection);
                let h = ctx.opts.hooks.clone().unwrap();
                let unavailable = limited || ctx.opts.ext != Some(true) && item.main_table
                    && super::query::query_list_unavailable_main(ctx.opts.ref_name(&main_id).as_deref(), &category, q);
                item.broken_query = unavailable || if ctx.opts.ext == Some(true) {
                    super::query::query_broken(&*h, q)
                } else {
                    super::query::query_has_incompatible_reference(&*h, q) || super::checkq::query_has_unavailable_table_or_field(&ctx.opts, q) || super::query::query_has_missing_dependency(&*h, q)
                };
                if !lp.contains_key("ServerState") {
                    item.avail = Some(super::query::query_fields(q));
                }
            } else if let Some(q) = query.as_deref().filter(|q| !q.is_empty()) {
                if config_table(q) {
                    item.avail = Some(HashSet::new());
                } else {
                    ctx.note(format!("{}: поля запроса динамического списка пока не разбираются", item.name));
                }
            }
            item.query_text = query;
        }
        ctx.attrs.push(item);
    }
    // after the attributes: the columns the form adds to tabular sections of the object
    let groups = if digits(&js_opt(a.get(2 + n))) { num(a.get(2 + n)).unwrap_or(0.0) as usize } else { 0 };
    for g in 0..groups {
        let Some(grp) = list(a.get(3 + n + g)) else { continue };
        let Some(path) = list(grp.get(1)) else { continue };
        let Some(own_id) = list(path.get(1)).map(|x| js_opt(x.first())) else { continue };
        let Some(oi) = ctx.attr_index(&own_id) else { continue };
        let pn = num(path.first()).unwrap_or(0.0) as usize;
        let key_head = added_key_of(&path[1..(pn + 1).min(path.len())]);
        let mut cols = Vec::new();
        let count = num(grp.get(2)).unwrap_or(0.0).max(0.0) as usize;
        for q in 0..count {
            let Some(ac) = list(grp.get(3 + q)) else { continue };
            let Some(cn) = str_of(ac.get(3)) else { continue };
            cols.push(B::L(ac.clone()));
            let key = format!("{key_head}/{}", js_opt(ac.get(1)));
            let own = &mut ctx.attrs[oi];
            own.added_names.insert(key.clone(), cn.to_string());
            own.added_records.insert(key.clone(), B::L(ac.clone()));
            if holds(&ac[..ac.len().min(13)], "4772b3b4-f4a3-49c0-a1a5-8cb5961511a3") {
                own.added_value_lists.insert(key);
            }
        }
        ctx.attrs[oi].added.push(Added { path: B::L(path.clone()), cols });
    }
}

/// JSON.stringify of path steps (the key of a column the form adds), row indexes left out.
pub fn added_key_of(steps: &[B]) -> String {
    let kept: Vec<B> = steps
        .iter()
        .filter(|s| !list(Some(s)).is_some_and(|l| l.len() == 2 && is(l.get(1), COLLECTION_ROW_SOURCE)))
        .cloned()
        .collect();
    json_of(&B::L(kept))
}
fn json_of(x: &B) -> String {
    match x {
        B::L(v) => format!("[{}]", v.iter().map(json_of).collect::<Vec<_>>().join(",")),
        B::S(s) => format!("{{\"s\":{}}}", serde_json::to_string(s).unwrap_or_default()),
        B::B64(s) => format!("{{\"b64\":{}}}", serde_json::to_string(s).unwrap_or_default()),
        B::T(s) => serde_json::to_string(s).unwrap_or_default(),
    }
}

/// The names of the types of a pattern as the export writes them (None for one it cannot name).
pub fn pattern_type_names(ctx: &Ctx, pattern: Option<&B>) -> Option<Vec<Option<String>>> {
    let p = list(pattern)?;
    if str_of(p.first()) != Some("Pattern") {
        return None;
    }
    Some(
        p[1..]
            .iter()
            .map(|t| {
                let l = t.items_or_empty();
                let k = str_of(l.first()).unwrap_or("");
                Some(match k {
                    "S" => "xs:string".into(),
                    "N" => "xs:decimal".into(),
                    "B" => "xs:boolean".into(),
                    "R" => "xs:base64Binary".into(),
                    "D" => "xs:dateTime".into(),
                    "L" => "v8:Null".into(),
                    "#" => {
                        let id = js_opt(l.get(1));
                        return ctx.opts.type_name(&id).or_else(|| crate::from_bin::types::platform("platform", &id.to_lowercase()));
                    }
                    _ => return None,
                })
            })
            .collect(),
    )
}

trait ItemsOrEmpty {
    fn items_or_empty(&self) -> &[B];
}
impl ItemsOrEmpty for B {
    fn items_or_empty(&self) -> &[B] {
        self.list().map_or(&[], |v| v.as_slice())
    }
}

/// `<Type>` (or `wrap` with its attributes) of a type pattern.
pub fn type_xml(ctx: &mut Ctx, w: &mut W, pattern: Option<&B>, wrap: &str, wrap_attrs: &str) {
    if str_of(list(pattern).and_then(|p| p.first())) != Some("Pattern") {
        ctx.note(format!("тип {}", ser_opt(pattern)));
        return;
    }
    let types = ctx.opts.types.clone();
    let name = move |id: &str| types.get(id).cloned();
    let hooks = ctx.opts.hooks.clone();
    let entry = move |id: &str| hooks.as_ref().and_then(|h| h.type_entry(id));
    let lines = crate::from_bin::types::type_lines_with(pattern, &name, &entry, w.d, "Type", ctx.opts.unresolved_type.as_deref());
    let Some(mut lines) = lines else {
        ctx.note(format!("тип {}", ser_opt(pattern)));
        return;
    };
    let n = lines.len();
    for (i, l) in lines.iter_mut().enumerate() {
        if i == 0 {
            *l = l.replacen("<Type/>", &format!("<{wrap}{wrap_attrs}/>"), 1).replacen("<Type>", &format!("<{wrap}{wrap_attrs}>"), 1);
        } else if i == n - 1 {
            *l = l.replacen("</Type>", &format!("</{wrap}>"), 1);
        }
    }
    w.lines.extend(lines);
}
