//! Port of tools/edt-xml/io.mjs (file + text helpers).
use anyhow::Result;
use std::fs;
use std::path::Path;

pub const BOM: &[u8] = &[0xef, 0xbb, 0xbf];

pub fn list_files(root: &Path) -> Result<Vec<String>> {
    fn walk(dir: &Path, rel: &str, out: &mut Vec<String>) -> Result<()> {
        for e in fs::read_dir(dir)? {
            let e = e?;
            let name = e.file_name().to_string_lossy().into_owned();
            if name == ".git" || name == ".svn" {
                continue;
            }
            let r = if rel.is_empty() {
                name.clone()
            } else {
                format!("{rel}/{name}")
            };
            if e.file_type()?.is_dir() {
                walk(&e.path(), &r, out)?;
            } else {
                out.push(r);
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    walk(root, "", &mut out)?;
    // JS sorts by UTF-16 code units; for BMP text this equals sorting by chars.
    out.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    Ok(out)
}

pub fn has_bom(b: &[u8]) -> bool {
    b.starts_with(BOM)
}
pub fn strip_bom(b: &[u8]) -> &[u8] {
    if has_bom(b) {
        &b[3..]
    } else {
        b
    }
}

/// `\r*\n` -> `\r\n`
pub fn crlf(t: &str) -> String {
    let mut o = String::with_capacity(t.len() + t.len() / 20);
    let mut pending_cr = 0usize;
    for c in t.chars() {
        match c {
            '\r' => pending_cr += 1,
            '\n' => {
                o.push_str("\r\n");
                pending_cr = 0;
            }
            _ => {
                for _ in 0..pending_cr {
                    o.push('\r');
                }
                pending_cr = 0;
                o.push(c);
            }
        }
    }
    for _ in 0..pending_cr {
        o.push('\r');
    }
    o
}

/// EDT keeps text resources as UTF-8 without BOM and with CRLF.
pub fn to_edt_text(b: &[u8]) -> Vec<u8> {
    crlf(&String::from_utf8_lossy(strip_bom(b))).into_bytes()
}

pub fn to_xml_text(b: &[u8]) -> Vec<u8> {
    let mut v = BOM.to_vec();
    v.extend_from_slice(strip_bom(b));
    v
}

pub fn rel_path(root: &Path, rel: &str) -> std::path::PathBuf {
    rel.split('/').fold(root.to_path_buf(), |p, s| p.join(s))
}

pub fn write_file(root: &Path, rel: &str, data: &[u8]) -> Result<()> {
    let p = rel_path(root, rel);
    if let Some(d) = p.parent() {
        fs::create_dir_all(d)?;
    }
    fs::write(p, data)?;
    Ok(())
}

const KEEP_MARK: &[u8] = b"<!--xml-keep:";
pub fn without_keep(b: Vec<u8>) -> Vec<u8> {
    let Some(i) = find(&b, KEEP_MARK, 0) else {
        return b;
    };
    let j = find(&b, b"-->", i).unwrap_or(b.len().saturating_sub(3));
    let end = if b.get(j + 3) == Some(&0x0d) && b.get(j + 4) == Some(&0x0a) {
        j + 5
    } else {
        j + 3
    };
    [&b[..i], &b[end.min(b.len())..]].concat()
}

pub fn find(h: &[u8], n: &[u8], from: usize) -> Option<usize> {
    h.get(from..)?
        .windows(n.len())
        .position(|w| w == n)
        .map(|p| p + from)
}

pub fn read_file(root: &Path, rel: &str) -> Result<Vec<u8>> {
    Ok(without_keep(fs::read(rel_path(root, rel))?))
}

// ---- configuratorEol: Configurator line-end rule for templates (CRLF between markup / base64, LF in text) ----
fn is_b64(c: u32) -> bool {
    c < 128 && (c as u8).is_ascii_alphanumeric() || c == '+' as u32 || c == '/' as u32
}
fn is_name(c: u32) -> bool {
    c < 128 && ((c as u8).is_ascii_alphanumeric() || b"_.:-".contains(&(c as u8)))
}
fn is_alnum(c: u32) -> bool {
    c < 128 && (c as u8).is_ascii_alphanumeric()
}
fn ws(c: u32) -> bool {
    c == 32
        || (9..=13).contains(&c)
        || c == 0xa0
        || c == 0x1680
        || (0x2000..=0x200a).contains(&c)
        || c == 0x2028
        || c == 0x2029
        || c == 0x202f
        || c == 0x205f
        || c == 0x3000
        || c == 0xfeff
}

pub fn configurator_eol(text: &str) -> String {
    // Work on UTF-16 units to mirror the JS index arithmetic exactly.
    let t: Vec<u16> = text.encode_utf16().collect();
    let at = |i: usize| -> u32 { t[i] as u32 };
    let index_of = |c: u16, from: usize| -> Option<usize> {
        t.get(from..)?
            .iter()
            .position(|&x| x == c)
            .map(|p| p + from)
    };
    let mut cuts: Vec<usize> = Vec::new();
    let mut in_b64 = false;
    let mut s = 0usize;
    let mut nl = index_of(b'\n' as u16, 0);
    while let Some(nlv) = nl {
        let ns = nlv + 1;
        let nn = index_of(b'\n' as u16, ns);
        let ne = nn.unwrap_or(t.len());
        let mut e = nlv;
        while e > s && at(e - 1) == 61 {
            e -= 1;
        }
        let mut r = e;
        let mut alnum = false;
        while r > s {
            let c = at(r - 1);
            if !is_b64(c) {
                break;
            }
            if !alnum && is_alnum(c) {
                alnum = true;
            }
            r -= 1;
        }
        in_b64 = ((r == s || at(r - 1) == 62) && e - r >= 60 && alnum)
            || (in_b64 && r == s && e - s >= 40);
        let mut crlf = in_b64;
        if !crlf {
            let mut gt = nlv as isize - 1;
            while gt >= s as isize && ws(at(gt as usize)) {
                gt -= 1;
            }
            let mut n0 = ns;
            while n0 < ne && ws(at(n0)) {
                n0 += 1;
            }
            if gt >= s as isize && at(gt as usize) == 62 && n0 < ne && at(n0) == 60 {
                crlf = true;
                let gt = gt as usize;
                let mut l0 = s;
                while l0 < nlv && ws(at(l0)) {
                    l0 += 1;
                }
                let closing_line = at(l0) == 60 && t.get(l0 + 1).map(|&c| c as u32) == Some(47);
                if gt > s && at(gt - 1) != 47 && !closing_line {
                    // lastIndexOf('<', gt-1)
                    let lt = t[..gt].iter().rposition(|&x| x == b'<' as u16);
                    if let Some(lt) = lt.filter(|&lt| lt >= s) {
                        if index_of(b'>' as u16, lt + 1) == Some(gt) {
                            let mut j = lt + 1;
                            while j < gt {
                                if !is_name(at(j)) {
                                    break;
                                }
                                j += 1;
                            }
                            let name = &t[lt + 1..j];
                            let n2 = n0 + 2;
                            if j > lt + 1
                                && (j == gt || ws(at(j)))
                                && t.get(n0 + 1).map(|&c| c as u32) == Some(47)
                                && t.get(n2..n2 + name.len()) == Some(name)
                                && t.get(n2 + name.len()).map(|&c| c as u32) == Some(62)
                            {
                                crlf = false;
                            }
                        }
                    }
                }
            }
        }
        if crlf {
            cuts.push(nlv);
        }
        s = ns;
        nl = nn;
    }
    if cuts.is_empty() {
        return text.to_string();
    }
    let mut out: Vec<u16> = Vec::with_capacity(t.len() + cuts.len());
    let mut last = 0;
    for c in cuts {
        out.extend_from_slice(&t[last..c]);
        out.push(b'\r' as u16);
        last = c;
    }
    out.extend_from_slice(&t[last..]);
    String::from_utf16_lossy(&out)
}
