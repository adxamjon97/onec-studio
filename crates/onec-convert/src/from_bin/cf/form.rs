//! A form of a configuration or an extension: its Form.xml by the form export with the configuration's
//! names (v8-cf-export.js formFiles, formOptions).
use super::conv::bag_code;
use super::ctx::{CommonAttr, Ctx, Map, Set};
use super::rec::Rec;
use super::unpack::{ext_version, File, Obj, Run};
use crate::from_bin::form::ctx::Hooks;
use crate::from_bin::{Val, BOM};
use crate::to_bin::brace::{parse, B};
use anyhow::{anyhow, Result};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::sync::Arc;

pub struct FormOut {
    pub files: Vec<(String, File)>,
    pub notes: Vec<String>,
}

const COMMON_ATTRIBUTE_TABLE: &str = r"^(?:Catalog|Document|ExchangePlan|ChartOfCharacteristicTypes|ChartOfAccounts|ChartOfCalculationTypes|InformationRegister|AccumulationRegister|AccountingRegister|CalculationRegister|BusinessProcess|Task)\.[^.]+$";

pub fn common_attribute_available(a: &CommonAttr, table: &str, allow_automatic: bool) -> bool {
    if a.separated && !a.simultaneous && !crate::re!(r"^ExchangePlan\.[^.]+$").is_match(table) {
        return false;
    }
    let used = a.objects.get(table).map(String::as_str);
    used == Some("1") || used != Some("2") && allow_automatic && a.automatic && crate::re!(COMMON_ATTRIBUTE_TABLE).is_match(table)
}

