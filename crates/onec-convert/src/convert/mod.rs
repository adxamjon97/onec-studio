//! Conversion commands named `<source>2<target>`: edt2cfe, cf2edt, xml2epf, ...
//!
//! One table lists every pair; a pair not written yet is still listed (marked
//! «в разработке») so the command set does not change as the work goes on.
use crate::common::warn;
use crate::{to_bin, to_edt};
use anyhow::Result;
use clap::{Arg, ArgMatches, Command};
use std::path::PathBuf;

/// `(name, what it does, ready)`.
pub const CONVERSIONS: &[(&str, &str, bool)] = &[
    ("edt2cf", "Проект EDT → конфигурация .cf", true),
    ("edt2cfe", "Проект EDT → расширение .cfe", true),
    ("edt2epf", "Проект EDT → внешняя обработка .epf", true),
    ("edt2erf", "Проект EDT → внешний отчёт .erf", true),
    ("edt2xml", "Проект EDT → XML-выгрузка", true),
    ("cf2edt", "Конфигурация .cf → проект EDT", true),
    ("cfe2edt", "Расширение .cfe → проект EDT", true),
    ("epf2edt", "Внешняя обработка .epf → проект EDT", true),
    ("erf2edt", "Внешний отчёт .erf → проект EDT", true),
    ("cf2xml", "Конфигурация .cf → XML-выгрузка", true),
    ("cfe2xml", "Расширение .cfe → XML-выгрузка", true),
    ("epf2xml", "Внешняя обработка .epf → XML-выгрузка", true),
    ("erf2xml", "Внешний отчёт .erf → XML-выгрузка", true),
    ("xml2edt", "XML-выгрузка → проект EDT", true),
    ("xml2cf", "XML-выгрузка → конфигурация .cf", true),
    ("xml2cfe", "XML-выгрузка → расширение .cfe", true),
    ("xml2epf", "XML-выгрузка → внешняя обработка .epf", true),
    ("xml2erf", "XML-выгрузка → внешний отчёт .erf", true),
];

/// The clap commands of the table.
pub fn commands() -> Vec<Command> {
    CONVERSIONS
        .iter()
        .enumerate()
        .map(|(i, (name, about, ready))| {
            let about = if *ready {
                about.to_string()
            } else {
                format!("{about} (в разработке)")
            };
            Command::new(*name)
                .about(about)
                .display_order(i)
                .arg(
                    Arg::new("src")
                        .value_name("ИСТОЧНИК")
                        .required(true)
                        .help("Файл, каталог выгрузки или проект EDT"),
                )
                .arg(
                    Arg::new("dst")
                        .value_name("РЕЗУЛЬТАТ")
                        .required(true)
                        .help("Файл или каталог результата"),
                )
                .arg(
                    Arg::new("base-project")
                        .long("base-project")
                        .value_name("ИМЯ")
                        .help("Имя основного проекта (для расширения)"),
                )
                .arg(
                    Arg::new("mode")
                        .long("mode")
                        .value_name("РЕЖИМ")
                        .help("Для *2edt: версия формата и режим совместимости форм, например 2.20/8.3.16 или 8.3.16 (по умолчанию из выгрузки)"),
                )
                .arg(
                    Arg::new("format")
                        .long("format")
                        .value_name("ФОРМАТ")
                        .help("Формат контейнера: 83, 85 или 854 (по умолчанию из источника)"),
                )
        })
        .collect()
}

pub fn is_conversion(name: &str) -> bool {
    CONVERSIONS.iter().any(|(n, ..)| *n == name)
}

pub fn run(name: &str, m: &ArgMatches) -> Result<()> {
    let src = PathBuf::from(m.get_one::<String>("src").unwrap());
    if !src.exists() {
        anyhow::bail!("нет такого файла или папки: {}", src.display());
    }
    // the estimate first (the window shows the same), then the run teaches it this computer's speed
    let e = crate::estimate::estimate(name, &src);
    let range = e["range"].as_str().filter(|r| !r.is_empty()).map(|r| format!(" ({r})")).unwrap_or_default();
    eprintln!("оценка времени: {}{range}", e["text"].as_str().unwrap_or("?"));
    let t = std::time::Instant::now();
    let r = run_inner(name, m, &src);
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    if r.is_ok() {
        crate::estimate::record(name, e["workMb"].as_f64().unwrap_or(0.0), e["workFiles"].as_f64().unwrap_or(0.0), ms);
        eprintln!("заняло: {} (оценка была {})", crate::estimate::human(ms).trim_start_matches("≈ "), e["text"].as_str().unwrap_or("?"));
        if LOSSES.load(std::sync::atomic::Ordering::Relaxed) {
            std::process::exit(3);
        }
    }
    r
}

