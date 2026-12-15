//! Where the site password is kept. Reading order:
//!
//! 1. `ONEC_LOADER_PASSWORD` (scripts and CI);
//! 2. the OS keyring (Secret Service on Linux, Credential Manager on Windows, Keychain on macOS),
//!    service "1C_Loader", name = login;
//! 3. `auth.json` in the data folder, encrypted with ChaCha20-Poly1305. Its key is derived from
//!    this machine's id, the OS user name and a random salt, so a copy of the file on another
//!    machine or account does not open. This guards against a casual look and a copied folder,
//!    not against someone who is logged in as you on this machine: the keyring is stronger.
//!
//! Saving goes to the keyring; to `auth.json` when the keyring fails, in portable mode, or when
//! `ONEC_LOADER_NO_KEYRING=1` (tests). Settings/catalog JSON never hold the password.

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use chacha20poly1305::aead::rand_core::RngCore;
use chacha20poly1305::aead::{Aead, KeyInit, OsRng};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

const SERVICE: &str = "1C_Loader";
/// The keyring service before the rename; read once, then moved to [`SERVICE`].
const OLD_SERVICE: &str = "1C_get";
const LABEL: &[u8] = b"1C_Loader/auth/v1";
const OLD_LABEL: &[u8] = b"1C_get/auth/v1";
pub const AUTH_FILE: &str = "auth.json";

/// What happened to the password on sign-in.
#[derive(Clone, Debug, PartialEq)]
pub enum Saved {
    /// Not asked to remember.
    No,
    Keyring,
    /// In the encrypted `auth.json`; the text says why not in the keyring.
    File(String),
    /// Nowhere: the reason.
    Failed(String),
}

impl Saved {
    pub fn remembered(&self) -> bool {
        matches!(self, Saved::Keyring | Saved::File(_))
    }

    /// A line for the user when the result is not the plain keyring case.
    pub fn warning(&self) -> Option<String> {
        match self {
            Saved::No | Saved::Keyring => None,
            Saved::File(why) => Some(format!("пароль сохранён в зашифрованном файле {AUTH_FILE} ({why}); хранилище ОС надёжнее")),
            Saved::Failed(e) => Some(format!("пароль не сохранён: {e}")),
        }
    }
}

fn keyring_off() -> bool {
    crate::env("NO_KEYRING").is_some_and(|v| !v.is_empty() && v != "0")
}

fn entry(login: &str) -> Result<keyring::Entry, String> {
    entry_in(SERVICE, login)
}

fn entry_in(service: &str, login: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(service, login).map_err(|e| format!("хранилище паролей ОС недоступно: {e}"))
}

/// Saves the password: keyring first, `auth.json` in `dir` when the keyring is not to be used
/// (`portable`) or fails.
pub fn save(dir: &Path, login: &str, password: &str, portable: bool) -> Saved {
    let why = if portable {
        "переносной режим".to_string()
    } else if keyring_off() {
        "ONEC_LOADER_NO_KEYRING".to_string()
    } else {
        match entry(login).and_then(|e| e.set_password(password).map_err(|e| format!("хранилище паролей ОС: {e}"))) {
            Ok(()) => {
                let _ = std::fs::remove_file(dir.join(AUTH_FILE));
                return Saved::Keyring;
            }
            Err(e) => e,
        }
    };
    match write_file(dir, login, password) {
        Ok(()) => Saved::File(why),
        Err(e) => Saved::Failed(format!("{why}; файл {AUTH_FILE}: {e}")),
    }
}

/// The password from the environment, the keyring or `auth.json`, if any.
pub fn load(dir: &Path, login: &str) -> Option<String> {
    if let Some(p) = crate::env("PASSWORD")
        && !p.is_empty()
    {
        return Some(p);
    }
    if !keyring_off() {
        if let Some(p) = entry(login).ok().and_then(|e| e.get_password().ok()) {
            return Some(p);
        }
        // Saved by 1C_get (before the rename): move it to the new service.
        if let Some(old) = entry_in(OLD_SERVICE, login).ok()
            && let Ok(p) = old.get_password()
        {
            if entry(login).and_then(|e| e.set_password(&p).map_err(|e| e.to_string())).is_ok() {
                let _ = old.delete_credential();
            }
            return Some(p);
        }
    }
    read_file(dir, login)
}

