//! Проект EDT (src/) -> XML-выгрузка Конфигуратора. Перенос tools/edt-xml/edt2xml.mjs (v8conv, MIT).
//!
//! План каждого файла EDT:
//!   object  - X/X.mdo -> X.xml и части, которые в него сложены (object.rs);
//!   module  - .bsl с BOM, или Module.bin для модуля без исходника;
//!   text    - тот же текст с BOM; XML и HTML - с LF (`lf`);
//!   binary  - те же байты под именем выгрузки;
//!   convert - свой обратный конвертер; пока его нет - формат «ожидает».
use super::object::{mdo_to_xml, project_format};
use crate::common::fs::{configurator_eol, list_files, read_file, to_xml_text, write_file};
use crate::common::layout::dump_rel;
use crate::common::warn::{warn, warn_file};
use anyhow::Result;
use regex::Regex;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::OnceLock;

#[derive(Debug, Clone, PartialEq)]
pub enum Lf {
    No,
    Yes,
    Template,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Object,
    Module,
    Text(Lf),
    Binary,
    Convert(&'static str),
    Unknown,
}

#[derive(Debug, Clone)]
pub struct Plan {
    pub rel: String,
    pub kind: Kind,
    pub target: String,
}

#[derive(Default, Debug)]
pub struct Stats {
    pub written: usize,
    pub folded: usize,
    pub pending: BTreeMap<String, usize>,
    pub unknown: Vec<String>,
    pub failed: Vec<String>,
}

fn re(cell: &'static OnceLock<Regex>, p: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(p).unwrap())
}

fn is_module(file: &str) -> bool {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"^(?:Object|Manager|RecordSet|ValueManager|Command|)Module\.bsl$").is_match(file)
}

fn convert_of(file: &str) -> Option<&'static str> {
    Some(match file {
        "Form.form" => "form",
        "Rights.rights" => "rights",
        "CommandInterface.cmi" => "cmi",
        "Schedule.schedule" => "schedule",
        "Flowchart.scheme" => "flowchart",
        "Style.style" => "style",
        "AdditionalIndexes.aindex" => "aindex",
        _ => return None,
    })
}

fn plan(kind: Kind, target: impl Into<String>) -> (Kind, String) {
    (kind, target.into())
}

