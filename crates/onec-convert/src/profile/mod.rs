//! Platform version profiles. The core is version-independent; each profile carries what differs
//! between platform releases: XML dump format version, binary version stamp, and (later) rule deltas.
use anyhow::{bail, Result};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Profile {
    /// Platform release, e.g. "8.3.25" (the build number does not change formats).
    pub platform: &'static str,
    /// Version attribute of the Configurator XML dump root.
    pub xml_version: &'static str,
    /// Stamp in the binary container's `version` file: {216,0,{80325,0}}.
    pub bin_stamp: u32,
    /// Rule set this profile derives from (None = own rules).
    pub base: Option<&'static str>,
}

pub const PROFILES: &[Profile] = &[
    #[cfg(feature = "p8325")]
    Profile {
        platform: "8.3.25",
        xml_version: "2.18",
        bin_stamp: 80325,
        base: Some("8.3.27"),
    },
    #[cfg(feature = "p8327")]
    Profile {
        platform: "8.3.27",
        xml_version: "2.20",
        bin_stamp: 80327,
        base: None,
    },
    #[cfg(feature = "p8501")]
    Profile {
        platform: "8.5.1",
        xml_version: "2.21",
        bin_stamp: 80501,
        base: None,
    },
    #[cfg(feature = "p8504")]
    Profile {
        platform: "8.5.4",
        xml_version: "2.22",
        bin_stamp: 80504,
        base: None,
    },
];

/// "8.3.25.1394" / "8.3.25" / "Version8_3_25" -> profile.
pub fn by_platform(v: &str) -> Result<Profile> {
    let v = v.trim_start_matches("Version").replace('_', ".");
    let key: Vec<&str> = v.split('.').take(3).collect();
    let key = key.join(".");
    match PROFILES.iter().find(|p| p.platform == key) {
        Some(p) => Ok(*p),
        None => bail!(
            "no profile for platform {v}; available: {}",
            PROFILES
                .iter()
                .map(|p| p.platform)
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

pub fn by_bin_stamp(s: u32) -> Option<Profile> {
    PROFILES.iter().find(|p| p.bin_stamp == s).copied()
}
pub fn by_xml_version(s: &str) -> Option<Profile> {
    PROFILES.iter().find(|p| p.xml_version == s).copied()
}

/// Detects the profile of an input: binary file, XML dump folder, or EDT project folder.
pub fn detect(input: &Path) -> Result<Option<Profile>> {
    if input.is_file() {
        let c = crate::container::format::Container::parse(&std::fs::read(input)?)?;
        let Some(e) = c.entries.iter().find(|e| e.name == "version") else {
            return Ok(None);
        };
        let body = crate::container::format::inflate(&e.data).unwrap_or_else(|| e.data.clone());
        let t = String::from_utf8_lossy(&body);
        let stamp = crate::re!(r"\{\d+,\d+,\s*\{(\d+),")
            .captures(&t)
            .and_then(|c| c[1].parse().ok());
        return Ok(stamp.and_then(by_bin_stamp));
    }
    let pmf = input.join("DT-INF/PROJECT.PMF");
    if pmf.exists() {
        let t = std::fs::read_to_string(pmf)?;
        if let Some(c) = crate::re!(r"Runtime-Version:\s*(\S+)")
            .captures(&t)
        {
            return Ok(by_platform(&c[1]).ok());
        }
        return Ok(None);
    }
    // XML dump: version attribute of Configuration.xml or of a root descriptor.
    for e in std::fs::read_dir(input)? {
        let p = e?.path();
        if p.extension().is_some_and(|x| x == "xml")
            && p.file_name().is_some_and(|n| n != "ConfigDumpInfo.xml")
        {
            let head: String = String::from_utf8_lossy(&std::fs::read(&p)?)
                .chars()
                .take(2048)
                .collect();
            if let Some(c) = crate::re!(r#"<MetaDataObject\b[^>]*\bversion="([^"]+)""#)
                .captures(&head)
            {
                return Ok(by_xml_version(&c[1]));
            }
        }
    }
    Ok(None)
}