/// Removes the password from both the keyring and `auth.json`.
pub fn delete(dir: &Path, login: &str) -> Result<(), String> {
    let file = dir.join(AUTH_FILE);
    if file.exists() {
        std::fs::remove_file(&file).map_err(|e| format!("не удалось удалить {AUTH_FILE}: {e}"))?;
    }
    if keyring_off() || login.is_empty() {
        return Ok(());
    }
    match entry(login)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(format!("не удалось удалить пароль из хранилища ОС: {e}")),
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AuthFile {
    pub v: u32,
    pub login: String,
    pub salt: String,
    pub nonce: String,
    pub data: String,
}

fn key(label: &[u8], machine: &str, user: &str, salt: &[u8]) -> Key {
    let mut h = Sha256::new();
    h.update(label);
    for part in [machine.as_bytes(), user.as_bytes(), salt] {
        h.update((part.len() as u32).to_le_bytes());
        h.update(part);
    }
    h.finalize()
}

/// Encrypts with an explicit machine id and user (the public pair is for tests).
pub fn encrypt(login: &str, password: &str, machine: &str, user: &str) -> AuthFile {
    encrypt_with(LABEL, login, password, machine, user)
}

fn encrypt_with(label: &[u8], login: &str, password: &str, machine: &str, user: &str) -> AuthFile {
    let mut salt = [0u8; 16];
    OsRng.fill_bytes(&mut salt);
    let mut nonce = [0u8; 12];
    OsRng.fill_bytes(&mut nonce);
    let cipher = ChaCha20Poly1305::new(&key(label, machine, user, &salt));
    let data = cipher.encrypt(Nonce::from_slice(&nonce), password.as_bytes()).expect("chacha20poly1305 encrypt");
    AuthFile { v: 1, login: login.into(), salt: B64.encode(salt), nonce: B64.encode(nonce), data: B64.encode(data) }
}

/// `None` when the file was made on another machine or account, or is damaged.
pub fn decrypt(f: &AuthFile, machine: &str, user: &str) -> Option<String> {
    decrypt_any(f, machine, user).map(|(p, _)| p)
}

/// The password and whether the file still uses the old (1C_get) key label.
fn decrypt_any(f: &AuthFile, machine: &str, user: &str) -> Option<(String, bool)> {
    decrypt_with(f, LABEL, machine, user).map(|p| (p, false)).or_else(|| decrypt_with(f, OLD_LABEL, machine, user).map(|p| (p, true)))
}

fn decrypt_with(f: &AuthFile, label: &[u8], machine: &str, user: &str) -> Option<String> {
    if f.v != 1 {
        return None;
    }
    let salt = B64.decode(&f.salt).ok()?;
    let nonce = B64.decode(&f.nonce).ok()?;
    if nonce.len() != 12 {
        return None;
    }
    let data = B64.decode(&f.data).ok()?;
    let plain = ChaCha20Poly1305::new(&key(label, machine, user, &salt)).decrypt(Nonce::from_slice(&nonce), data.as_ref()).ok()?;
    String::from_utf8(plain).ok()
}

fn write_file(dir: &Path, login: &str, password: &str) -> std::io::Result<()> {
    let f = encrypt(login, password, &machine_id(), &os_user());
    let path = dir.join(AUTH_FILE);
    let tmp = dir.join(format!(".{AUTH_FILE}.tmp"));
    let _ = std::fs::remove_file(&tmp);
    {
        let mut o = std::fs::OpenOptions::new();
        o.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
        let mut file = o.open(&tmp)?;
        std::io::Write::write_all(&mut file, &serde_json::to_vec_pretty(&f)?)?;
        file.sync_all()?;
    }
    std::fs::rename(tmp, path)
}

/// The saved password for `login`, if `auth.json` exists, is for this login and opens here.
pub fn read_file(dir: &Path, login: &str) -> Option<String> {
    let f: AuthFile = serde_json::from_slice(&std::fs::read(auth_path(dir)).ok()?).ok()?;
    if f.login != login {
        return None;
    }
    let (p, old) = decrypt_any(&f, &machine_id(), &os_user())?;
    if old {
        // Written by 1C_get: re-encrypt under the new label.
        let _ = write_file(dir, login, &p);
    }
    Some(p)
}

pub fn auth_path(dir: &Path) -> PathBuf {
    dir.join(AUTH_FILE)
}

/// True when `auth.json` exists but does not open here (another machine or account).
pub fn file_unreadable(dir: &Path, login: &str) -> bool {
    auth_path(dir).exists() && read_file(dir, login).is_none()
}

pub fn os_user() -> String {
    ["USER", "USERNAME", "LOGNAME"]
        .iter()
        .find_map(|v| std::env::var(v).ok().filter(|s| !s.is_empty()))
        .unwrap_or_else(|| dirs::home_dir().unwrap_or_default().display().to_string())
}

fn trimmed(s: String) -> Option<String> {
    let s = s.trim().to_string();
    (!s.is_empty()).then_some(s)
}

fn command(cmd: &str, args: &[&str]) -> Option<String> {
    let o = std::process::Command::new(cmd).args(args).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

pub fn machine_id() -> String {
    let id = if cfg!(windows) {
        command("reg", &["query", r"HKLM\SOFTWARE\Microsoft\Cryptography", "/v", "MachineGuid"])
            .and_then(|o| o.lines().find(|l| l.contains("MachineGuid")).and_then(|l| l.split_whitespace().last().map(String::from)))
    } else if cfg!(target_os = "macos") {
        command("ioreg", &["-rd1", "-c", "IOPlatformExpertDevice"]).and_then(|o| {
            o.lines().find(|l| l.contains("IOPlatformUUID")).and_then(|l| l.split('"').nth(3).map(String::from))
        })
    } else {
        ["/etc/machine-id", "/var/lib/dbus/machine-id"].iter().find_map(|p| std::fs::read_to_string(p).ok().and_then(trimmed))
    };
    id.and_then(trimmed)
        .or_else(|| std::env::var("HOSTNAME").ok().and_then(trimmed))
        .or_else(|| std::fs::read_to_string("/etc/hostname").ok().and_then(trimmed))
        .or_else(|| std::env::var("COMPUTERNAME").ok().and_then(trimmed))
        .or_else(|| command("hostname", &[]).and_then(trimmed))
        .unwrap_or_else(|| "unknown".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_wrong_machine() {
        let f = encrypt("demo", "s3cret-пароль", "machine-a", "alice");
        assert_eq!(decrypt(&f, "machine-a", "alice").as_deref(), Some("s3cret-пароль"));
        assert_eq!(decrypt(&f, "machine-b", "alice"), None);
        assert_eq!(decrypt(&f, "machine-a", "bob"), None);
        let mut bad = f.clone();
        bad.data = B64.encode(b"garbage-garbage-garbage");
        assert_eq!(decrypt(&bad, "machine-a", "alice"), None);
        bad = f.clone();
        bad.nonce = "AAAA".into();
        assert_eq!(decrypt(&bad, "machine-a", "alice"), None);
        // Fresh salt and nonce each time.
        assert_ne!(encrypt("demo", "x", "m", "u"), encrypt("demo", "x", "m", "u"));
    }

    #[test]
    fn file_has_no_plaintext_and_is_private() {
        let tmp = tempfile::tempdir().unwrap();
        write_file(tmp.path(), "demo", "VeryPlainPassword").unwrap();
        let raw = std::fs::read_to_string(tmp.path().join(AUTH_FILE)).unwrap();
        assert!(!raw.contains("VeryPlainPassword") && raw.contains("\"login\": \"demo\""), "{raw}");
        assert!(!tmp.path().join(format!(".{AUTH_FILE}.tmp")).exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(tmp.path().join(AUTH_FILE)).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        assert_eq!(read_file(tmp.path(), "demo").as_deref(), Some("VeryPlainPassword"));
        assert_eq!(read_file(tmp.path(), "other"), None);
        // Overwrite keeps working (atomic replace).
        write_file(tmp.path(), "demo", "second").unwrap();
        assert_eq!(read_file(tmp.path(), "demo").as_deref(), Some("second"));
    }

    #[test]
    fn old_1c_get_file_opens_and_is_re_encrypted() {
        let tmp = tempfile::tempdir().unwrap();
        let old = encrypt_with(OLD_LABEL, "demo", "старый", &machine_id(), &os_user());
        assert_eq!(decrypt_with(&old, LABEL, &machine_id(), &os_user()), None, "labels differ");
        std::fs::write(tmp.path().join(AUTH_FILE), serde_json::to_vec(&old).unwrap()).unwrap();
        assert_eq!(read_file(tmp.path(), "demo").as_deref(), Some("старый"));
        let now: AuthFile = serde_json::from_slice(&std::fs::read(tmp.path().join(AUTH_FILE)).unwrap()).unwrap();
        assert_ne!(now, old);
        assert_eq!(decrypt_any(&now, &machine_id(), &os_user()), Some(("старый".to_string(), false)), "now under the new label");
    }

    #[test]
    fn copied_file_does_not_open() {
        let tmp = tempfile::tempdir().unwrap();
        let f = encrypt("demo", "pw", "another-machine", &os_user());
        std::fs::write(tmp.path().join(AUTH_FILE), serde_json::to_vec(&f).unwrap()).unwrap();
        assert_eq!(read_file(tmp.path(), "demo"), None);
        assert!(file_unreadable(tmp.path(), "demo"));
    }
}