/// План одного файла EDT (путь от src/).
pub fn plan_from_edt(rel: &str) -> (Kind, String) {
    let parts: Vec<&str> = rel.split('/').collect();
    let n = parts.len();
    let file = parts[n - 1];
    let dir = parts[..n - 1].join("/");
    let up = |k: usize| -> &str { if n > k { parts[n - 1 - k] } else { "" } };
    if parts[0] == "Configuration" {
        return plan_configuration(&parts[1..].join("/"));
    }
    if file.ends_with(".mdo") && &file[..file.len() - 4] == up(1) {
        return plan(Kind::Object, "");
    }
    let pos = |name: &str| parts.iter().position(|p| *p == name);
    let rpos = |name: &str| parts.iter().rposition(|p| *p == name);
    if let Some(bf) = pos("BaseForm") {
        if bf > 1 && (parts[bf - 2] == "Forms" || (parts[0] == "CommonForms" && bf == 2)) {
            return plan(Kind::Convert("form-part"), "");
        }
    }
    let form_dir = up(2) == "Forms" || (parts[0] == "CommonForms" && n == 3);
    if form_dir {
        if file == "Module.bsl" {
            return plan(Kind::Module, format!("{dir}/Ext/Form/Module.bsl"));
        }
        if file == "Form.oform" {
            return plan(Kind::Binary, format!("{dir}/Ext/Form.bin"));
        }
    }
    if let Some(items) = rpos("Items") {
        if items > 1 && (parts[items - 2] == "Forms" || (items == 2 && parts[0] == "CommonForms")) {
            return plan(
                Kind::Binary,
                format!("{}/Ext/Form/{}", parts[..items].join("/"), parts[items..].join("/")),
            );
        }
    }
    let form = if parts[0] == "CommonForms" { Some(0) } else { rpos("Forms") };
    if let Some(form) = form {
        let part = if n == form + 3 {
            file == "ConditionalAppearance.dcssca"
        } else {
            parts.get(form + 2) == Some(&"Attributes")
        };
        if part {
            return plan(Kind::Convert("form-part"), "");
        }
    }
    if is_module(file) {
        return plan(Kind::Module, format!("{dir}/Ext/{file}"));
    }
    if file == "Package.xdto" {
        return plan(Kind::Text(Lf::No), format!("{dir}/Ext/Package.bin"));
    }
    if file == "WsDefinitions.wsdl" {
        return plan(Kind::Text(Lf::No), format!("{dir}/Ext/WSDefinition.xml"));
    }
    if file.ends_with(".xsd") {
        return plan(Kind::Binary, format!("{dir}/Ext/{file}"));
    }
    if let Some(c) = convert_of(file) {
        return plan(Kind::Convert(c), "");
    }
    if let Some(help) = rpos("Help") {
        if help > 0 {
            let target = format!("{}/Ext/{}", parts[..help].join("/"), parts[help..].join("/"));
            return if file.ends_with(".html") && help == n - 2 {
                plan(Kind::Text(Lf::Yes), target)
            } else {
                plan(Kind::Binary, target)
            };
        }
    }
    let tpl = if parts[0] == "CommonTemplates" { Some(0) } else { rpos("Templates") };
    if let Some(tpl) = tpl {
        if tpl + 3 <= n {
            let owner = parts[..tpl + 2].join("/");
            if tpl == n - 3 {
                if let Some(ext) = file.strip_prefix("Template.") {
                    return match ext {
                        "txt" => plan(Kind::Text(Lf::No), format!("{owner}/Ext/Template.txt")),
                        "bin" | "addin" => plan(Kind::Binary, format!("{owner}/Ext/Template.bin")),
                        "mxlx" | "dcs" | "dcsat" => {
                            plan(Kind::Text(Lf::Template), format!("{owner}/Ext/Template.xml"))
                        }
                        _ => plan(Kind::Convert(template_converter(ext)), ""),
                    };
                }
            }
            let target = format!("{owner}/Ext/Template/{}", parts[tpl + 2..].join("/"));
            return if file.ends_with(".html") && tpl == n - 3 {
                plan(Kind::Text(Lf::Yes), target)
            } else {
                plan(Kind::Binary, target)
            };
        }
    }
    if parts[0] == "CommonPictures" && n == 3 {
        return plan(Kind::Binary, format!("{dir}/Ext/Picture/{file}"));
    }
    plan(Kind::Unknown, "")
}

fn template_converter(ext: &str) -> &'static str {
    match ext {
        "htmldoc" => "template-htmldoc",
        "geos" => "template-geos",
        "gchart" => "template-gchart",
        "dcsgc" => "template-dcsgc",
        _ => "template-other",
    }
}

fn plan_configuration(rest: &str) -> (Kind, String) {
    static CM: OnceLock<Regex> = OnceLock::new();
    static PIC: OnceLock<Regex> = OnceLock::new();
    static PARENT: OnceLock<Regex> = OnceLock::new();
    if rest.starts_with("Help/") {
        return if rest.ends_with(".html") {
            plan(Kind::Text(Lf::Yes), format!("Ext/{rest}"))
        } else {
            plan(Kind::Binary, format!("Ext/{rest}"))
        };
    }
    if re(&CM, r"^(?:ManagedApplication|OrdinaryApplication|Session|ExternalConnection)Module\.bsl$")
        .is_match(rest)
    {
        return plan(Kind::Module, format!("Ext/{rest}"));
    }
    if rest == "MobileClientSign.bin" {
        return plan(Kind::Binary, "Ext/MobileClientSignature.bin");
    }
    if let Some(c) = re(&PIC, r"^(MainSectionPicture|Splash|Logo)\.(\w+)$").captures(rest) {
        return plan(Kind::Binary, format!("Ext/{}/Picture.{}", &c[1], &c[2]));
    }
    if re(&PARENT, r"^ParentConfigurations/[^/]+\.cf$").is_match(rest) {
        return plan(Kind::Binary, format!("Ext/{rest}"));
    }
    let conv = match rest {
        "Configuration.mdo" => "configuration",
        "CommandInterface.cmi" | "MainSectionCommandInterface.cmi" => "cmi",
        "ClientApplicationInterface.cai" => "cai",
        "HomePageWorkArea.hpwa" => "hpwa",
        "Configuration.distr" => "parent-configurations",
        "MobileApplicationContent.scc" => "scc",
        _ => return plan(Kind::Unknown, ""),
    };
    plan(Kind::Convert(conv), "")
}