/// The configuration's names as the forms ask for them, once per export.
pub struct Shared {
    o_members: Arc<HashMap<String, String>>,
    o_types: Arc<HashMap<String, String>>,
    o_tabular: Arc<std::collections::HashSet<String>>,
    o_composers: Arc<std::collections::HashSet<String>>,
    ext: bool,
    names: Map,
    types: Map,
    ref_kinds: Map,
    record_set_types: Map,
    metadata_member_types: Map,
    predefined: Map,
    predefined_by: HashMap<String, Map>,
    ref_types: Map,
    no_std_commands: Set,
    based_on: HashMap<String, bool>,
    owners: HashMap<String, Vec<String>>,
    parent_names: Option<Map>,
    table_lacks: HashMap<String, Set>,
    external_object_tables: Set,
    common_attributes: BTreeMap<String, CommonAttr>,
    /// table full name → its members' names (TABLE_FIELDS)
    fields: HashMap<String, Set>,
    /// table full name → member name → its kind (Attribute, Dimension, Resource…)
    member_kinds: HashMap<String, HashMap<String, String>>,
    any_ib: bool,
    defined_refs: HashMap<String, Vec<String>>,
    /// register full name → its master dimensions in order
    master_dims: HashMap<String, Vec<String>>,
    script_variant: Option<String>,
    journal_documents: HashMap<String, Vec<String>>,
    constants_use_always: Vec<(String, String)>,
    constants_value_storage: std::collections::HashSet<String>,
    document_posting: HashMap<String, bool>,
    /// full names of the tabular sections (TABLE_SECTIONS)
    sections: Set,
    masked: Set,
    /// the tables a query can read: full name (lower case) → members (TABLE_MEMBERS)
    members: HashMap<String, Set>,
    enum_values: Set,
    untyped_members: Vec<String>,
    untyped_columns: Set,
    /// top-level objects in lower case (TOP_OBJECTS)
    top_objects: std::collections::HashSet<String>,
    /// predefined items, Kind.Object.Name in lower case (QUERY_PREDEFINED)
    predefined_values: std::collections::HashSet<String>,
    query_reference_members: HashMap<String, Vec<String>>,
    /// table.member in lower case → the member's name (TABLE_FIELDS_CI)
    field_case: HashMap<String, String>,
    duplicate_member_names: Vec<String>,
    recorder_position: Set,
    /// QUERY_FIELDS: the scopes of the tables a query reads, built once
    /// (one for all the threads that write the objects: built in each, it took ~100 MB a thread, ST-38)
    query_scopes: std::sync::OnceLock<HashMap<String, Arc<crate::from_bin::form::ctx::TableSchema>>>,
}
impl Shared {
    pub fn new(ctx: &Ctx) -> Shared {
        let mut fields: HashMap<String, Set> = HashMap::new();
        let mut member_kinds: HashMap<String, HashMap<String, String>> = HashMap::new();
        for n in ctx.names.values() {
            if let Some(m) = crate::re!(r"^(.+)\.(Attribute|Dimension|Resource|AddressingAttribute|AccountingFlag|ExtDimensionAccountingFlag)\.([^.]+)$").captures(n) {
                member_kinds.entry(m[1].to_string()).or_default().insert(m[3].to_string(), m[2].to_string());
            }
            if let Some(m) = crate::re!(r"^(.+)\.(Attribute|Dimension|Resource|AddressingAttribute|AccountingFlag|ExtDimensionAccountingFlag|Column|Field)\.([^.]+)$").captures(n) {
                if &m[2] != "Column" || crate::re!(r"^DocumentJournal\.[^.]+$").is_match(&m[1]) {
                    fields.entry(m[1].to_string()).or_default().insert(m[3].to_string());
                }
            }
        }
        let parent = |id: &str| ctx.ext && ctx.parent_names.as_ref().is_some_and(|p| p.contains_key(id));
        let mut members: HashMap<String, Set> = HashMap::new();
        let mut enum_values = Set::new();
        for (id, n) in &ctx.names {
            if parent(id) {
                continue;
            }
            if let Some(m) = crate::re!(r"^(.+)\.(?:Attribute|Dimension|Resource|AddressingAttribute|AccountingFlag|ExtDimensionAccountingFlag|TabularSection|Column)\.([^.]+)$").captures(n) {
                if m[1].split('.').count() == 2 {
                    members.entry(m[1].to_lowercase()).or_default().insert(m[2].to_lowercase());
                    continue;
                }
            }
            if n.split('.').count() == 2 {
                members.entry(n.to_lowercase()).or_default();
            }
            if crate::re!(r"^Enum\.[^.]+\.EnumValue\.[^.]+$").is_match(n) {
                enum_values.insert(n.to_lowercase());
            }
        }
        Shared {
            o_members: Arc::new(ctx.names.iter().map(|(k, n)| (k.clone(), n.rsplit('.').next().unwrap_or("").to_string())).collect()),
            o_types: Arc::new(ctx.types.iter().map(|(k, t)| (k.clone(), format!("cfg:{t}"))).collect()),
            o_tabular: Arc::new(ctx.names.iter().filter(|(_, n)| crate::re!(r"\.TabularSection\.[^.]+$").is_match(n)).map(|(k, _)| k.clone()).collect()),
            o_composers: Arc::new(ctx.composers.iter().cloned().collect()),
            ext: ctx.ext,
            names: ctx.names.clone(),
            types: ctx.types.clone(),
            ref_kinds: ctx.ref_kinds.clone(),
            record_set_types: ctx.record_set_types.clone(),
            metadata_member_types: ctx.metadata_member_types.clone(),
            predefined: ctx.predefined.clone(),
            predefined_by: ctx.predefined_by.clone(),
            ref_types: ctx.ref_types.clone(),
            no_std_commands: ctx.no_std_commands.clone(),
            based_on: ctx.based_on.clone(),
            owners: ctx.owners.clone(),
            parent_names: ctx.parent_names.clone(),
            table_lacks: ctx.table_lacks.clone(),
            external_object_tables: ctx.external_object_tables.clone(),
            common_attributes: ctx.common_attributes.clone(),
            fields,
            member_kinds,
            any_ib: ctx.any_ib,
            defined_refs: ctx.defined_refs.clone(),
            master_dims: {
                let mut m: HashMap<String, Vec<String>> = HashMap::new();
                for id in &ctx.masters_order {
                    if let Some(c) = ctx.names.get(id).and_then(|n| crate::re!(r"^(.+)\.Dimension\.(.+)$").captures(n)) {
                        m.entry(c[1].to_string()).or_default().push(c[2].to_string());
                    }
                }
                m
            },
            script_variant: ctx.script_variant.clone(),
            journal_documents: ctx.journal_documents.clone(),
            constants_use_always: ctx.constants_use_always.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
            constants_value_storage: ctx.constants_value_storage.iter().cloned().collect(),
            document_posting: ctx.cached_document_posting.clone(),
            sections: ctx.names.values().filter(|n| crate::re!(r"\.TabularSection\.[^.]+$").is_match(n)).cloned().collect(),
            masked: if ctx.ext { Set::new() } else { ctx.masked_list_fields.iter().cloned().collect() },
            members,
            enum_values,
            untyped_members: ctx.untyped_members.iter().filter_map(|k| ctx.names.get(k)).map(|n| n.to_lowercase()).collect(),
            untyped_columns: ctx.untyped_columns.iter().filter_map(|k| ctx.names.get(k)).map(|n| n.to_lowercase()).collect(),
            top_objects: ctx.names.values().filter(|n| crate::re!(r"^\w+\.[^.]+$").is_match(n)).map(|n| n.to_lowercase()).collect(),
            predefined_values: ctx.predefined_by.values().flat_map(|m| m.values()).map(|n| n.to_lowercase()).collect(),
            query_reference_members: ctx.query_reference_members.clone(),
            recorder_position: ctx.recorder_position.clone(),
            duplicate_member_names: ctx.duplicate_member_names.iter().map(|(n, _)| n.clone()).collect(),
            query_scopes: std::sync::OnceLock::new(),
            field_case: ctx.names.values().filter_map(|n| crate::re!(r"^(.+)\.(?:Attribute|Dimension|Resource|Field)\.([^.]+)$").captures(n))
                .map(|m| (format!("{}.{}", &m[1], &m[2]).to_lowercase(), m[2].to_string())).collect(),
        }
    }
}

