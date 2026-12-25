//! Port of tools/edt-xml/project-files.mjs: .project, .settings, DT-INF/PROJECT.PMF.
use crate::common::fs::{read_file, strip_bom};
use crate::common::template::fill;
use crate::common::warn::warn;
use crate::tree::parse;
use anyhow::{Context, Result};
use std::path::Path;

const RUNTIME_FLOOR: &str = "8.3.27";

fn at_least(v: &str, floor: &str) -> String {
    let a: Vec<u32> = v.split('.').map(|x| x.parse().unwrap_or(0)).collect();
    let b: Vec<u32> = floor.split('.').map(|x| x.parse().unwrap_or(0)).collect();
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (
            a.get(i).copied().unwrap_or(0),
            b.get(i).copied().unwrap_or(0),
        );
        if x != y {
            return if x > y { v.into() } else { floor.into() };
        }
    }
    v.into()
}

pub struct Info {
    pub name: String,
    pub extension: bool,
    pub external: bool,
    pub runtime: String,
}

fn doc(dump: &Path, rel: &str) -> Result<parse::Element> {
    parse::parse(&String::from_utf8_lossy(strip_bom(&read_file(dump, rel)?)))
}

pub fn project_info(dump: &Path, externals: &[String]) -> Result<Info> {
    if let Some(first) = externals.first() {
        let d = doc(dump, &format!("{first}.xml"))?;
        let ver = d.attr("version").unwrap_or("");
        return Ok(Info {
            name: first.clone(),
            extension: false,
            external: true,
            runtime: if ver >= "2.22" {
                "8.5.4".into()
            } else if ver >= "2.21" {
                "8.5.1".into()
            } else {
                RUNTIME_FLOOR.into()
            },
        });
    }
    let d = doc(dump, "Configuration.xml")?;
    let root = &d;
    let cls = root
        .children
        .iter()
        .find(|c| c.kid("Properties").is_some())
        .context("no Properties")?;
    let props = cls.kid("Properties").unwrap();
    let mode = props
        .kid("ConfigurationExtensionCompatibilityMode")
        .or(props.kid("CompatibilityMode"))
        .map(|n| n.text.as_str())
        .unwrap_or("");
    let ver = root.attr("version").unwrap_or("");
    let runtime = match mode.strip_prefix("Version") {
        Some(m) if m.starts_with(|c: char| c.is_ascii_digit()) => at_least(
            &m.replace('_', "."),
            // 2.22: the dump of 8.5.4, whose format the project keeps (edt2xml writes 2.22 back)
            if ver >= "2.22" {
                "8.5.4"
            } else if ver >= "2.21" {
                "8.5.1"
            } else {
                RUNTIME_FLOOR
            },
        ),
        _ => "null".into(),
    };
    Ok(Info {
        name: props
            .kid("Name")
            .map(|n| n.text.clone())
            .unwrap_or_default(),
        extension: props.kid("ConfigurationExtensionPurpose").is_some(),
        external: false,
        runtime,
    })
}

pub fn project_files(
    dump: &Path,
    externals: &[String],
    base_project: Option<&str>,
) -> Result<Vec<(String, Vec<u8>)>> {
    let info = project_info(dump, externals)?;
    if info.extension && base_project.is_none() {
        crate::common::warn::warn_file("Configuration.xml");
        warn(
            "guess",
            "extension-base-project",
            "an extension without --base-project: the manifest names no base project",
        );
    }
    let crlf = |l: Vec<String>| (l.join("\r\n") + "\r\n").into_bytes();
    let esc = info.name.replace('&', "&amp;").replace('<', "&lt;");
    let nature = if info.external {
        "V8ExternalObjectsNature"
    } else if info.extension {
        "V8ExtensionNature"
    } else {
        "V8ConfigurationNature"
    };
    let project = fill(
        include_str!("../../templates/edt/.project"),
        &[("name", &esc), ("nature", nature)],
    )?;
    let mut pmf = Vec::new();
    if (info.extension || info.external) && base_project.is_some() {
        pmf.push(format!("Base-Project: {}", base_project.unwrap()));
    }
    pmf.push(format!("Runtime-Version: {}", info.runtime));
    pmf.push("Manifest-Version: 1.0".into());
    Ok(vec![
        (".project".into(), project),
        (
            ".settings/org.eclipse.core.resources.prefs".into(),
            fill(
                include_str!("../../templates/edt/.settings/org.eclipse.core.resources.prefs"),
                &[],
            )?,
        ),
        ("DT-INF/PROJECT.PMF".into(), crlf(pmf)),
    ])
}
