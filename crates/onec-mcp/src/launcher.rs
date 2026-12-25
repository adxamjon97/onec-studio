//! Launcher tools: the user's infobase list (ibases.v8i) and installed platforms, on top of
//! onec-core. Same behaviour as the former Python `onec-mod-mcp`.

use std::path::PathBuf;
use std::sync::Arc;

use onec_core::{Mode, Platform};
use serde_json::{Value, json};

/// Starts a command line and returns the process id. Replaced in tests.
pub type Spawner = Arc<dyn Fn(&[String]) -> Result<u32, String> + Send + Sync>;

#[derive(Clone)]
pub struct Launcher {
    /// ibases.v8i; None = $ONEC_IBASES, else the platform default
    pub ibases: Option<PathBuf>,
    /// folders with one sub-folder per installed version
    pub roots: Vec<PathBuf>,
    pub spawn: Spawner,
}

impl Default for Launcher {
    fn default() -> Self {
        Self {
            ibases: None,
            roots: onec_core::default_roots(),
            spawn: Arc::new(|cmd| {
                let look = onec_core::look_env(onec_core::Look::Dark, true, 100, false, None);
                onec_core::spawn(cmd, &look).map(|c| c.id())
            }),
        }
    }
}

fn opt(s: &str) -> Value {
    if s.is_empty() { Value::Null } else { json!(s) }
}

impl Launcher {
    fn ibases_path(&self) -> PathBuf {
        self.ibases
            .clone()
            .or_else(|| std::env::var_os("ONEC_IBASES").map(PathBuf::from))
            .unwrap_or_else(onec_core::default_ibases)
    }

    fn platforms(&self) -> Vec<Platform> {
        onec_core::find_platforms(&self.roots)
    }

    /// Infobases; `query` filters by name or folder (case-insensitive).
    pub fn list_infobases(&self, query: &str) -> Result<Value, String> {
        let platforms = self.platforms();
        let q = query.to_lowercase();
        let rows: Vec<Value> = onec_core::parse_ibases(&self.ibases_path())?
            .into_iter()
            .filter(|b| b.name.to_lowercase().contains(&q) || b.folder.to_lowercase().contains(&q))
            .map(|b| {
                json!({
                    "name": b.name,
                    "folder": b.folder,
                    "connect": b.connect,
                    "wanted_version": opt(&b.version),
                    "platform": onec_core::pick_platform(&platforms, &b.version).map(Platform::version_text),
                    "client": b.app,
                    "additional_parameters": b.params,
                })
            })
            .collect();
        Ok(Value::Array(rows))
    }

    pub fn list_platforms(&self) -> Value {
        Value::Array(
            self.platforms()
                .iter()
                .map(|p| json!({"version": p.version_text(), "exe": p.exe, "has_ibcmd": p.has_ibcmd()}))
                .collect(),
        )
    }

    pub fn launch(&self, name: &str, mode: &str, user: &str) -> Result<Value, String> {
        let mode = match mode {
            "" | "enterprise" => Mode::Enterprise,
            "designer" => Mode::Designer,
            m => return Err(format!("mode must be enterprise or designer, got {m:?}")),
        };
        let ib = onec_core::parse_ibases(&self.ibases_path())?
            .into_iter()
            .find(|b| b.name == name)
            .ok_or_else(|| format!("infobase not found: {name:?}; call list_infobases first"))?;
        let platforms = self.platforms();
        let p = onec_core::pick_platform(&platforms, &ib.version).ok_or_else(|| {
            let v = if ib.version.is_empty() {
                "any"
            } else {
                &ib.version
            };
            format!("no installed platform matches {v:?}")
        })?;
        let mut ib = ib;
        if mode == Mode::Enterprise {
            ib.params = onec_core::taxi_kiosk(&ib.params); // never the 8.5 interface
        }
        let cmd = onec_core::build_command(p, &ib, mode, user)?;
        let pid = (self.spawn)(&cmd)?;
        let mode = if mode == Mode::Designer {
            "designer"
        } else {
            "enterprise"
        };
        Ok(json!({"started": true, "pid": pid, "platform": p.version_text(), "mode": mode}))
    }

    pub fn add_infobase(
        &self,
        name: &str,
        folder_path: &str,
        server: &str,
        server_base: &str,
        group: &str,
    ) -> Result<Value, String> {
        let conn = onec_core::connect_string(folder_path, server, server_base)?;
        let folder = format!("/{}", group.trim_matches('/'));
        let fields = [
            ("Connect", conn.as_str()),
            ("Folder", &folder),
            ("External", "0"),
            ("App", "Auto"),
        ];
        onec_core::save_infobase(&self.ibases_path(), name, &fields, true)?;
        Ok(json!({"added": name, "connect": conn}))
    }

    pub fn set_launch_settings(
        &self,
        name: &str,
        platform_version: &str,
        client: &str,
    ) -> Result<Value, String> {
        let v = platform_version.trim();
        if !v.chars().all(|c| c.is_ascii_digit() || c == '.') {
            return Err(format!(
                "platform_version must be digits and dots like 8.5 or 8.5.4.2072, got {v:?}"
            ));
        }
        let client = if client.is_empty() { "Auto" } else { client };
        if !["Auto", "ThinClient", "ThickClient"].contains(&client) {
            return Err(format!(
                "client must be Auto, ThinClient or ThickClient, got {client:?}"
            ));
        }
        onec_core::save_infobase(
            &self.ibases_path(),
            name,
            &[("Version", v), ("App", client)],
            false,
        )?;
        Ok(json!({"saved": name, "platform_version": opt(v), "client": client}))
    }
}
