//! What the build of one form knows about it: the ids of its names, the options of the build.
use crate::to_bin::brace::B;
use crate::tree::parse::Element;
use std::collections::{HashMap, HashSet};

/// Resolves a type pattern (the object's `pattern`).
pub type PatternFn<'a> = dyn Fn(&Element, &mut dyn FnMut(String)) -> B + 'a;
/// Id члена объекта по имени: (имя, родитель, цепочка до него, тип корня) -> `0, id` или ячейка целиком.
pub type MemberFn<'a> = dyn Fn(&str, Option<&str>, &[String], Option<&str>) -> Option<B> + 'a;
/// Тип набора записей по шагу пути ({0, id}) и признаку «движения документа».
pub type RecordSetFn<'a> = dyn Fn(&B, bool) -> Option<String> + 'a;
/// Код стандартного реквизита по имени и типу корня.
pub type StdCodeFn<'a> = dyn Fn(&str, Option<&str>) -> Option<String> + 'a;
/// Ссылка времени конфигурирования -> (тип, значение).
pub type DesignRefFn<'a> = dyn Fn(&str) -> Option<(String, String)> + 'a;
/// A file of the form by its path relative to the form's folder.
pub type FileFn<'a> = dyn Fn(&str) -> Option<Vec<u8>> + 'a;
/// The type id of a tabular section by its name.
pub type TableTypeFn<'a> = dyn Fn(&str) -> Option<String> + 'a;

/// Id по имени.
pub type NameFn<'a> = dyn Fn(&str) -> Option<String> + 'a;
/// Ячейка по имени.
pub type CellFn<'a> = dyn Fn(&str) -> Option<B> + 'a;

/// The options of a form build.
pub struct Opts<'a> {
    /// "83" or "85"
    pub format: String,
    pub v854: bool,
    /// the compatibility mode as 80327 etc. (0: unknown)
    pub compat: i64,
    pub module: String,
    pub object_name: String,
    pub object_id: String,
    pub pattern: Option<Box<PatternFn<'a>>>,
    pub table_type: Option<Box<TableTypeFn<'a>>>,
    pub member_id: Option<Box<MemberFn<'a>>>,
    pub file: Option<Box<FileFn<'a>>>,
    /// id элемента стиля, цвета палитры, общей картинки, объекта метаданных (`Role.Имя`) по имени
    pub style_id: Option<Box<NameFn<'a>>>,
    pub palette_id: Option<Box<NameFn<'a>>>,
    pub picture_id: Option<Box<NameFn<'a>>>,
    pub ref_id: Option<Box<NameFn<'a>>>,
    pub metadata_member_type: Option<Box<NameFn<'a>>>,
    pub record_set_type: Option<Box<RecordSetFn<'a>>>,
    pub standard_code: Option<Box<StdCodeFn<'a>>>,
    pub design_ref: Option<Box<DesignRefFn<'a>>>,
    /// реквизиты основной формы (заимствованная форма расширения): имя -> id, id -> тип, тип -> имя члена -> "a:b"
    pub parent_attribute_ids: Option<HashMap<String, String>>,
    pub parent_attribute_types: Option<HashMap<String, String>>,
    pub parent_attribute_members: Option<HashMap<String, HashMap<String, String>>>,
    pub parent_command_ids: Option<HashMap<String, String>>,
    pub parent_main_type: Option<String>,
    /// команда интерфейса (регистра и т.п.) по имени -> ячейка
    pub interface_command: Option<Box<CellFn<'a>>>,
    /// id типа по имени (cfg:CatalogRef.X)
    pub type_id: Option<Box<NameFn<'a>>>,
    /// форма заимствована расширением
    pub borrowed: bool,
    /// the 8.3 release built for (25 for 8.3.25); 8.5 and the default 8.3.27: 27
    pub release: u32,
    /// events by their ids whatever the release: the dump comes from an EDT project, and EDT exports a form's
    /// events ordered so (ST-33)
    pub events_by_id: bool,
}

impl Default for Opts<'_> {
    fn default() -> Self {
        Opts {
            format: "83".into(),
            v854: false,
            compat: 0,
            module: String::new(),
            object_name: String::new(),
            object_id: String::new(),
            pattern: None,
            table_type: None,
            member_id: None,
            file: None,
            style_id: None,
            palette_id: None,
            picture_id: None,
            ref_id: None,
            metadata_member_type: None,
            record_set_type: None,
            standard_code: None,
            design_ref: None,
            parent_attribute_ids: None,
            parent_attribute_types: None,
            parent_attribute_members: None,
            parent_command_ids: None,
            parent_main_type: None,
            interface_command: None,
            type_id: None,
            borrowed: false,
            release: 27,
            events_by_id: false,
        }
    }
}

