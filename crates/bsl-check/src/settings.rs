//! Settings of the rules from `.bsl-language-server.json`, as BSL Language Server reads them:
//! `diagnostics.mode` (on, off, all, only, except) and `diagnostics.parameters` (a rule: `false` off,
//! `true` on, an object on with its parameters). One set for the whole run ([`set`]).
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, RwLock};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// Rules on by default, and those the parameters turn on.
    #[default]
    On,
    Off,
    /// Every rule, except those set to `false`.
    All,
    /// Only the rules named in the parameters.
    Only,
    /// Every rule on by default, except those named.
    Except,
}

#[derive(Clone, Debug, Default)]
pub struct Settings {
    pub mode: Mode,
    pub rules: Map<String, Value>,
    /// The file the settings came from.
    pub file: Option<PathBuf>,
}

pub const FILE: &str = ".bsl-language-server.json";

impl Settings {
    pub fn from_json(text: &str) -> Result<Settings, String> {
        let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
        let d = v.get("diagnostics");
        let mode = match d.and_then(|d| d.get("mode")).and_then(Value::as_str).unwrap_or("on").to_lowercase().as_str() {
            "on" => Mode::On,
            "off" => Mode::Off,
            "all" => Mode::All,
            "only" => Mode::Only,
            "except" => Mode::Except,
            m => return Err(format!("diagnostics.mode: неизвестный режим {m:?}")),
        };
        let rules = d.and_then(|d| d.get("parameters")).and_then(Value::as_object).cloned().unwrap_or_default();
        Ok(Settings { mode, rules, file: None })
    }

    pub fn read(file: &Path) -> Result<Settings, String> {
        let t = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let mut s = Settings::from_json(&t).map_err(|e| format!("{}: {e}", file.display()))?;
        s.file = Some(file.to_path_buf());
        Ok(s)
    }

    /// `.bsl-language-server.json` in `start` (a folder or a file's folder) or the nearest folder above.
    pub fn find(start: &Path) -> Option<PathBuf> {
        let start = if start.is_dir() { start } else { start.parent()? };
        start.ancestors().map(|d| d.join(FILE)).find(|f| f.is_file())
    }

    /// Is the rule on, given whether it is on by default?
    pub fn on(&self, key: &str, default_on: bool) -> bool {
        let v = self.rules.get(key);
        let named_on = match v {
            Some(Value::Bool(b)) => Some(*b),
            Some(Value::Object(_)) => Some(true),
            _ => None,
        };
        match self.mode {
            Mode::Off => false,
            Mode::On => named_on.unwrap_or(default_on),
            Mode::All => named_on != Some(false),
            Mode::Only => named_on == Some(true),
            Mode::Except => v.is_none() && default_on,
        }
    }

    /// A parameter of a rule, if set.
    pub fn param(&self, key: &str, name: &str) -> Option<&Value> {
        self.rules.get(key)?.get(name)
    }
}

static CUR: LazyLock<RwLock<Arc<Settings>>> = LazyLock::new(Default::default);

/// Settings for the rules from now on (the default: BSL LS defaults).
pub fn set(s: Settings) {
    *CUR.write().unwrap() = Arc::new(s);
}

pub fn current() -> Arc<Settings> {
    CUR.read().unwrap().clone()
}

/// Is the rule on in the current settings?
pub fn on(key: &str, default_on: bool) -> bool {
    current().on(key, default_on)
}

/// A number parameter of a rule (`default` when not set). A string number is taken too.
pub fn int(key: &str, name: &str, default: usize) -> usize {
    let s = current();
    match s.param(key, name) {
        Some(Value::Number(n)) => n.as_u64().map(|n| n as usize).unwrap_or(default),
        Some(Value::String(t)) => t.trim().parse().unwrap_or(default),
        _ => default,
    }
}

/// A list parameter written as text with commas (`"-1,0,1"`), or `default`.
pub fn list(key: &str, name: &str, default: &[&str]) -> Vec<String> {
    match current().param(key, name) {
        Some(Value::String(t)) => t.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect(),
        _ => default.iter().map(|x| x.to_string()).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_and_parameters() {
        let s = Settings::from_json(r#"{"diagnostics":{"mode":"on","parameters":{"Typo":false,"MethodSize":{"maxMethodSize":40},"X":true}}}"#).unwrap();
        assert!(!s.on("Typo", true));
        assert!(s.on("MethodSize", true));
        assert!(s.on("X", false));
        assert!(s.on("Y", true) && !s.on("Z", false));
        assert_eq!(s.param("MethodSize", "maxMethodSize").and_then(Value::as_u64), Some(40));
        let o = Settings::from_json(r#"{"diagnostics":{"mode":"only","parameters":{"A":true,"B":false}}}"#).unwrap();
        assert!(o.on("A", false) && !o.on("B", true) && !o.on("C", true));
        let e = Settings::from_json(r#"{"diagnostics":{"mode":"except","parameters":{"A":true}}}"#).unwrap();
        assert!(!e.on("A", true) && e.on("C", true) && !e.on("D", false));
        let a = Settings::from_json(r#"{"diagnostics":{"mode":"all","parameters":{"A":false}}}"#).unwrap();
        assert!(!a.on("A", true) && a.on("D", false));
        assert!(Settings::from_json(r#"{}"#).unwrap().on("D", true));
    }
}