fn kind_of_name(full: &str) -> String {
    full.split('.').enumerate().filter(|(i, _)| i % 2 == 0).map(|x| x.1).collect::<Vec<_>>().join(".")
}
fn js(b: &B) -> String {
    super::rec::js_str(b)
}

struct CfHooks {
    s: Arc<Shared>,
    owner_kind: String,
    owner_id: Option<String>,
}
impl CfHooks {
    fn ref_kind(&self, id: &str) -> Option<String> {
        if let Some(k) = self.s.ref_kinds.get(id) {
            return Some(k.clone());
        }
        let t = self.s.record_set_types.get(id)?;
        crate::re!(r"^cfg:(\w+)RecordSet\.").captures(t).map(|c| c[1].to_string())
    }
    fn is_tabular(&self, q: Option<&B>) -> bool {
        q.and_then(|q| q.list()).is_some_and(|q| {
            q.len() == 2 && js(&q[0]) == "0" && crate::re!(r"\.TabularSection\.[^.]+$").is_match(self.s.names.get(&js(&q[1])).map(String::as_str).unwrap_or(""))
        })
    }
}
impl crate::from_bin::form::query::Tables for CfHooks {
    fn table_members(&self, full: &str) -> Option<Set> {
        self.s.members.get(&full.to_lowercase()).cloned()
    }
    fn enum_value_exists(&self, en: &str, value: &str) -> bool {
        self.s.enum_values.contains(&format!("Enum.{en}.EnumValue.{value}").to_lowercase())
    }
    fn member_untyped(&self, table: &str, name: &str) -> bool {
        if !table.starts_with("DocumentJournal.") {
            let low = format!("{}.", table.to_lowercase());
            let nm = name.to_lowercase();
            return self.s.untyped_members.iter().any(|n| {
                n.starts_with(&low) && crate::re!(r"^(?:attribute|dimension|resource)\.[^.]+$").is_match(&n[low.len()..]) && n.rsplit('.').next() == Some(nm.as_str())
            });
        }
        self.s.untyped_columns.contains(&format!("{table}.Column.{name}").to_lowercase())
    }
}
impl Hooks for CfHooks {
    fn member(&self, p: &[B], prev: Option<&B>) -> Option<String> {
        if p.len() == 1 {
            let c = js(&p[0]);
            if self.is_tabular(prev) {
                return (c == "-2").then(|| "LineNumber".into());
            }
            if !crate::re!(r"^-\d+$").is_match(&c) {
                return None;
            }
            let code = format!("{{{c}}}");
            if let Some(pv) = prev.and_then(|x| x.list()).filter(|l| l.len() == 2 && js(&l[0]) == "0") {
                let pid = js(&pv[1]);
                if let Some(rk) = self.ref_kind(&pid) {
                    if crate::to_bin::cf::data::r(&["bag", "codes", &rk]).is_object() {
                        return bag_code(&rk, &code);
                    }
                }
                let n = self.s.names.get(&pid).map(String::as_str).unwrap_or("");
                if let Some(m) = crate::re!(r"^(\w+Register)\.[^.]+$").captures(n) {
                    if crate::to_bin::cf::data::r(&["bag", "codes", &m[1]]).is_object() {
                        return bag_code(&m[1], &code);
                    }
                }
                return (c == "-2").then(|| "LineNumber".into());
            }
            return bag_code(&self.owner_kind, &code).or_else(|| (c == "-2" && bag_code(&self.owner_kind, "{-2}").is_none()).then(|| "LineNumber".into()));
        }
        if p.first().map(js).as_deref() != Some("0") {
            return None;
        }
        let n = self.s.names.get(&js(p.get(1)?))?;
        Some(n.rsplit('.').next().unwrap_or("").to_string())
    }
    fn ref_name(&self, id: &str) -> Option<String> {
        self.s.predefined.get(id).or_else(|| self.s.names.get(id)).cloned()
    }
    fn ref_name_typed(&self, id: &str, type_id: &str) -> Option<String> {
        if let Some(owners) = self.s.predefined_by.get(id).filter(|_| !type_id.is_empty()) {
            let owner = self.s.names.get(type_id).cloned().or_else(|| self.s.types.get(type_id).filter(|t| t.contains("Ref.")).map(|t| t.replacen("Ref.", ".", 1)));
            return self.s.names.get(id).cloned().or_else(|| owner.and_then(|o| owners.get(&o).cloned()));
        }
        self.ref_name(id)
    }
    fn dimension_of(&self, register_id: &str) -> Option<String> {
        let reg = self.s.names.get(register_id)?;
        let obj = self.s.names.get(self.owner_id.as_ref()?)?;
        let want = crate::re!(r"^(\w+)\.").replace(obj, "${1}Ref.").to_string();
        let pre = format!("{reg}.Dimension.");
        let mut hits: Vec<&String> = self.s.ref_types.iter().filter(|(id, t)| **t == want && self.s.names.get(*id).is_some_and(|n| n.starts_with(&pre))).map(|(id, _)| self.s.names.get(id).unwrap()).collect();
        hits.sort();
        hits.first().map(|n| n[pre.len()..].to_string())
    }
    fn has_std_commands(&self, id: &str) -> bool {
        !self.s.no_std_commands.contains(id)
    }
    fn has_based_on(&self, id: &str) -> Option<bool> {
        self.s.based_on.get(id).copied()
    }
    fn owners_of(&self, id: &str) -> Option<Vec<String>> {
        self.s.owners.get(id).cloned()
    }
    fn local_ref_name(&self, id: &str) -> Option<String> {
        if self.s.parent_names.as_ref().is_some_and(|p| p.contains_key(id)) {
            return None;
        }
        self.s.names.get(id).cloned()
    }
    fn member_of_type(&self, type_id: &str, code: &str) -> Option<Result<String, ()>> {
        let tn = self.s.types.get(type_id).map(String::as_str).unwrap_or("");
        if code == "-60001" && crate::re!(r"^(?:Information|Accounting)RegisterRecordSet\.").is_match(tn) {
            return Some(Ok("Filter".into()));
        }
        if code == "-8" && tn.starts_with("DocumentObject.") {
            return Some(Ok("RegisterRecords".into()));
        }
        let of = |t: &str| -> Option<Result<String, ()>> {
            let m = crate::re!(r"^(\w+?)(?:Ref|Object|RecordSet|RecordManager)\.(.+)$").captures(t)?;
            let member = bag_code(&m[1], &format!("{{{code}}}"))?;
            let check = &m[1] == "Catalog" || member == "Period" && t.starts_with("InformationRegisterRecordManager.");
            if check && self.s.table_lacks.get(&format!("{}.{}", &m[1], &m[2])).is_some_and(|l| l.contains(&member)) {
                return Some(Err(()));
            }
            Some(Ok(member))
        };
        if tn.starts_with("DefinedType.") {
            for d in self.s.defined_refs.get(tn).map(Vec::as_slice).unwrap_or(&[]) {
                if let Some(r) = of(d) {
                    return Some(r);
                }
            }
            return None;
        }
        of(tn)
    }
    fn master_dimension(&self, register_id: &str, k: usize) -> Option<String> {
        let reg = self.s.names.get(register_id)?;
        self.s.master_dims.get(reg).and_then(|v| v.get(k)).cloned()
    }
    fn script_variant(&self) -> Option<String> {
        self.s.script_variant.clone()
    }
    fn constants_use_always(&self, v85: bool) -> Option<Vec<String>> {
        Some(
            self.s
                .constants_use_always
                .iter()
                .filter(|(_, v)| v85 || v != "storage")
                .map(|(id, _)| self.s.names.get(id).map(|n| n.strip_prefix("Constant.").unwrap_or(n).to_string()).unwrap_or_default())
                .filter(|n| !n.is_empty())
                .collect(),
        )
    }
    fn constant_value_is_storage(&self, id: &str) -> bool {
        self.s.constants_value_storage.contains(id)
    }
    fn journal_cannot_post(&self, id: &str) -> bool {
        self.s.journal_documents.get(id).is_some_and(|docs| {
            docs.iter().all(|d| self.s.names.get(d).and_then(|n| self.s.document_posting.get(n)) == Some(&false))
        })
    }
    fn document_can_post(&self, ty: &str) -> Option<bool> {
        let name = ty.strip_prefix("cfg:DocumentObject.")?;
        self.s.document_posting.get(&format!("Document.{name}")).copied()
    }
    fn type_entry(&self, id: &str) -> Option<(String, String)> {
        if id == super::conv::ANY_REF {
            return Some(("v8:TypeSet".into(), if self.s.any_ib { "cfg:AnyIBRef" } else { "cfg:AnyRef" }.into()));
        }
        None
    }
    fn metadata_member_type(&self, id: &str) -> Option<String> {
        self.s.metadata_member_types.get(id).cloned()
    }
    fn member_kind(&self, table: &str, field: &str) -> Option<String> {
        let full = self.s.names.get(table).map(String::as_str).unwrap_or(table);
        self.s.member_kinds.get(full).and_then(|m| m.get(field)).cloned()
    }
    fn table_has_section(&self, table: &str, name: &str) -> bool {
        let full = self.s.names.get(table).map(String::as_str).unwrap_or(table);
        !full.is_empty() && self.s.sections.contains(&format!("{full}.TabularSection.{name}"))
    }
    fn query_table_fields(&self, table: &str, source_class: Option<&str>) -> Option<Arc<crate::from_bin::form::ctx::TableSchema>> {
        use crate::from_bin::form::ctx::TableSchema;
        if self.s.ext {
            return None;
        }
        let tables = self.s.query_scopes.get_or_init(|| {
            let mut tables: HashMap<String, TableSchema> = HashMap::new();
            let mut names: Vec<&String> = self.s.names.values().collect();
            names.extend(self.s.duplicate_member_names.iter());
            let scope_re = crate::re!(r"^(?:Catalog|Document|DocumentJournal|ExchangePlan|InformationRegister|AccumulationRegister|ChartOfCharacteristicTypes)\.[^.]+(?:\.TabularSection\.[^.]+)?$");
            for n in &names {
                if scope_re.is_match(n) {
                    let mut sc = TableSchema { name: n.to_string(), ..Default::default() };
                    if n.contains(".TabularSection.") {
                        sc.list_columns = Some(["ref".to_string(), "linenumber".to_string()].into_iter().collect());
                    }
                    tables.insert(n.replacen(".TabularSection.", ".", 1).to_lowercase(), sc);
                }
            }
            let member_re = crate::re!(r"^(.+)\.(Attribute|Dimension|Resource|TabularSection|Column)\.([^.]+)$");
            for n in &names {
                let Some(m) = member_re.captures(n) else { continue };
                let owner = m[1].replacen(".TabularSection.", ".", 1).to_lowercase();
                let key = m[3].to_lowercase();
                let targets = self.s.query_reference_members.get(&format!("{}.{}", &m[1], &m[3]).to_lowercase()).cloned();
                let types: Option<Vec<String>> = targets.filter(|t| !t.is_empty()).and_then(|t| {
                    t.iter().map(|x| tables.get(x).map(|sc| format!("cfg:{}", sc.name.replacen('.', "Ref.", 1)))).collect()
                });
                let Some(sc) = tables.get_mut(&owner) else { continue };
                sc.fields.insert(key.clone(), m[3].to_string());
                if &m[2] == "Attribute" || &m[2] == "Column" {
                    if let Some(lc) = sc.list_columns.as_mut() {
                        lc.insert(key.clone());
                    }
                }
                if sc.name.starts_with("AccumulationRegister.") && (&m[2] == "Dimension" || &m[2] == "Resource") {
                    sc.balance_members.push((m[2].to_string(), m[3].to_string()));
                }
                if &m[2] == "TabularSection" {
                    sc.tabular.insert(key.clone(), vec![n.replacen(".TabularSection.", ".", 1)]);
                }
                if let Some(t) = types {
                    sc.types.insert(key, t);
                }
            }
            for (id, docs) in &self.s.journal_documents {
                let Some(jn) = self.s.names.get(id) else { continue };
                let dn: Vec<Option<&String>> = docs.iter().map(|d| self.s.names.get(d)).collect();
                if !dn.iter().all(|n| n.is_some_and(|n| crate::re!(r"^Document\.[^.]+$").is_match(n))) {
                    continue;
                }
                let types: Vec<String> = dn.iter().map(|n| format!("cfg:DocumentRef.{}", &n.unwrap()["Document.".len()..])).collect();
                if let Some(sc) = tables.get_mut(&jn.to_lowercase()) {
                    for k in ["ref", "ссылка"] {
                        sc.types.entry(k.to_string()).or_insert_with(|| types.clone());
                    }
                }
            }
            // the standard fields of each scope
            let std_names: Vec<(String, String)> = crate::to_bin::form::data::t("STD_FIELD_NAMES").as_object().map(|m| m.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string())).collect()).unwrap_or_default();
            for sc in tables.values_mut() {
                let kind = sc.name.split('.').next().unwrap_or("").to_string();
                let standard_names: Vec<String> = crate::to_bin::cf::data::r(&["bag", "codes", &kind]).as_object().map(|m| m.values().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default();
                let register = kind == "InformationRegister" || kind == "AccumulationRegister";
                let characteristic = kind == "ChartOfCharacteristicTypes";
                let lacks = if kind == "Catalog" || register || characteristic { self.s.table_lacks.get(&sc.name) } else { None };
                let add = |name: &str, sc: &mut TableSchema| {
                    let canonical = std_names.iter().find(|(ru, _)| ru == name).map(|(_, en)| en.clone()).unwrap_or(name.to_string());
                    let version = characteristic && (name == "DataVersion" || name == "ВерсияДанных");
                    if ((register || characteristic) && !version && !standard_names.contains(&canonical)) || lacks.is_some_and(|l| l.contains(&canonical)) {
                        return;
                    }
                    sc.fields.entry(name.to_lowercase()).or_insert_with(|| name.to_string());
                };
                for (ru, en) in &std_names {
                    add(ru, sc);
                    add(en, sc);
                }
                for n in &standard_names {
                    add(n, sc);
                }
                for n in crate::from_bin::form::qstd::query_standard_field_names(&kind) {
                    add(n, sc);
                }
                for (name, a) in &self.s.common_attributes {
                    if common_attribute_available(a, &sc.name, true) {
                        sc.fields.insert(name.to_lowercase(), name.clone());
                    }
                }
                if let Some(c) = crate::re!(r"^(Catalog|Document|ChartOfCharacteristicTypes)\.([^.]+)(\.TabularSection\.[^.]+)?$").captures(&sc.name.clone()) {
                    let ty = vec![format!("cfg:{}Ref.{}", &c[1], &c[2])];
                    for k in ["ref", "ссылка"] {
                        sc.types.entry(k.to_string()).or_insert_with(|| ty.clone());
                    }
                    if kind == "Catalog" && c.get(3).is_none() && !lacks.is_some_and(|l| l.contains("Parent")) {
                        for k in ["parent", "родитель"] {
                            sc.types.entry(k.to_string()).or_insert_with(|| ty.clone());
                        }
                    }
                }
            }
            tables.into_iter().map(|(k, v)| (k, Arc::new(v))).collect()
        });
        let key = table.to_lowercase();
        if let Some(v) = crate::re!(r"^(accumulationregister\.[^.]+)\.(balance|balanceandturnovers|turnovers|остатки|остаткииобороты|обороты)$").captures(&key) {
            let reg = tables.get(&v[1])?;
            let vname = &v[2];
            let turnovers = vname == "turnovers" || vname == "обороты";
            let russian = vname.chars().next().is_some_and(|c| ('а'..='я').contains(&c));
            if source_class.is_some_and(|sc| russian != (sc.to_lowercase() == "регистрнакопления"))
                || (!turnovers && self.s.table_lacks.get(&reg.name).is_some_and(|l| l.contains("RecordType")))
            {
                return Some(Arc::new(TableSchema { unavailable: true, ..Default::default() }));
            }
            if vname != "balance" && vname != "остатки" {
                return None;
            }
            let mut sc = TableSchema { name: reg.name.clone(), ..Default::default() };
            for (kind, name) in &reg.balance_members {
                if kind == "Dimension" {
                    let d = name.to_lowercase();
                    sc.fields.insert(d.clone(), name.clone());
                    if let Some(t) = reg.types.get(&d) {
                        sc.types.insert(d, t.clone());
                    }
                } else {
                    sc.fields.insert(format!("{name}Balance").to_lowercase(), format!("{name}Balance"));
                    sc.fields.insert(format!("{name}Остаток").to_lowercase(), format!("{name}Остаток"));
                }
            }
            return Some(Arc::new(sc));
        }
        let slice = crate::re!(r"^(informationregister\.[^.]+)\.(?:slicefirst|slicelast|срезпервых|срезпоследних)$").captures(&key);
        let sc = tables.get(slice.as_ref().map_or(key.as_str(), |s| s.get(1).unwrap().as_str()))?;
        if slice.is_some() && self.s.table_lacks.get(&sc.name).is_some_and(|l| l.contains("Period")) {
            return Some(Arc::new(TableSchema { unavailable: true, ..Default::default() }));
        }
        if slice.is_none() && (sc.name.starts_with("AccumulationRegister.") || self.s.recorder_position.contains(&sc.name)) {
            // the physical table: its point in time too
            let mut p = (**sc).clone();
            for n in ["PointInTime", "МоментВремени"] {
                p.fields.entry(n.to_lowercase()).or_insert_with(|| n.to_string());
            }
            return Some(Arc::new(p));
        }
        Some(sc.clone())
    }
    fn object_exists(&self, full: &str) -> Option<bool> {
        Some(self.s.top_objects.contains(&full.to_lowercase()))
    }
    fn predefined_value_exists(&self, kind: &str, object: &str, item: &str) -> Option<bool> {
        if !crate::to_bin::cf::data::r(&["predef", kind]).is_object() {
            return None;
        }
        Some(self.s.predefined_values.contains(&format!("{kind}.{object}.{item}").to_lowercase()))
    }
    fn query_reference_targets(&self, table: &str, field: &str) -> Option<Vec<String>> {
        if crate::re!(r"(?i)^(?:Ref|Ссылка)$").is_match(field) && crate::re!(r"^(?:Catalog|Document|Enum|ExchangePlan|Task|BusinessProcess|ChartOf\w+)\.").is_match(table) {
            return Some(vec![table.to_lowercase()]);
        }
        self.s.query_reference_members.get(&format!("{table}.{field}").to_lowercase()).cloned()
    }
    fn table_field_case(&self, table: &str, field: &str) -> Option<String> {
        let full = self.s.names.get(table).map(String::as_str).unwrap_or(table);
        if full.is_empty() {
            return None;
        }
        self.s.field_case.get(&format!("{full}.{field}").to_lowercase()).filter(|h| *h != field).cloned()
    }
    fn list_field_masked(&self, table: &str, field: &str) -> bool {
        let full = self.s.names.get(table).map(String::as_str).unwrap_or(table);
        !full.is_empty() && self.s.masked.contains(&format!("{full}.{field}").to_lowercase())
    }
    fn table_has_field(&self, table: &str, field: &str) -> bool {
        let full = self.s.names.get(table).map(String::as_str).unwrap_or(table);
        if full.is_empty() {
            return false;
        }
        if self.s.fields.get(full).is_some_and(|f| f.contains(field)) || field == "Ref" && self.s.external_object_tables.contains(full) {
            return true;
        }
        if let Some(c) = self.s.common_attributes.get(field) {
            if common_attribute_available(c, full, !self.s.ext) {
                return true;
            }
        }
        if self.s.table_lacks.get(full).is_some_and(|l| l.contains(field)) {
            return false;
        }
        crate::to_bin::cf::data::r(&["bag", "codes", &kind_of_name(full).replace('.', "/")])
            .as_object()
            .is_some_and(|m| m.values().any(|v| v.as_str() == Some(field)))
    }
}

