//! Values shared by the site client, the store, the CLI and the window. All are JSON-ready.

use serde::{Deserialize, Serialize};

/// A product (the site calls it a project): platform, EDT, a configuration...
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Product {
    /// The site's short id, used in URLs: `Platform83`, `DevelopmentTools10`, ...
    pub nick: String,
    pub name: String,
    /// Latest version and its date, when the overview shows them.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub latest: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub date: String,
    /// What kind of thing it is, guessed from the nick and name.
    pub kind: Kind,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Platform,
    Edt,
    Config,
    #[default]
    Other,
}

impl Kind {
    pub fn guess(nick: &str, name: &str) -> Kind {
        let (n, t) = (nick.to_lowercase(), name.to_lowercase());
        if n.starts_with("platform") || t.contains("технологическая платформа") {
            Kind::Platform
        } else if n.starts_with("developmenttools") || t.contains("development tools") || t.contains("edt") {
            Kind::Edt
        } else if t.contains("редакция") || t.contains("управление") || t.contains("бухгалтерия") || t.contains("зарплата") || t.contains("конфигурац") {
            Kind::Config
        } else {
            Kind::Other
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Release {
    pub version: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub date: String,
    /// Other cells of the row (e.g. the minimal platform), joined, for display only.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

/// One file of a release, as listed on its page.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FileEntry {
    /// The site's `path` parameter; identifies the file.
    pub path: String,
    /// The file name, taken from the end of `path`.
    pub name: String,
    /// The link text (a human description).
    pub title: String,
    /// Section heading above the link, when the page has one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub section: String,
}

/// A file that 1C_Loader has downloaded.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Downloaded {
    pub nick: String,
    pub version: String,
    pub path: String,
    pub file: String,
    pub size: u64,
    pub at: String,
}

/// Something found on this computer.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LocalItem {
    pub kind: Kind,
    /// Platform: "1cv8"; EDT: "1C:EDT"; configuration: its template folder (e.g. "Trade").
    pub name: String,
    pub version: String,
    pub location: String,
    /// installed | template | downloaded
    pub source: String,
}

/// A release next to what is local: the line the CLI and window show.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ReleaseStatus {
    #[serde(flatten)]
    pub release: Release,
    pub installed: bool,
    pub downloaded: bool,
    /// Newer than everything local of this product.
    pub newer: bool,
}
