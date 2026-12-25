//! What the dump of a configuration knows while it writes (the JS ctx of unpackConfiguration).
use std::collections::{BTreeMap, HashMap, HashSet};

pub type Map = HashMap<String, String>;
pub type Set = HashSet<String>;

/// The object whose descriptor is being written: standard attributes and own paths are named by it.
#[derive(Clone, Default)]
pub struct Cur {
    pub kind: String,
    pub full: String,
}

/// A common attribute as the objects use it (indexCommonAttribute).
#[derive(Clone, Default)]
pub struct CommonAttr {
    pub objects: BTreeMap<String, String>,
    pub automatic: bool,
    pub separated: bool,
    pub simultaneous: bool,
}

#[derive(Clone, Default)]
pub struct Ctx {
    /// lower-cased top object names (`kind.name`), built once on demand
    pub tops: std::cell::OnceCell<std::collections::HashSet<String>>,
    pub fmt: String,
    pub profile: String,
    pub ext: bool,
    pub with_parent: bool,
    /// object/member id → full name
    pub names: Map,
    /// type id → generated type name (CatalogRef.X)
    pub types: Map,
    pub parent_names: Option<Map>,
    pub parent_types: Option<Map>,
    pub any_ib: bool,
    pub html82: bool,
    /// the streams of the file
    pub streams: Set,
    pub root_id: String,
    pub config_name: String,
    pub config_properties_id: String,
    pub script_variant: Option<String>,
    pub main_compatibility_mode: Option<u32>,
    pub compat: Option<u32>,
    pub parent_compatibility_mode: Option<u32>,
    pub predefined: Map,
    /// predefined item id → owner full name → name
    pub predefined_by: HashMap<String, Map>,
    pub me: Option<String>,
    pub cur: Option<Cur>,
    pub own_type: std::cell::Cell<bool>,
    pub string_sets: Set,
    pub style_item_order: HashMap<String, usize>,
    pub table_lacks: HashMap<String, Set>,
    pub periodic: HashMap<String, bool>,
    pub recorder_only: Set,
    pub recorder_position: Set,
    pub no_std_commands: Set,
    pub no_processor_open_command: Set,
    pub own_hierarchical: Set,
    pub cached_document_posting: HashMap<String, bool>,
    pub journal_documents: HashMap<String, Vec<String>>,
    pub constants_use_always: Map,
    pub constants_value_storage: Set,
    pub based_on: HashMap<String, bool>,
    pub owners: HashMap<String, Vec<String>>,
    pub common_attributes: BTreeMap<String, CommonAttr>,
    pub ref_kinds: Map,
    pub ref_types: Map,
    pub masked_list_fields: Set,
    pub record_set_types: Map,
    pub metadata_member_types: Map,
    pub composers: Set,
    pub masters: Set,
    /// the master dimensions in the order they were read
    pub masters_order: Vec<String>,
    pub untyped_columns: Set,
    pub untyped_members: Set,
    pub defined_refs: HashMap<String, Vec<String>>,
    pub query_reference_members: HashMap<String, Vec<String>>,
    /// (earlier name, id) of members whose ids repeat
    pub duplicate_member_names: Vec<(String, String)>,
    pub external_object_tables: Set,
    pub shadowed_design_reference_ids: Set,
    pub task_addressing: HashMap<String, Vec<String>>,
    pub platform_language: Option<String>,
    pub notes: Vec<String>,
}

impl Ctx {
    pub fn name(&self, id: &str) -> Option<&str> {
        self.names.get(id).map(String::as_str)
    }
    /// nameOr: the name, else the id.
    pub fn name_or<'a>(&'a self, id: &'a str) -> &'a str {
        self.name(id).unwrap_or(id)
    }
    pub fn has(&self, stream: &str) -> bool {
        self.streams.contains(stream)
    }
    pub fn v85(&self) -> bool {
        self.fmt == "85"
    }
}