pub fn form_files(run: &mut Run, o: &Obj, _id: &str, rec: &Rec, text: &str) -> Result<FormOut> {
    if run.form_shared.is_none() {
        run.form_shared = Some(Arc::new(Shared::new(&run.ctx)));
    }
    let ctx = &run.ctx;
    let sh = run.form_shared.clone().unwrap();
    let v = parse(text).map_err(|e| anyhow!("{e}"))?;
    let mut files = Vec::new();
    let mut notes = Vec::new();
    let module = v.items().iter().skip(1).find(|b| b.is_s()).map(|m| m.s().to_string());
    let kind = o.kind.clone().unwrap_or_default();
    let _plain = !ctx.ext || super::rec::tok(rec.nb.get(5)).or(o.belong.as_deref()) == Some("0");
    let opts = crate::from_bin::form::ctx::Opts {
        v85: ctx.fmt == "85",
        version: ext_version(ctx).to_string(),
        option_ids: true,
        members: sh.o_members.clone(),
        types: sh.o_types.clone(),
        tabular: sh.o_tabular.clone(),
        composers: sh.o_composers.clone(),
        no_dcssch: ctx.compat.is_some_and(|c| c > 0 && c < 80319),
        ext: Some(ctx.ext),
        compat: ctx.compat.unwrap_or(0),
        adopted: ctx.ext && super::rec::tok(rec.nb.get(5)).or(o.belong.as_deref()) == Some("1"),
        hooks: Some(Rc::new(CfHooks { s: run.form_shared.clone().unwrap(), owner_id: (kind != "CommonForm").then(|| o.id.clone()), owner_kind: kind })),
        ..Default::default()
    };
    // a borrowed form keeps the base configuration's form after its own (a second `{4,{…}}` tree, after the flag 1):
    // exported as <BaseForm> at the end of the form, the way the platform writes it
    let base_tree = v.items().iter().skip(2).find_map(|b| b.list().filter(|l| l.first().and_then(B::token) == Some("4") && l.get(1).is_some_and(|x| x.list().is_some())));
    let base_xml = base_tree.map(|t| crate::from_bin::form::form_xml(t.to_vec(), crate::from_bin::form::ctx::Opts { adopted: false, base_form: true, ..opts.clone() }));
    let mut fx = crate::from_bin::form::form_xml(v.items().to_vec(), opts);
    if let Some(bx) = base_xml {
        match base_form_block(&bx.text) {
            Some(block) => match fx.text.rfind("</Form>") {
                Some(end) => fx.text.insert_str(end, &block),
                None => notes.push("заимствованная форма: нет конца формы для исходной формы (BaseForm)".to_string()),
            },
            None => notes.push("заимствованная форма: исходная форма конфигурации (BaseForm) не разобрана".to_string()),
        }
        notes.extend(bx.notes.into_iter().map(|n| format!("BaseForm: {n}")));
    }
    let xml = crate::re!(r"<xr:Ref>0:([0-9a-f-]{36})</xr:Ref>").replace_all(&fx.text, |c: &regex::Captures| match ctx.names.get(&c[1]) {
        Some(n) if n.starts_with("CommonPicture.") => format!("<xr:Ref>{n}</xr:Ref>"),
        _ => c[0].to_string(),
    });
    files.push(("Form.xml".to_string(), File::Text(xml.into_owned())));
    if let Some(m) = module.filter(|m| !m.is_empty()) {
        files.push(("Form/Module.bsl".to_string(), File::Text(format!("{BOM}{m}"))));
    }
    for (p, d) in fx.files {
        files.push((format!("Form/{p}"), File::Bin(d)));
    }
    notes.extend(fx.notes);
    Ok(FormOut { files, notes })
}

/// The base form's own export as the lines of <BaseForm version="…">: its body one tab deeper.
fn base_form_block(text: &str) -> Option<String> {
    let start = text.find("<Form ")?;
    let head_end = start + text[start..].find(">\r\n")? + 3;
    let version = crate::re!(r#"version="([^"]+)""#).captures(&text[start..head_end]).map(|c| c[1].to_string());
    let end = text.rfind("</Form>")?;
    let body = &text[head_end..end];
    let mut out = match version {
        Some(v) => format!("\t<BaseForm version=\"{v}\">\r\n"),
        None => "\t<BaseForm>\r\n".to_string(),
    };
    // the continuation of a multi-line text stays as it is
    for line in body.split_inclusive("\r\n") {
        if line.starts_with('\t') || line.starts_with('<') {
            out.push('\t');
        }
        out.push_str(line);
    }
    out.push_str("\t</BaseForm>\r\n");
    Some(out)
}