/// План всего проекта.
pub fn plan_project(src: &Path) -> Result<Vec<Plan>> {
    Ok(list_files(src)?
        .into_iter()
        .map(|rel| {
            let (kind, target) = plan_from_edt(&rel);
            let target = if target.is_empty() { target } else { dump_rel(&target) };
            Plan { rel, kind, target }
        })
        .collect())
}

/// Корень каждого файла выгрузки - в формате XML платформы проекта (нет файла 2.20 в выгрузке 2.21).
fn in_format(data: Vec<u8>, fmt: &str) -> Vec<u8> {
    if fmt == "2.20" {
        return data;
    }
    static R: OnceLock<Regex> = OnceLock::new();
    let head_len = data.len().min(2048);
    let head = String::from_utf8_lossy(&data[..head_len]);
    let r = re(&R, r#"^(\x{feff}?(?:<\?xml[^>]*\?>\s*)?<[^>]*?\sversion=")(2\.2[0-2])""#);
    match r.captures(&head) {
        Some(c) if (fmt == "2.22" || &c[2] == "2.20") && c.get(0).unwrap().end() <= head_len && head.is_char_boundary(c.get(0).unwrap().end()) => {
            let m0 = c.get(0).unwrap().as_str().len();
            let mut head = c[1].to_string();
            // 8.5.4 (2.22) names the palette namespace in every MetaDataObject, as forms do since 2.21
            const LF: &str = " xmlns:lf=\"http://v8.1c.ru/8.2/managed-application/logform\"";
            if fmt == "2.22" && head.contains("<MetaDataObject ") && !head.contains("xmlns:pal=") {
                if let Some(i) = head.find(LF) {
                    head.insert_str(i + LF.len(), " xmlns:pal=\"http://v8.1c.ru/8.1/data/ui/colors/palette\"");
                }
            }
            let mut out = format!("{head}{fmt}\"").into_bytes();
            out.extend_from_slice(&data[m0..]);
            out
        }
        _ => data,
    }
}

/// Модуль без исходника (зашифрованный) - не текст UTF-8: уходит как Module.bin.
fn is_source(b: &[u8]) -> bool {
    !b.contains(&0) && std::str::from_utf8(b).is_ok()
}

fn xml_text(b: &[u8], lf: &Lf) -> Vec<u8> {
    match lf {
        Lf::No => to_xml_text(b),
        _ => {
            let t = String::from_utf8_lossy(b).replace("\r\n", "\n");
            let t = if *lf == Lf::Template { configurator_eol(&t) } else { t };
            to_xml_text(t.as_bytes())
        }
    }
}

/// Files of the export: (relative path, bytes).
pub type OutFiles = Vec<(String, Vec<u8>)>;

pub enum Produced {
    Files(OutFiles),
    Pending(&'static str),
}

/// Файлы выгрузки одного пункта плана.
pub fn produce(src: &Path, p: &Plan) -> Result<Produced> {
    let mut files = Vec::new();
    match &p.kind {
        Kind::Object => {
            let fmt = project_format(src);
            for (path, data) in mdo_to_xml(src, &p.rel)? {
                files.push((dump_rel(&path), in_format(data, &fmt)));
            }
        }
        Kind::Unknown | Kind::Convert("form-part") => {}
        Kind::Convert(c) => match convert(src, c, &p.rel)? {
            Some(fs) => {
                let fmt = project_format(src);
                for (path, data) in fs {
                    files.push((dump_rel(&path), in_format(data, &fmt)));
                }
            }
            None => return Ok(Produced::Pending(c)),
        },
        Kind::Module => {
            let b = read_file(src, &p.rel)?;
            if is_source(&b) {
                files.push((p.target.clone(), to_xml_text(&b)));
            } else {
                files.push((p.target.trim_end_matches(".bsl").to_string() + ".bin", b));
            }
        }
        Kind::Text(lf) => files.push((p.target.clone(), xml_text(&read_file(src, &p.rel)?, lf))),
        Kind::Binary => files.push((p.target.clone(), read_file(src, &p.rel)?)),
    }
    Ok(Produced::Files(files))
}

/// Обратные конвертеры форматов: None - формат ещё не переносится.
fn convert(src: &Path, converter: &str, rel: &str) -> Result<Option<OutFiles>> {
    use super::misc;
    Ok(Some(match converter {
        "configuration" => super::config::configuration(src, rel)?,
        "rights" => misc::rights(src, rel)?,
        "cmi" => misc::cmi(src, rel)?,
        "schedule" => misc::schedule(src, rel)?,
        "template-htmldoc" => misc::htmldoc(src, rel)?,
        "hpwa" => misc::hpwa(src, rel)?,
        "flowchart" => misc::flowchart(src, rel)?,
        "parent-configurations" => match misc::distr(src, rel)? {
            Some(f) => f,
            None => return Ok(None),
        },
        "cai" => misc::cai(src, rel)?,
        "form" => super::form::form_to_xml(src, rel)?,
        _ => return Ok(None),
    }))
}

/// Проект EDT (корень с src/ или сам src/) -> выгрузка `out`.
pub fn edt2xml(project: &Path, out: &Path) -> Result<Stats> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;
    let src = if project.join("src").is_dir() { project.join("src") } else { project.to_path_buf() };
    let items = plan_project(&src)?;
    let progress = Mutex::new(crate::common::progress::Progress::new("edt2xml", items.len()));
    // Результат одного файла: что записано, предупреждения (по порядку файлов, как в последовательном проходе).
    enum Done {
        Unknown,
        Folded,
        Written(usize),
        Pending(&'static str),
        Failed(String),
    }
    let next = AtomicUsize::new(0);
    type Slot = Mutex<Option<(Done, Vec<crate::common::warn::Warning>)>>;
    let results: Vec<Slot> = items.iter().map(|_| Mutex::new(None)).collect();
    let threads = crate::common::threads(16);
    std::thread::scope(|sc| {
        for _ in 0..threads {
            sc.spawn(|| {
                super::object::set_target_fmt(&src);
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(p) = items.get(i) else { break };
                    warn_file(&p.rel);
                    let done = match &p.kind {
                        Kind::Unknown => {
                            warn("drop", "unknown-file", "этот файл не знает ни один конвертер; не записан");
                            Done::Unknown
                        }
                        Kind::Convert("form-part") => Done::Folded,
                        _ => match produce(&src, p) {
                            Ok(Produced::Files(files)) => {
                                let n = files.len();
                                match files.iter().try_for_each(|(rel, data)| write_file(out, rel, data)) {
                                    Ok(()) => Done::Written(n),
                                    Err(e) => Done::Failed(format!("{}: {e:#}", p.rel)),
                                }
                            }
                            Ok(Produced::Pending(c)) => {
                                warn("drop", "no-converter", &format!("{c} пока не переносится; не записан"));
                                Done::Pending(c)
                            }
                            Err(e) => Done::Failed(format!("{}: {e:#}", p.rel)),
                        },
                    };
                    *results[i].lock().unwrap() = Some((done, crate::common::warn::take()));
                    progress.lock().unwrap().step(&p.rel);
                }
            });
        }
    });
    progress.into_inner().unwrap().finish();
    let mut st = Stats::default();
    let mut ws = Vec::new();
    for (p, r) in items.iter().zip(results) {
        let (done, w) = r.into_inner().unwrap().expect("each file is processed");
        ws.extend(w);
        match done {
            Done::Unknown => st.unknown.push(p.rel.clone()),
            Done::Folded => st.folded += 1,
            Done::Written(n) => st.written += n,
            Done::Pending(c) => *st.pending.entry(c.to_string()).or_default() += 1,
            Done::Failed(e) => st.failed.push(e),
        }
    }
    crate::common::warn::extend(ws);
    Ok(st)
}
