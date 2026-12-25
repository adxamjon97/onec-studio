//! MCP tools. Every tool returns compact JSON text, or an error text the agent can act on.

use std::path::PathBuf;

use rmcp::handler::server::{router::tool::ToolRouter, wrapper::Parameters};
use rmcp::model::{Implementation, ServerCapabilities, ServerConfig};
use rmcp::{ServerHandler, tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::launcher::Launcher;
use crate::workspace::Registry;

const INSTRUCTIONS: &str = "1C:Enterprise launcher and configuration access. \
list_infobases shows the user's infobases (ibases.v8i) and which installed platform each would \
use; list_platforms shows installed platforms; launch_infobase starts a base in 1C:Enterprise or \
Designer and opens a window on the user's desktop, so only launch when the user asked for it. \
add_infobase and set_launch_settings edit ibases.v8i (a .bak copy is kept). \
Configuration access: A workspace is a configuration \
dumped to XML/BSL files. Start with workspace_list (or workspace_attach for an existing dump \
folder), then list_metadata -> get_object -> read_module / read_form; use search_code and \
find_method to navigate code. Paths are relative to the workspace dump. Object names look like \
Catalog.Товары or Справочник.Товары; forms like Catalog.Товары.Form.ФормаЭлемента. \
Code checks: check_code runs the built-in BSL checker of `1studio-cli check` (no Java) on a module \
or folder: rule code, Sonar type and severity, location, message; bsl_ls=true also runs BSL Language \
Server (Java) and merges its findings. get_complexity ranks modules by cognitive complexity. \
Rule docs: https://1c-syntax.github.io/bsl-language-server/diagnostics/<code>/. \
Suppress a rule in code with `// BSLLS:<code>-off` ... `// BSLLS:<code>-on`. \
list_check_rules and get_rule_doc describe the built-in rules. \
Converter (no 1C needed): list_conversions shows the directions (cf2xml, xml2cf, epf2edt, edt2cfe...); \
convert runs one from an existing file or folder into a NEW absolute path the user named (a missing or \
empty folder for XML/EDT results, a new file for .cf/.cfe/.epf/.erf); it never overwrites. \
.1CD file bases (read only, no 1C): onecd_info, onecd_tables (with 1C names), onecd_schema, onecd_rows \
(records, search with find), onecd_modules (list or show one module's text), onecd_check (integrity); \
onecd_save_cf and onecd_export_table write only a new file (absolute path) the user named. \
Releases (offline, from the loader's catalog cache and this computer): releases_products, \
releases_versions, releases_files, releases_local, releases_libraries; reading the site again and \
downloading stay with `1studio-cli release` (they need the user's portal login).";

#[derive(Clone)]
pub struct OnecMcp {
    root: PathBuf,
    launcher: Launcher,
    /// The loader's data folder for the releases tools; None: its default (`onec_releases::Store::open_default`).
    releases_home: Option<PathBuf>,
    tool_router: ToolRouter<Self>,
}

fn json<T: Serialize>(r: anyhow::Result<T>) -> Result<String, String> {
    r.and_then(|v| Ok(serde_json::to_string(&v)?))
        .map_err(|e| format!("{e:#}"))
}

/// Runs file work off the async threads and gives its JSON text.
async fn blocking<F>(f: F) -> Result<String, String>
where
    F: FnOnce() -> anyhow::Result<serde_json::Value> + Send + 'static,
{
    match tokio::task::spawn_blocking(f).await {
        Ok(r) => json(r),
        Err(e) => Err(format!("{e}")),
    }
}

fn or(n: usize, default: usize) -> usize {
    if n == 0 { default } else { n }
}

#[derive(Deserialize, JsonSchema)]
pub struct AttachArgs {
    /// Workspace name to use in other tools
    pub name: String,
    /// Absolute path of a folder that holds Configuration.xml
    pub dir: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct ListArgs {
    pub workspace: String,
    /// Kind in English or Russian: Catalog / Справочник, Document, CommonModule, ... "" = all
    #[serde(default)]
    pub kind: String,
    /// Substring of the name or synonym, case-insensitive
    #[serde(default)]
    pub query: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct ObjectArgs {
    pub workspace: String,
    /// Kind.Name, e.g. Document.ЗаказКлиента
    pub full_name: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct ModuleArgs {
    pub workspace: String,
    /// Module path relative to the dump, as returned by get_object / search_code
    pub path: String,
    /// First line, 1-based (default 1)
    #[serde(default)]
    pub from_line: usize,
    /// Last line, inclusive (default: end of file)
    #[serde(default)]
    pub to_line: usize,
}

#[derive(Deserialize, JsonSchema)]
pub struct SearchArgs {
    pub workspace: String,
    /// Regular expression (Rust regex syntax)
    pub pattern: String,
    /// Path filter with * and ?, e.g. "CommonModules/*" (default: all modules)
    #[serde(default)]
    pub path_glob: String,
    #[serde(default = "yes")]
    pub ignore_case: bool,
    /// Maximum hits (default 200)
    #[serde(default)]
    pub limit: usize,
}

fn yes() -> bool {
    true
}

#[derive(Deserialize, JsonSchema)]
pub struct MethodArgs {
    pub workspace: String,
    /// Procedure or function name
    pub name: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct FormArgs {
    pub workspace: String,
    /// Catalog.Товары.Form.ФормаЭлемента, CommonForm.Имя, or a path to Form.xml
    pub form: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct CheckArgs {
    pub workspace: String,
    /// Module file or folder relative to the dump, e.g. "CommonModules/Общий" ("" = whole configuration, slow on big ones)
    #[serde(default)]
    pub path: String,
    /// check_code: info (default), minor, major, critical or blocker
    #[serde(default)]
    pub min_severity: String,
    /// Maximum rows (default 200 issues / 20 modules)
    #[serde(default)]
    pub limit: usize,
    /// Also run BSL Language Server (needs Java) and merge its findings; default false: built-in checker only
    #[serde(default)]
    pub bsl_ls: bool,
}

#[derive(Deserialize, JsonSchema)]
pub struct InfobasesArgs {
    /// Substring of the name or list folder, case-insensitive ("" = all)
    #[serde(default)]
    pub query: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct LaunchArgs {
    /// Exact infobase name from list_infobases
    pub name: String,
    /// "enterprise" (default) or "designer"
    #[serde(default)]
    pub mode: String,
    /// 1C user name; passwords are not accepted, 1C asks for them itself
    #[serde(default)]
    pub user: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct AddArgs {
    pub name: String,
    /// Folder of a file infobase
    #[serde(default)]
    pub folder_path: String,
    /// Server like "srv01" or "srv01:1541" (with server_base)
    #[serde(default)]
    pub server: String,
    /// Infobase name on the server
    #[serde(default)]
    pub server_base: String,
    /// List folder (group) to put the base in
    #[serde(default)]
    pub group: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct SettingsArgs {
    pub name: String,
    /// Version mask like "8.5" or exact "8.5.4.2072"; "" = any
    #[serde(default)]
    pub platform_version: String,
    /// Auto (default), ThinClient or ThickClient
    #[serde(default)]
    pub client: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct OnecdArgs {
    /// Absolute path of the .1CD file (opened read only)
    pub file: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct OnecdTablesArgs {
    /// Absolute path of the .1CD file
    pub file: String,
    /// Substring of the table name or its 1C name, case-insensitive ("" = all)
    #[serde(default)]
    pub query: String,
    /// Also give 1C names (Справочник.Товары); slower on big bases
    #[serde(default)]
    pub names: bool,
}

#[derive(Deserialize, JsonSchema)]
pub struct OnecdTableArgs {
    /// Absolute path of the .1CD file
    pub file: String,
    /// Table name in the file (_Reference7) or its 1C name (Справочник.Товары)
    pub table: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct OnecdRowsArgs {
    /// Absolute path of the .1CD file
    pub file: String,
    /// Table name in the file (_Reference7) or its 1C name (Справочник.Товары)
    pub table: String,
    /// Only records containing this text, case-insensitive ("" = all)
    #[serde(default)]
    pub find: String,
    /// Maximum records (default 20)
    #[serde(default)]
    pub limit: usize,
}

#[derive(Deserialize, JsonSchema)]
pub struct OnecdModulesArgs {
    /// Absolute path of the .1CD file
    pub file: String,
    /// The Designer's configuration (CONFIGSAVE) instead of the base's
    #[serde(default)]
    pub save: bool,
    /// Substring of the module title, case-insensitive ("" = all)
    #[serde(default)]
    pub query: String,
    /// Exact title of one module to show its text, e.g. "Справочники.Товары.Модуль объекта"
    #[serde(default)]
    pub show: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct OnecdCheckArgs {
    /// Absolute path of the .1CD file
    pub file: String,
    /// Also read every record and its texts (slow on big bases)
    #[serde(default)]
    pub deep: bool,
}

#[derive(Deserialize, JsonSchema)]
pub struct OnecdCfArgs {
    /// Absolute path of the .1CD file
    pub file: String,
    /// Absolute path of the new .cf file; must not exist
    pub out: String,
    /// The Designer's configuration (CONFIGSAVE) instead of the base's
    #[serde(default)]
    pub save: bool,
}

#[derive(Deserialize, JsonSchema)]
pub struct OnecdExportArgs {
    /// Absolute path of the .1CD file
    pub file: String,
    /// Table name in the file (_Reference7) or its 1C name (Справочник.Товары)
    pub table: String,
    /// Absolute path of the new .csv or .xlsx file; must not exist
    pub out: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct ConvertArgs {
    /// Direction from list_conversions: cf2xml, xml2cf, epf2edt, edt2cfe, ...
    pub direction: String,
    /// Absolute path of the source file, XML dump folder or EDT project
    pub src: String,
    /// Absolute path of the result: a new file (.cf/.cfe/.epf/.erf) or a missing/empty folder (XML, EDT)
    pub dst: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct RulesArgs {
    /// Substring of the rule key or name, case-insensitive ("" = all)
    #[serde(default)]
    pub query: String,
    /// Absolute path of a folder: also the JSON rules of `.edtconv/rules` above it
    #[serde(default)]
    pub dir: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct RuleDocArgs {
    /// Rule key, e.g. CognitiveComplexity
    pub key: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct ProductsArgs {
    /// Substring of the product nick or name, case-insensitive ("" = all)
    #[serde(default)]
    pub query: String,
    /// platform, edt, config or other ("" = all)
    #[serde(default)]
    pub kind: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct VersionsArgs {
    /// Product nick from releases_products, e.g. Platform83
    pub nick: String,
    /// Maximum versions, newest first (default 20)
    #[serde(default)]
    pub limit: usize,
}

#[derive(Deserialize, JsonSchema)]
pub struct FilesArgs {
    /// Product nick, e.g. Platform83
    pub nick: String,
    /// Version, e.g. 8.3.27.1606
    pub version: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct LocalArgs {
    /// platform, edt, config or other ("" = all)
    #[serde(default)]
    pub kind: String,
}

#[tool_router]
impl OnecMcp {
    pub fn new(root: PathBuf) -> Self {
        Self::with_launcher(root, Launcher::default())
    }

    pub fn with_launcher(root: PathBuf, launcher: Launcher) -> Self {
        Self {
            root,
            launcher,
            releases_home: None,
            tool_router: Self::tool_router()
                + Self::check_router()
                + Self::convert_router()
                + Self::onecd_router()
                + Self::releases_router(),
        }
    }

    /// Releases tools read this loader data folder instead of the default one.
    pub fn with_releases_home(mut self, dir: PathBuf) -> Self {
        self.releases_home = Some(dir);
        self
    }

    /// Names of all tools, as `tools/list` gives them.
    pub fn tool_names(&self) -> Vec<String> {
        let mut v: Vec<String> = self
            .tool_router
            .list_all()
            .into_iter()
            .map(|t| t.name.to_string())
            .collect();
        v.sort();
        v
    }

    fn reg(&self) -> Registry {
        Registry::new(&self.root)
    }

    async fn check(&self, a: &CheckArgs) -> anyhow::Result<crate::check::Report> {
        let src = self.reg().get(&a.workspace)?.src;
        let (path, bsl_ls) = (a.path.clone(), a.bsl_ls);
        tokio::task::spawn_blocking(move || crate::check::analyze(&src, &path, bsl_ls)).await?
    }

    /// Infobases from the user's list: name, folder, connection, wanted version, the platform it would start with, client.
    #[tool(annotations(read_only_hint = true))]
    pub async fn list_infobases(
        &self,
        Parameters(a): Parameters<InfobasesArgs>,
    ) -> Result<String, String> {
        self.launcher
            .list_infobases(&a.query)
            .map(|v| v.to_string())
    }

    /// Installed 1C platforms, oldest first, and whether ibcmd is there.
    #[tool(annotations(read_only_hint = true))]
    pub async fn list_platforms(&self) -> Result<String, String> {
        Ok(self.launcher.list_platforms().to_string())
    }

    /// Start an infobase by exact name in 1C:Enterprise or Designer. Opens a window on the user's desktop.
    #[tool]
    pub async fn launch_infobase(
        &self,
        Parameters(a): Parameters<LaunchArgs>,
    ) -> Result<String, String> {
        self.launcher
            .launch(&a.name, &a.mode, &a.user)
            .map(|v| v.to_string())
    }

    /// Add an existing infobase to the list: a file base (folder_path) or a server base (server + server_base).
    #[tool]
    pub async fn add_infobase(&self, Parameters(a): Parameters<AddArgs>) -> Result<String, String> {
        self.launcher
            .add_infobase(&a.name, &a.folder_path, &a.server, &a.server_base, &a.group)
            .map(|v| v.to_string())
    }

    /// Set which platform version and client type a base starts with. Extra switches are set by the user in the app.
    #[tool]
    pub async fn set_launch_settings(
        &self,
        Parameters(a): Parameters<SettingsArgs>,
    ) -> Result<String, String> {
        self.launcher
            .set_launch_settings(&a.name, &a.platform_version, &a.client)
            .map(|v| v.to_string())
    }

    /// Known workspaces: name, dump folder, work-copy infobase (if any).
    #[tool(annotations(read_only_hint = true))]
    pub async fn workspace_list(&self) -> Result<String, String> {
        json(self.reg().all())
    }

    /// Register an existing configuration dump folder as a read-only workspace.
    #[tool]
    pub async fn workspace_attach(
        &self,
        Parameters(a): Parameters<AttachArgs>,
    ) -> Result<String, String> {
        json(self.reg().attach(&a.name, std::path::Path::new(&a.dir)))
    }

    /// Metadata objects of the configuration: full_name, synonym, path of the object XML.
    #[tool(annotations(read_only_hint = true))]
    pub async fn list_metadata(
        &self,
        Parameters(a): Parameters<ListArgs>,
    ) -> Result<String, String> {
        json(
            self.reg()
                .dump(&a.workspace)
                .and_then(|d| d.list(&a.kind, &a.query)),
        )
    }

    /// One object: attributes with types, tabular sections, forms, commands, templates and its module files.
    #[tool(annotations(read_only_hint = true))]
    pub async fn get_object(
        &self,
        Parameters(a): Parameters<ObjectArgs>,
    ) -> Result<String, String> {
        json(
            self.reg()
                .dump(&a.workspace)
                .and_then(|d| d.object(&a.full_name)),
        )
    }

    /// Text of a .bsl module with line numbers; use from_line/to_line for long modules.
    #[tool(annotations(read_only_hint = true))]
    pub async fn read_module(
        &self,
        Parameters(a): Parameters<ModuleArgs>,
    ) -> Result<String, String> {
        self.reg()
            .dump(&a.workspace)
            .and_then(|d| d.read_module(&a.path, a.from_line, a.to_line))
            .map_err(|e| format!("{e:#}"))
    }

    /// Regex search over all modules: path, line, text.
    #[tool(annotations(read_only_hint = true))]
    pub async fn search_code(
        &self,
        Parameters(a): Parameters<SearchArgs>,
    ) -> Result<String, String> {
        let limit = if a.limit == 0 { 200 } else { a.limit };
        json(
            self.reg()
                .dump(&a.workspace)
                .and_then(|d| d.search(&a.pattern, &a.path_glob, a.ignore_case, limit)),
        )
    }

    /// Where a procedure/function is defined (with Export flag and &directive) and where it is called.
    #[tool(annotations(read_only_hint = true))]
    pub async fn find_method(
        &self,
        Parameters(a): Parameters<MethodArgs>,
    ) -> Result<String, String> {
        json(self.reg().dump(&a.workspace).and_then(|d| {
            let (definitions, calls) = d.find_method(&a.name, 200)?;
            Ok(serde_json::json!({ "definitions": definitions, "calls": calls }))
        }))
    }

    /// Managed form summary: element tree with data paths and handlers, attributes, commands, module path.
    #[tool(annotations(read_only_hint = true))]
    pub async fn read_form(&self, Parameters(a): Parameters<FormArgs>) -> Result<String, String> {
        json(self.reg().dump(&a.workspace).and_then(|d| d.form(&a.form)))
    }
}

#[tool_router(router = check_router)]
impl OnecMcp {
    /// BSL check of a module or folder (built-in checker, no Java; BSL LS on request): per-category summary and issues, worst first.
    #[tool(annotations(read_only_hint = true))]
    pub async fn check_code(&self, Parameters(a): Parameters<CheckArgs>) -> Result<String, String> {
        let min = match a.min_severity.as_str() {
            "" => Ok(crate::check::Severity::Info),
            s => crate::check::Severity::parse(s).ok_or(format!("min_severity: unknown {s:?}")),
        }?;
        let limit = if a.limit == 0 { 200 } else { a.limit };
        json(self.check(&a).await.map(|r| {
            let sel = r.select("", min);
            serde_json::json!({
                "engine": if a.bsl_ls { "bsl-check+bsl-ls" } else { "bsl-check" },
                "summary": r.summary(),
                "total": sel.len(),
                "issues": sel.into_iter().take(limit).collect::<Vec<_>>(),
            })
        }))
    }

    /// Modules ranked by cognitive complexity (with cyclomatic complexity, lines, methods).
    #[tool(annotations(read_only_hint = true))]
    pub async fn get_complexity(
        &self,
        Parameters(a): Parameters<CheckArgs>,
    ) -> Result<String, String> {
        let top = if a.limit == 0 { 20 } else { a.limit };
        json(self.check(&a).await.map(|r| {
            r.most_complex("", top)
                .into_iter()
                .cloned()
                .collect::<Vec<_>>()
        }))
    }
}

#[tool_router(router = convert_router)]
impl OnecMcp {
    /// Built-in BSL check rules: key, level, Sonar type and severity, enabled by default, name.
    #[tool(annotations(read_only_hint = true))]
    pub async fn list_check_rules(
        &self,
        Parameters(a): Parameters<RulesArgs>,
    ) -> Result<String, String> {
        blocking(move || crate::convert::rules(&a.dir, &a.query)).await
    }

    /// Description of a built-in check rule (markdown): what it finds, bad and good examples.
    #[tool(annotations(read_only_hint = true))]
    pub async fn get_rule_doc(
        &self,
        Parameters(a): Parameters<RuleDocArgs>,
    ) -> Result<String, String> {
        json(crate::convert::rule_doc(&a.key))
    }

    /// Converter directions without 1C: cf/cfe/epf/erf ↔ XML dump ↔ 1C:EDT project.
    #[tool(annotations(read_only_hint = true))]
    pub async fn list_conversions(&self) -> Result<String, String> {
        json(crate::convert::list())
    }

    /// Convert without 1C into a NEW path the user named (missing/empty folder or new file); never overwrites.
    #[tool]
    pub async fn convert(&self, Parameters(a): Parameters<ConvertArgs>) -> Result<String, String> {
        blocking(move || crate::convert::run(&a.direction, &a.src, &a.dst)).await
    }
}

#[tool_router(router = onecd_router)]
impl OnecMcp {
    /// .1CD file base: format, page size and count, language, number of tables, warnings. Read only.
    #[tool(annotations(read_only_hint = true))]
    pub async fn onecd_info(&self, Parameters(a): Parameters<OnecdArgs>) -> Result<String, String> {
        blocking(move || crate::reader::info(&a.file)).await
    }

    /// Tables of a .1CD base: name, record slots and (names=true) the 1C name.
    #[tool(annotations(read_only_hint = true))]
    pub async fn onecd_tables(
        &self,
        Parameters(a): Parameters<OnecdTablesArgs>,
    ) -> Result<String, String> {
        blocking(move || crate::reader::tables(&a.file, &a.query, a.names)).await
    }

    /// Fields (type, length, 1C name), indexes and record length of a .1CD table.
    #[tool(annotations(read_only_hint = true))]
    pub async fn onecd_schema(
        &self,
        Parameters(a): Parameters<OnecdTableArgs>,
    ) -> Result<String, String> {
        blocking(move || crate::reader::schema(&a.file, &a.table)).await
    }

    /// Records of a .1CD table as field → text, optionally only those containing `find`.
    #[tool(annotations(read_only_hint = true))]
    pub async fn onecd_rows(
        &self,
        Parameters(a): Parameters<OnecdRowsArgs>,
    ) -> Result<String, String> {
        blocking(move || crate::reader::rows(&a.file, &a.table, &a.find, or(a.limit, 20))).await
    }

    /// Modules of the configuration stored in a .1CD base, or the text of one (show).
    #[tool(annotations(read_only_hint = true))]
    pub async fn onecd_modules(
        &self,
        Parameters(a): Parameters<OnecdModulesArgs>,
    ) -> Result<String, String> {
        blocking(move || crate::reader::modules(&a.file, a.save, &a.query, &a.show)).await
    }

    /// Integrity check of a .1CD base: errors, damaged tables, issues.
    #[tool(annotations(read_only_hint = true))]
    pub async fn onecd_check(
        &self,
        Parameters(a): Parameters<OnecdCheckArgs>,
    ) -> Result<String, String> {
        blocking(move || crate::reader::check(&a.file, a.deep)).await
    }

    /// Save the configuration stored in a .1CD base as a NEW .cf file the user named. The base is not changed.
    #[tool]
    pub async fn onecd_save_cf(
        &self,
        Parameters(a): Parameters<OnecdCfArgs>,
    ) -> Result<String, String> {
        blocking(move || crate::reader::save_cf(&a.file, &a.out, a.save)).await
    }

    /// Export a .1CD table to a NEW .csv or .xlsx file the user named, 1C names in the header.
    #[tool]
    pub async fn onecd_export_table(
        &self,
        Parameters(a): Parameters<OnecdExportArgs>,
    ) -> Result<String, String> {
        blocking(move || crate::reader::export_table(&a.file, &a.table, &a.out)).await
    }
}

#[tool_router(router = releases_router)]
impl OnecMcp {
    /// 1C products from the loader's cached catalog of releases.1c.ru (no network).
    #[tool(annotations(read_only_hint = true))]
    pub async fn releases_products(
        &self,
        Parameters(a): Parameters<ProductsArgs>,
    ) -> Result<String, String> {
        let home = self.releases_home.clone();
        blocking(move || crate::releases::products(home.as_deref(), &a.query, &a.kind)).await
    }

    /// Cached versions of a product, newest first, marked installed / downloaded / newer (no network).
    #[tool(annotations(read_only_hint = true))]
    pub async fn releases_versions(
        &self,
        Parameters(a): Parameters<VersionsArgs>,
    ) -> Result<String, String> {
        let home = self.releases_home.clone();
        blocking(move || crate::releases::versions(home.as_deref(), &a.nick, or(a.limit, 20))).await
    }

    /// Cached files of a release version and whether each is already downloaded (no network).
    #[tool(annotations(read_only_hint = true))]
    pub async fn releases_files(
        &self,
        Parameters(a): Parameters<FilesArgs>,
    ) -> Result<String, String> {
        let home = self.releases_home.clone();
        blocking(move || crate::releases::files(home.as_deref(), &a.nick, &a.version)).await
    }

    /// Platforms, 1C:EDT, configuration templates and downloaded releases on this computer.
    #[tool(annotations(read_only_hint = true))]
    pub async fn releases_local(
        &self,
        Parameters(a): Parameters<LocalArgs>,
    ) -> Result<String, String> {
        let home = self.releases_home.clone();
        blocking(move || crate::releases::local(home.as_deref(), &a.kind)).await
    }

    /// Release libraries (storage folders): path, disk space and the releases in each.
    #[tool(annotations(read_only_hint = true))]
    pub async fn releases_libraries(&self) -> Result<String, String> {
        let home = self.releases_home.clone();
        blocking(move || crate::releases::libraries(home.as_deref())).await
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for OnecMcp {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new(
                "onec-launcher",
                env!("CARGO_PKG_VERSION"),
            ))
            .with_instructions(INSTRUCTIONS)
    }
}