fn run_inner(name: &str, m: &ArgMatches, src: &std::path::Path) -> Result<()> {
    let src = src.to_path_buf();
    let dst = PathBuf::from(m.get_one::<String>("dst").unwrap());
    let base = m.get_one::<String>("base-project").map(String::as_str);
    let format = m.get_one::<String>("format").map(String::as_str);
    if let Some(v) = m.get_one::<String>("mode") {
        crate::to_edt::form::set_mode_override(v).map_err(|e| anyhow::anyhow!("--mode: {e}"))?;
    }
    match name {
        "xml2edt" => xml_to_edt(&src, &dst, base),
        "edt2xml" => edt_to_xml(&src, &dst),
        "xml2epf" | "xml2erf" => xml_to_external(&src, &dst, format),
        "epf2xml" | "erf2xml" => external_to_xml(&src, &dst, format),
        "cf2xml" | "cfe2xml" => configuration_to_xml(&src, &dst, format),
        "xml2cfe" => xml_to_configuration(&src, &dst, format, true),
        "cf2edt" | "cfe2edt" | "epf2edt" | "erf2edt" => {
            // the file → XML dump in a temporary folder → EDT project.
            let tmp = std::env::temp_dir().join(format!("1c-converter-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&tmp);
            let r = match name {
                "epf2edt" | "erf2edt" => external_to_xml(&src, &tmp, format),
                _ => configuration_to_xml(&src, &tmp, format),
            }
            .and_then(|_| xml_to_edt(&tmp, &dst, base));
            let _ = std::fs::remove_dir_all(&tmp);
            r
        }
        "xml2cf" => xml_to_configuration(&src, &dst, format, false),
        "edt2cf" | "edt2cfe" | "edt2epf" | "edt2erf" => {
            // EDT → XML dump in a temporary folder → the file: the two directions that already work.
            let tmp = std::env::temp_dir().join(format!("1c-converter-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&tmp);
            let r = edt_to_xml_stats(&src, &tmp).and_then(|_| match name {
                "edt2epf" | "edt2erf" => xml_to_external(&tmp, &dst, format),
                "edt2cfe" => xml_to_configuration(&tmp, &dst, format, true),
                _ => {
                    // no format given: the platform of the project (DT-INF/PROJECT.PMF), not the dump's
                    // version - EDT writes 8.5.4 projects as 2.21
                    let pmf = std::fs::read_to_string(src.join("DT-INF").join("PROJECT.PMF")).unwrap_or_default();
                    let runtime = crate::re!(r"(?m)^Runtime-Version:\s*(\d+\.\d+\.\d+)").captures(&pmf).map(|c| c[1].to_string());
                    let auto = match runtime.as_deref() {
                        Some(r) if r >= "8.5.4" && r.starts_with("8.5.") => Some("854"),
                        _ => None,
                    };
                    xml_to_configuration(&tmp, &dst, format.or(auto), false)
                }
            });
            let _ = std::fs::remove_dir_all(&tmp);
            r
        }
        other => {
            eprintln!("команда {other} пока в разработке");
            std::process::exit(2)
        }
    }
}

/// .epf/.erf → XML dump (natively: crate::from_bin).
fn external_to_xml(src: &PathBuf, dst: &PathBuf, format: Option<&str>) -> Result<()> {
    let bytes = std::fs::read(src)?;
    let e = crate::from_bin::external::unpack_external(&bytes, format, false)?;
    for (f, d) in &e.files {
        let p = dst.join(f);
        if let Some(dir) = p.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(p, d)?;
    }
    for n in &e.notes {
        eprintln!("примечание: {n}");
    }
    eprintln!("{} {}: файлов {}  примечаний {}", e.kind, e.name, e.files.len(), e.notes.len());
    Ok(())
}

/// .cf/.cfe → XML dump (natively: crate::from_bin::cf).
fn configuration_to_xml(src: &PathBuf, dst: &PathBuf, format: Option<&str>) -> Result<()> {
    let bytes = std::fs::read(src)?;
    let e = crate::from_bin::cf::unpack::unpack_configuration(&bytes, format)?;
    for (f, d) in &e.files {
        let p = dst.join(f);
        if let Some(dir) = p.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(p, d)?;
    }
    for n in &e.notes {
        eprintln!("примечание: {n}");
    }
    eprintln!("{} {}: файлов {}  примечаний {}", e.kind, e.name, e.files.len(), e.notes.len());
    Ok(())
}

fn xml_to_external(src: &PathBuf, dst: &PathBuf, format: Option<&str>) -> Result<()> {
    let files = to_bin::files::read_dir(src)?;
    let built = to_bin::external::build_external(&files, format)?;
    for n in &built.notes {
        eprintln!("примечание: {n}");
    }
    std::fs::write(dst, &built.bytes)?;
    eprintln!(
        "байт {}  примечаний {}",
        built.bytes.len(),
        built.notes.len()
    );
    Ok(())
}

fn xml_to_configuration(src: &PathBuf, dst: &PathBuf, format: Option<&str>, extension: bool) -> Result<()> {
    // A configuration and an extension share the builder: the dump says which one it is.
    let root = std::fs::read_to_string(src.join("Configuration.xml")).unwrap_or_default();
    let is_ext = root.contains("<ConfigurationExtensionPurpose>") || root.contains("<ObjectBelonging>");
    if is_ext != extension {
        anyhow::bail!(
            "{} - это {}: нужна команда {}",
            src.display(),
            if is_ext { "расширение" } else { "конфигурация" },
            if is_ext { "xml2cfe (edt2cfe)" } else { "xml2cf (edt2cf)" }
        );
    }
    let files = to_bin::files::read_dir(src)?;
    // no format given: the one the dump was written by (its version: 2.22 — 8.5.4, 2.21 — 8.5, older — 8.3)
    let dumped = crate::re!(r#"<MetaDataObject[^>]*\sversion="([\d.]+)""#).captures(&root).map(|c| c[1].to_string()).unwrap_or_default();
    let auto = match dumped.as_str() {
        "2.22" => "854",
        "2.21" => "85",
        _ => "83",
    };
    let (fmt, release) = match format.unwrap_or(auto) {
        f if f.starts_with("8.3.") => ("83".to_string(), f[4..].parse().unwrap_or(27)),
        "8.5.4" | "854" => ("854".to_string(), 27),
        "8.5" | "8.5.1" | "85" => ("85".to_string(), 27),
        f => (f.to_string(), 27),
    };
    let opts = to_bin::cf::ctx::Opts { format: fmt, release };
    let (bytes, notes) = to_bin::cf::build::build_configuration(&files, &opts)?;
    for n in &notes {
        eprintln!("примечание: {n}");
    }
    std::fs::write(dst, &bytes)?;
    eprintln!("байт {}  примечаний {}", bytes.len(), notes.len());
    Ok(())
}

fn xml_to_edt(src: &PathBuf, dst: &PathBuf, base: Option<&str>) -> Result<()> {
    let st = to_edt::driver::xml2edt(src, dst, base)?;
    for l in warn::format(&warn::take(), 3) {
        eprintln!("{l}");
    }
    eprintln!(
        "записано {}  объединено {}  ожидает {:?}  неизвестно {}  ошибки {:?}",
        st.written,
        st.merged,
        st.pending,
        st.unknown.len(),
        st.failed
    );
    if !st.failed.is_empty() {
        std::process::exit(1);
    }
    if !st.pending.is_empty() || !st.unknown.is_empty() {
        // done with losses: code 3 once the run is counted
        LOSSES.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    Ok(())
}

/// The conversion wrote everything it could, but some parts are not converted yet (exit code 3).
static LOSSES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn edt_to_xml(src: &PathBuf, dst: &PathBuf) -> Result<()> {
    let code = edt_to_xml_stats(src, dst)?;
    if code != 0 {
        std::process::exit(code);
    }
    Ok(())
}

/// edt2xml with its report; the exit code it asks for: 0, or 3 when something waits or is unknown.
/// Failed objects are an error.
fn edt_to_xml_stats(src: &PathBuf, dst: &PathBuf) -> Result<i32> {
    let st = crate::from_edt::driver::edt2xml(src, dst)?;
    for l in warn::format(&warn::take(), 3) {
        eprintln!("{l}");
    }
    eprintln!(
        "записано {}  сложено в формы {}  ожидает {:?}  неизвестно {}  ошибки {}",
        st.written,
        st.folded,
        st.pending,
        st.unknown.len(),
        st.failed.len()
    );
    for f in st.failed.iter().take(10) {
        eprintln!("  {f}");
    }
    if !st.failed.is_empty() {
        anyhow::bail!("edt2xml: не удалось объектов: {}", st.failed.len());
    }
    Ok(if !st.pending.is_empty() || !st.unknown.is_empty() { 3 } else { 0 })
}
