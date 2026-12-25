//! The state of one configuration or extension build (v8conv web/v8-cf-build.js `ctx`).
use crate::to_bin::values::OwnTypes;
use std::collections::HashMap;
use std::sync::Arc;

pub use crate::to_bin::files::Files;

pub struct Opts {
    /// "83", "85" or "854"
    pub format: String,
    /// an exact 8.3 release ("8.3.25" gives 25), for the records that release writes
    pub release: u32,
    /// the dump comes from an EDT project: form events by their ids, as EDT exports them (ST-33)
    pub events_by_id: bool,
}

/// An ordered map of names to ids: JS objects keep their insertion order.
#[derive(Default, Clone)]
pub struct Ids {
    pub map: HashMap<String, String>,
    pub order: Vec<String>,
}
impl Ids {
    pub fn get(&self, k: &str) -> Option<&String> {
        self.map.get(k)
    }
    pub fn has(&self, k: &str) -> bool {
        self.map.contains_key(k)
    }
    pub fn set(&mut self, k: &str, v: &str) {
        if !self.map.contains_key(k) {
            self.order.push(k.to_string());
        }
        self.map.insert(k.to_string(), v.to_string());
    }
}

/// The maps the first pass fills are shared (`Arc`) by the object threads: each thread's copy of the context
/// was 40 MB (ST-38b); they are written only in the first pass (`Arc::make_mut`).
#[derive(Clone)]
pub struct Ctx<'a> {
    pub fmt: String,
    pub profile: String,
    pub ext: bool,
    pub release: u32,
    /// form events by their ids (an EDT project's build)
    pub events_by_id: bool,
    pub files: &'a Files,
    pub streams: Vec<(String, Vec<u8>)>,
    /// Streams already deflated (ST-38b: the object threads compress what they build, so the raw bytes of
    /// the whole configuration are never held at once).
    pub packed: Vec<(String, Vec<u8>)>,
    pub notes: Vec<String>,
    /// full name -> id
    pub ids: Arc<Ids>,
    /// id -> full name (exportCtx.names)
    pub names: Arc<HashMap<String, String>>,
    /// type id -> generated type name (exportCtx.types)
    pub types: Arc<HashMap<String, String>>,
    pub own_types: Arc<OwnTypes>,
    pub ref_of: Arc<HashMap<String, String>>,
    pub ref_defined: Arc<HashMap<String, String>>,
    pub record_set_types: Arc<HashMap<String, String>>,
    pub master_dimensions: Arc<HashMap<String, Vec<String>>>,
    pub predefined_ids: Arc<HashMap<String, String>>,
    /// design-time references of forms: `Enum.X.EnumValue.Y` → (reference type, value)
    pub design_refs: Option<std::sync::Arc<HashMap<String, (String, String)>>>,
    /// the names every form resolves against, made at the first form
    pub form_shared: Option<std::sync::Arc<super::build::FormShared>>,
    pub import_extension_xml: bool,
    pub fresh_metadata_import: bool,
    pub fresh_extension_import: bool,
    pub version: String,
    pub config_compatibility: u32,
    pub row_number_compatibility: u32,
    pub declared_compatibility: u32,
    pub configuration_id: Option<String>,
    pub default_extension_language: Option<String>,
    /// the object being written: kind and full name (exportCtx.cur)
    pub cur_kind: String,
    pub cur_full: String,
    pub form_catalog_hierarchy: Option<HashMap<String, bool>>,
    pub form_document_posting: Option<HashMap<String, String>>,
    pub has_dynamic_list_server_state: bool,
    /// Help streams built at the end, when every name has its id: (stream, Ext/ folder).
    pub help_pending: Vec<(String, String)>,
    /// full name of a member (`Catalog.X.Form.Y`) -> id
    pub member_ids: HashMap<String, String>,
}

impl<'a> Ctx<'a> {
    /// The release whose record versions the skeletons follow: an 8.3 build's own, else 27.
    pub fn skeleton_release(&self) -> u32 {
        if self.fmt == "83" { self.release } else { 27 }
    }
    pub fn note(&mut self, s: impl Into<String>) {
        self.notes.push(s.into());
    }
    pub fn file_str(&self, path: &str) -> Option<String> {
        self.files.get(path).map(|d| d.text())
    }
    pub fn has_file(&self, path: &str) -> bool {
        self.files.contains_key(path)
    }
}