/// A dynamic list's field map: field path -> its id, in the order of first use.
#[derive(Default, Clone)]
pub struct ListFields {
    pub ids: Vec<(String, String)>,
    pub aliases: Vec<(String, String)>,
    /// ids полей, сохранённые отдельно (detached): новые поля обходят их
    pub detached: Option<HashSet<String>>,
    pub next_field_id: u64,
    /// a manual query's standard fields: Russian name → the English name the list keeps
    pub std_names: Vec<(String, String)>,
}
impl ListFields {
    pub fn get(&self, f: &str) -> Option<&str> {
        self.ids
            .iter()
            .find(|(k, _)| k == f)
            .map(|(_, v)| v.as_str())
    }
    pub fn has(&self, f: &str) -> bool {
        self.get(f).is_some()
    }
    /// dynamicFieldId: id поля, новое - следующим номером.
    pub fn field_id(&mut self, name: &str) -> String {
        if name == "DefaultPicture" || name == "10000000" {
            return "10000000".into();
        }
        if let Some(v) = self.get(name) {
            return v.to_string();
        }
        if let Some(e) = self.std_names.iter().find(|(r, _)| r == name).map(|(_, e)| e.clone()) {
            return self.field_id(&e);
        }
        let id = match &self.detached {
            None => (self.ids.len() + 1).to_string(),
            Some(d) => loop {
                let id = self.next_field_id.to_string();
                self.next_field_id += 1;
                if id != "10000000" && !d.contains(&id) {
                    break id;
                }
            },
        };
        self.ids.push((name.into(), id.clone()));
        id
    }
    pub fn set_alias(&mut self, k: &str, v: &str) {
        match self.aliases.iter_mut().find(|(x, _)| x == k) {
            Some(e) => e.1 = v.into(),
            None => self.aliases.push((k.into(), v.into())),
        }
    }
}

pub struct Ctx<'a> {
    pub opts: Opts<'a>,
    pub notes: Vec<String>,
    /// attribute name -> id
    pub attr_ids: HashMap<String, String>,
    /// attribute name -> { column name -> id }
    pub column_ids: HashMap<String, HashMap<String, String>>,
    pub column_types: HashMap<String, HashMap<String, String>>,
    /// command name -> id
    pub command_ids: HashMap<String, String>,
    /// item name -> id
    pub item_ids: HashMap<String, String>,
    pub copy_paths: Vec<B>,
    pub value_lists: HashSet<String>,
    pub attr_types: HashMap<String, String>,
    pub standard_periods: HashSet<String>,
    /// dynamic list attribute -> its field map
    pub dynamic_lists: HashMap<String, ListFields>,
    pub used_columns: HashSet<String>,
    pub report_composers: Vec<String>,
    pub typed_columns: Vec<(String, String, String)>,
    pub list_main_kinds: HashMap<String, String>,
    /// [value list attribute, column code] the form's paths use
    pub list_columns: Vec<(String, String)>,
    /// attribute -> the uuid of its one type
    pub attr_type_ids: HashMap<String, String>,
    pub composers: HashSet<String>,
    /// `X.F` of every `~X.F` path the form names (a field its list could not check)
    pub tilde_paths: HashSet<String>,
    /// the 8.5 properties read from the 8.5 record: [tag, name, element]
    pub raw85: Vec<(String, String, Element)>,
    /// every item and companion of the form: name -> id
    pub all_item_ids: HashMap<String, String>,
    /// item name -> its DataPath
    pub item_paths: HashMap<String, String>,
    pub table_paths: HashMap<String, String>,
    pub item_command_kinds: HashMap<String, String>,
    /// a table's path -> { column the form adds -> id }
    pub added: HashMap<String, HashMap<String, String>>,
    pub added_types: HashMap<String, String>,
    pub added_value_lists: HashSet<String>,
    pub added_groups: Vec<B>,
    pub source_schema_minor: f64,
    pub main_type: Option<String>,
    pub main_attr: Option<String>,
    /// пути через поля полей динамического списка: префиксы вставляются, когда карта полей полна
    pub nested_list_paths: Vec<Nested>,
    /// заметки не записываются (разбор путей условного оформления)
    pub quiet: bool,
    pub nested_fixups: Vec<(B, B)>,
    /// пространства имён документа, формы и её реквизитов (как в исходном XML)
    pub attribute_scope: super::lists::OMap,
    pub has_dynamic_list_server_state: bool,
}

/// Путь `out` к полю `field` списка `list`, `pre` префиксов уже вставлено.
#[derive(Clone)]
pub struct Nested {
    pub out: B,
    pub list: String,
    pub field: String,
    pub pre: usize,
}

impl<'a> Ctx<'a> {
    pub fn new(opts: Opts<'a>) -> Self {
        Ctx {
            opts,
            notes: Vec::new(),
            attr_ids: HashMap::new(),
            column_ids: HashMap::new(),
            column_types: HashMap::new(),
            command_ids: HashMap::new(),
            item_ids: HashMap::new(),
            copy_paths: Vec::new(),
            value_lists: HashSet::new(),
            attr_types: HashMap::new(),
            standard_periods: HashSet::new(),
            dynamic_lists: HashMap::new(),
            used_columns: HashSet::new(),
            report_composers: Vec::new(),
            typed_columns: Vec::new(),
            list_main_kinds: HashMap::new(),
            list_columns: Vec::new(),
            attr_type_ids: HashMap::new(),
            composers: HashSet::new(),
            tilde_paths: HashSet::new(),
            raw85: Vec::new(),
            all_item_ids: HashMap::new(),
            item_paths: HashMap::new(),
            table_paths: HashMap::new(),
            item_command_kinds: HashMap::new(),
            added: HashMap::new(),
            added_types: HashMap::new(),
            added_value_lists: HashSet::new(),
            added_groups: Vec::new(),
            source_schema_minor: f64::INFINITY,
            main_type: None,
            main_attr: None,
            nested_list_paths: Vec::new(),
            quiet: false,
            nested_fixups: Vec::new(),
            attribute_scope: Default::default(),
            has_dynamic_list_server_state: false,
        }
    }
    pub fn note(&mut self, m: impl Into<String>) {
        if !self.quiet {
            self.notes.push(m.into());
        }
    }
    pub fn is85(&self) -> bool {
        self.opts.format == "85"
    }
    /// Add a copyinfo path once.
    pub fn copy_path(&mut self, p: B) {
        if !self.copy_paths.contains(&p) {
            self.copy_paths.push(p);
        }
    }
}
