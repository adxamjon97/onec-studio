//! `1cv8.efd` — the package a 1C configuration distribution's setup unpacks into the templates
//! folder (`tmplts`). Read here without running setup.exe. The format, as found in real
//! distributions (checked on a 1C demo 2.0.0.21 package: every size adds up to the byte):
//!
//! ```text
//! raw deflate ( u32 version = 1
//!               u32 N; N language blocks: u32 block size (itself included),
//!                   strings lang, name, vendor, readme  (string = u32 UTF-16 units + UTF-16LE)
//!               u32 M; M file entries: u32 entry size (itself included), string path,
//!                   u64 FILETIME, u32 offset, u32 size   (offset into the data area)
//!               data area: the files, back to back )
//! ```
//!
//! Paths are relative to `tmplts` with `\`, e.g. `1c\Trade\11_5_20_84\1cv8.cf`.
//! The stream is read once, front to back, so packages of any size need little memory.

use flate2::read::DeflateDecoder;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct Lang {
    pub lang: String,
    pub name: String,
    pub vendor: String,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct Entry {
    /// As stored, with `\`.
    pub path: String,
    pub offset: u64,
    pub size: u64,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct Header {
    pub langs: Vec<Lang>,
    pub files: Vec<Entry>,
}

impl Header {
    /// Name and vendor, Russian first.
    pub fn title(&self) -> (String, String) {
        let l = self.langs.iter().find(|l| l.lang == "ru" && !l.name.is_empty()).or_else(|| self.langs.iter().find(|l| !l.name.is_empty()));
        l.map(|l| (l.name.clone(), l.vendor.clone())).unwrap_or_default()
    }

    /// Top folders the package fills: `1c\Trade\11_5_20_84` and the like (the parent of each file).
    pub fn folders(&self) -> Vec<String> {
        let mut v: Vec<String> = self.files.iter().filter_map(|f| f.path.rsplit_once('\\').map(|(d, _)| d.to_string())).collect();
        v.sort();
        v.dedup();
        v
    }

    pub fn total(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }
}

fn bad(msg: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("1cv8.efd: {}", msg.into()))
}

struct Reader<R: Read> {
    r: R,
    pos: u64,
}

impl<R: Read> Reader<R> {
    fn bytes(&mut self, n: usize) -> io::Result<Vec<u8>> {
        let mut b = vec![0; n];
        self.r.read_exact(&mut b).map_err(|e| if e.kind() == io::ErrorKind::UnexpectedEof { bad("файл обрывается") } else { e })?;
        self.pos += n as u64;
        Ok(b)
    }
    fn u32(&mut self) -> io::Result<u32> {
        Ok(u32::from_le_bytes(self.bytes(4)?.try_into().unwrap()))
    }
    fn skip(&mut self, n: u64) -> io::Result<()> {
        let got = io::copy(&mut (&mut self.r).take(n), &mut io::sink())?;
        self.pos += got;
        if got != n { Err(bad("файл обрывается")) } else { Ok(()) }
    }
}

fn utf16(b: &[u8], at: &mut usize) -> io::Result<String> {
    let n = u32::from_le_bytes(b.get(*at..*at + 4).ok_or_else(|| bad("строка"))?.try_into().unwrap()) as usize;
    *at += 4;
    let raw = b.get(*at..*at + 2 * n).ok_or_else(|| bad("строка"))?;
    *at += 2 * n;
    let units: Vec<u16> = raw.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    Ok(String::from_utf16_lossy(&units))
}

fn header<R: Read>(r: &mut Reader<R>) -> io::Result<Header> {
    if r.u32()? != 1 {
        return Err(bad("неизвестная версия формата"));
    }
    let mut h = Header::default();
    let nl = r.u32()?;
    if nl > 1000 {
        return Err(bad("не похоже на пакет шаблонов"));
    }
    for _ in 0..nl {
        let size = r.u32()? as usize;
        let b = r.bytes(size.checked_sub(4).ok_or_else(|| bad("блок языка"))?)?;
        let mut at = 0;
        let lang = utf16(&b, &mut at)?;
        let name = utf16(&b, &mut at).unwrap_or_default();
        let vendor = utf16(&b, &mut at).unwrap_or_default();
        h.langs.push(Lang { lang, name, vendor });
    }
    let nf = r.u32()?;
    if nf > 1_000_000 {
        return Err(bad("слишком много файлов"));
    }
    for _ in 0..nf {
        let size = r.u32()? as usize;
        let b = r.bytes(size.checked_sub(4).ok_or_else(|| bad("запись файла"))?)?;
        let mut at = 0;
        let path = utf16(&b, &mut at)?;
        let rest = &b[at..];
        // u64 time, then offset and size: u32 each as seen; u64 each in a larger layout.
        let (offset, size) = match rest.len() {
            16 => (u32::from_le_bytes(rest[8..12].try_into().unwrap()) as u64, u32::from_le_bytes(rest[12..16].try_into().unwrap()) as u64),
            24 => (u64::from_le_bytes(rest[8..16].try_into().unwrap()), u64::from_le_bytes(rest[16..24].try_into().unwrap())),
            n => return Err(bad(format!("запись файла {path}: {n} байт после имени"))),
        };
        h.files.push(Entry { path, offset, size });
    }
    Ok(h)
}

/// Only the header (names, vendors, file list), reading as little as needed.
pub fn read_header(efd: impl Read) -> io::Result<Header> {
    header(&mut Reader { r: DeflateDecoder::new(efd), pos: 0 })
}

/// `1c\Trade\11_5_20_84\1cv8.cf` → `<root>/1c/Trade/11_5_20_84/1cv8.cf`; refuses anything that
/// could leave `root` (`..`, absolute paths, drive letters).
pub fn target(root: &Path, stored: &str) -> io::Result<PathBuf> {
    let rel = PathBuf::from(stored.replace('\\', "/"));
    let ok = !stored.is_empty() && !stored.contains(':') && rel.components().all(|c| matches!(c, Component::Normal(_)));
    if !ok {
        return Err(bad(format!("недопустимый путь в пакете: {stored}")));
    }
    Ok(root.join(rel))
}

/// Progress: bytes written, bytes total, current file.
pub type Progress<'a> = &'a mut dyn FnMut(u64, u64, &str);

/// Unpacks the whole package under `root` (the templates folder). Each file is written to a
/// temporary name and renamed when complete. Returns the header and the files written.
pub fn extract(efd: impl Read, root: &Path, progress: Progress, cancel: &AtomicBool) -> io::Result<(Header, Vec<PathBuf>)> {
    let mut r = Reader { r: DeflateDecoder::new(efd), pos: 0 };
    let h = header(&mut r)?;
    let data_start = r.pos;
    let mut files = h.files.clone();
    files.sort_by_key(|f| f.offset);
    // Check every path before writing anything.
    let targets: Vec<PathBuf> = files.iter().map(|f| target(root, &f.path)).collect::<io::Result<_>>()?;
    let total = h.total();
    let (mut done, mut out) = (0u64, vec![]);
    let mut buf = vec![0u8; 1 << 20];
    for (f, dest) in files.iter().zip(targets) {
        let at = data_start + f.offset;
        if at < r.pos {
            return Err(bad("файлы пакета перекрываются"));
        }
        r.skip(at - r.pos)?;
        fs::create_dir_all(dest.parent().unwrap())?;
        let tmp = dest.with_file_name(format!("{}.1c_get", dest.file_name().unwrap().to_string_lossy()));
        let mut w = fs::File::create(&tmp)?;
        let mut left = f.size;
        while left > 0 {
            if cancel.load(Ordering::Relaxed) {
                drop(w);
                let _ = fs::remove_file(&tmp);
                return Err(io::Error::new(io::ErrorKind::Interrupted, "Отменено"));
            }
            let n = (left as usize).min(buf.len());
            r.r.read_exact(&mut buf[..n]).map_err(|_| bad(format!("обрыв внутри {}", f.path)))?;
            r.pos += n as u64;
            w.write_all(&buf[..n])?;
            left -= n as u64;
            done += n as u64;
            progress(done, total, &f.path);
        }
        w.sync_all()?;
        drop(w);
        fs::rename(&tmp, &dest)?;
        out.push(dest);
    }
    progress(total, total, "");
    Ok((h, out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use onec_releases_mock::efd as build;

    fn sample() -> Vec<u8> {
        build(
            &[
                (r"1c\Trade\11_5_20_84\1cv8.mft", b"Name=Trade".to_vec()),
                (r"1c\Trade\11_5_20_84\1cv8.cf", vec![9u8; 200_000]),
                (r"1c\TradeMA\mobile.cf", b"m".to_vec()),
            ],
            "Управление торговлей",
            "Фирма \"1С\"",
        )
    }

    #[test]
    fn header_and_extract() {
        let h = read_header(&sample()[..]).unwrap();
        assert_eq!(h.title(), ("Управление торговлей".to_string(), "Фирма \"1С\"".to_string()));
        assert_eq!(h.files.len(), 3);
        assert_eq!(h.folders(), vec![r"1c\TradeMA".to_string(), r"1c\Trade\11_5_20_84".to_string()]);
        let tmp = tempfile::tempdir().unwrap();
        let mut last = (0, 0);
        let (_, files) = extract(&sample()[..], tmp.path(), &mut |d, t, _| last = (d, t), &AtomicBool::new(false)).unwrap();
        assert_eq!(files.len(), 3);
        assert_eq!(last, (200_011, 200_011));
        assert_eq!(fs::read(tmp.path().join("1c/Trade/11_5_20_84/1cv8.cf")).unwrap(), vec![9u8; 200_000]);
        assert_eq!(fs::read_to_string(tmp.path().join("1c/TradeMA/mobile.cf")).unwrap(), "m");
    }

    #[test]
    fn refuses_escaping_paths_and_garbage() {
        let tmp = tempfile::tempdir().unwrap();
        for p in [r"..\evil.txt", r"1c\..\..\evil", r"C:\Windows\x", ""] {
            assert!(target(tmp.path(), p).is_err(), "{p}");
        }
        let evil = build(&[(r"1c\ok.txt", b"ok".to_vec()), (r"..\evil.txt", b"x".to_vec())], "x", "y");
        assert!(extract(&evil[..], &tmp.path().join("t"), &mut |_, _, _| {}, &AtomicBool::new(false)).is_err());
        assert!(!tmp.path().join("t/1c/ok.txt").exists(), "nothing is written when one path is bad");
        assert!(read_header(&b"not a package"[..]).is_err());
    }

    #[test]
    fn cancel_leaves_no_partial_file() {
        let tmp = tempfile::tempdir().unwrap();
        let err = extract(&sample()[..], tmp.path(), &mut |_, _, _| {}, &AtomicBool::new(true)).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::Interrupted);
        assert!(!tmp.path().join("1c/Trade/11_5_20_84/1cv8.mft.1c_get").exists());
    }

    /// A real distribution, when one is given: `ONEC_TEST_EFD=<1C demo package 2.0.0.21>/1cv8.efd`.
    #[test]
    fn real_package_if_present() {
        let Some(p) = std::env::var_os("ONEC_TEST_EFD") else { return };
        let Ok(f) = fs::File::open(&p) else { return };
        let h = read_header(io::BufReader::new(f)).unwrap();
        assert_eq!(h.files.len(), 7);
        assert!(h.files.iter().any(|f| f.path == r"1c\Platform8Demo\2_0_0_21\1cv8.dt"));
        assert_eq!(h.title(), ("Демонстрационное приложение".to_string(), "Фирма \"1С\"".to_string()));
        assert_eq!(h.total(), 83_289_971 - 1282);
    }
}
