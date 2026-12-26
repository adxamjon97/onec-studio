//! Named workspaces: a configuration dump on disk, optionally tied to a work copy of an infobase.
//! Stored in `$ONEC_WORK/workspaces.json` (default `~/.cache/onec-mod/work`); changed under a lock, since
//! several MCP server processes may share it.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, bail};
use serde::{Deserialize, Serialize};

use crate::dump::Dump;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Workspace {
    /// Folder with Configuration.xml
    pub src: PathBuf,
    /// Work copy of the infobase (F2); None = read-only dump, nothing can be applied
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub infobase: Option<PathBuf>,
    /// Name of the source infobase in ibases.v8i, for information only
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

pub struct Registry {
    file: PathBuf,
}

pub fn default_root() -> PathBuf {
    if let Some(p) = std::env::var_os("ONEC_WORK") {
        return PathBuf::from(p);
    }
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .unwrap_or_else(std::env::temp_dir);
    base.join("onec-mod").join("work")
}

fn check_name(name: &str) -> Result<()> {
    if name.is_empty()
        || name.len() > 80
        || !name
            .chars()
            .all(|c| c.is_alphanumeric() || "-_ ".contains(c))
    {
        bail!("workspace name: letters, digits, space, '-' or '_', up to 80 chars");
    }
    Ok(())
}

impl Registry {
    pub fn new(root: &Path) -> Self {
        Self {
            file: root.join("workspaces.json"),
        }
    }

    pub fn all(&self) -> Result<BTreeMap<String, Workspace>> {
        if !self.file.exists() {
            return Ok(BTreeMap::new());
        }
        let s = fs::read_to_string(&self.file)
            .with_context(|| format!("read {}", self.file.display()))?;
        Ok(serde_json::from_str(&s)?)
    }

    /// Reads the registry, lets `f` change it and writes it back, all under a lock on
    /// `.workspaces.json.lock`: several MCP servers may run at once, and the re-read under the lock keeps
    /// a workspace another one attached in between. The new text goes through a temporary file of this
    /// process. A broken registry is an error, not an empty one, so nothing is wiped out.
    fn update(&self, f: impl FnOnce(&mut BTreeMap<String, Workspace>)) -> Result<()> {
        onec_core::fsutil::locked(&self.file, || -> Result<()> {
            let mut all = self.all()?;
            f(&mut all);
            onec_core::fsutil::write_atomic(
                &self.file,
                serde_json::to_string_pretty(&all)?.as_bytes(),
            )
            .with_context(|| format!("write {}", self.file.display()))
        })
        .with_context(|| format!("lock {}", self.file.display()))?
    }

    /// Register an existing dump folder (read-only workspace).
    pub fn attach(&self, name: &str, src: &Path) -> Result<Workspace> {
        check_name(name)?;
        let src = src
            .canonicalize()
            .with_context(|| format!("no such folder: {}", src.display()))?;
        Dump::open(&src)?;
        let ws = Workspace {
            src,
            infobase: None,
            source: None,
        };
        self.update(|all| {
            all.insert(name.to_string(), ws.clone());
        })?;
        Ok(ws)
    }

    pub fn get(&self, name: &str) -> Result<Workspace> {
        self.all()?.remove(name).ok_or_else(|| {
            anyhow!("no workspace {name:?}; call workspace_list or workspace_attach")
        })
    }

    pub fn dump(&self, name: &str) -> Result<Dump> {
        Dump::open(self.get(name)?.src)
    }
}
