//! `.xml-keep`: what an EDT project does not hold, kept beside it so `edt2xml` gives the dump back as it was.
//!
//! `xml2edt` converts the dump, converts the new project back in a temporary folder and compares the two: every
//! file that came back different gets an entry in `<project>/.xml-keep` (JSON) — the line changes that turn
//! the converter's output into the original file, with a few lines of context, and the hash of that output.
//! `edt2xml` applies them: when its output of the file is the same as then (the hash matches), all changes
//! go in where they were, byte for byte; when the file was edited in EDT since, each change goes in only where
//! its context lines are found exactly once, the others are reported (`xml-keep-stale`) and not guessed.
//!
//! Files the converter does not write at all are kept whole (except `ConfigDumpInfo.xml`, whose versions
//! would be stale after any edit), files it writes but the dump had not are removed again.
use crate::common::warn::warn;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::Path;

pub const FILE: &str = ".xml-keep";
const CONTEXT: usize = 3;
/// More edits than this between two versions of a file: the whole middle is kept as one change.
const MAX_EDITS: usize = 4000;

/// FNV-1a, 64 bits: enough to tell whether the converter's output of a file changed.
pub fn hash(b: &[u8]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for &c in b {
        h ^= c as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

/// Lines with their ends (`\n`, `\r\n` stay in the line): joining them gives the bytes back.
fn lines(s: &str) -> Vec<&str> {
    s.split_inclusive('\n').collect()
}

#[derive(Debug, Clone, PartialEq)]
enum Op {
    Eq,
    Del,
    Add,
}

/// Myers' diff of two line lists: the edit script from `a` to `b`, or None past `MAX_EDITS`.
fn diff(a: &[&str], b: &[&str]) -> Option<Vec<Op>> {
    let (n, m) = (a.len() as isize, b.len() as isize);
    let max = (n + m) as usize;
    let off = max as isize + 1;
    let mut v = vec![0isize; 2 * max + 3];
    let mut trace: Vec<Vec<isize>> = Vec::new();
    let mut found = None;
    'outer: for d in 0..=max.min(MAX_EDITS) as isize {
        trace.push(v.clone());
        let mut k = -d;
        while k <= d {
            let mut x = if k == -d || (k != d && v[(off + k - 1) as usize] < v[(off + k + 1) as usize]) {
                v[(off + k + 1) as usize]
            } else {
                v[(off + k - 1) as usize] + 1
            };
            let mut y = x - k;
            while x < n && y < m && a[x as usize] == b[y as usize] {
                x += 1;
                y += 1;
            }
            v[(off + k) as usize] = x;
            if x >= n && y >= m {
                found = Some(d);
                break 'outer;
            }
            k += 2;
        }
    }
    let dmax = found?;
    let mut ops = Vec::new();
    let (mut x, mut y) = (n, m);
    for d in (1..=dmax).rev() {
        let v = &trace[d as usize];
        let k = x - y;
        let prev_k = if k == -d || (k != d && v[(off + k - 1) as usize] < v[(off + k + 1) as usize]) { k + 1 } else { k - 1 };
        let prev_x = v[(off + prev_k) as usize];
        let prev_y = prev_x - prev_k;
        while x > prev_x && y > prev_y {
            ops.push(Op::Eq);
            x -= 1;
            y -= 1;
        }
        if x == prev_x {
            ops.push(Op::Add);
        } else {
            ops.push(Op::Del);
        }
        x = prev_x;
        y = prev_y;
    }
    while x > 0 && y > 0 {
        ops.push(Op::Eq);
        x -= 1;
        y -= 1;
    }
    ops.reverse();
    Some(ops)
}

/// The changes that turn `gen` (the converter's output) into `orig`: [{at, before, del, add, after}].
fn hunks(gen: &str, orig: &str) -> Vec<Value> {
    let (g, o) = (lines(gen), lines(orig));
    // the common start and end first: Myers then only sees the part that differs
    let mut p = 0;
    while p < g.len() && p < o.len() && g[p] == o[p] {
        p += 1;
    }
    let mut s = 0;
    while s < g.len() - p && s < o.len() - p && g[g.len() - 1 - s] == o[o.len() - 1 - s] {
        s += 1;
    }
    let (gm, om) = (&g[p..g.len() - s], &o[p..o.len() - s]);
    let ops = diff(gm, om).unwrap_or_else(|| {
        let mut v = vec![Op::Del; gm.len()];
        v.extend(vec![Op::Add; om.len()]);
        v
    });
    let mut out = Vec::new();
    let (mut i, mut j, mut at) = (p, p, 0usize);
    while at < ops.len() {
        if ops[at] == Op::Eq {
            i += 1;
            j += 1;
            at += 1;
            continue;
        }
        let (gi, oj) = (i, j);
        while at < ops.len() && ops[at] != Op::Eq {
            match ops[at] {
                Op::Del => i += 1,
                _ => j += 1,
            }
            at += 1;
        }
        let before: Vec<&str> = g[gi.saturating_sub(CONTEXT)..gi].to_vec();
        let after: Vec<&str> = g[i..(i + CONTEXT).min(g.len())].to_vec();
        out.push(json!({"at": gi, "before": before, "del": &g[gi..i], "add": &o[oj..j], "after": after}));
    }
    out
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}

fn walk(root: &Path) -> BTreeMap<String, std::path::PathBuf> {
    let mut out = BTreeMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if let Ok(rel) = p.strip_prefix(root) {
                let rel = rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
                out.insert(rel, p);
            }
        }
    }
    out
}

/// Compares the dump `orig` with the converter's dump `gen` of the same project and writes what differs to
/// `<project>/.xml-keep` (removes an old one when nothing differs). The number of files kept.
pub fn record(orig: &Path, gen: &Path, project: &Path) -> anyhow::Result<usize> {
    let (o, g) = (walk(orig), walk(gen));
    let mut files = Map::new();
    for (rel, op) in &o {
        if rel == "ConfigDumpInfo.xml" {
            continue;
        }
        let ob = std::fs::read(op)?;
        match g.get(rel) {
            None => {
                use base64::Engine;
                files.insert(rel.clone(), json!({"gen": "", "whole": base64::engine::general_purpose::STANDARD.encode(&ob)}));
            }
            Some(gp) => {
                let gb = std::fs::read(gp)?;
                if gb == ob {
                    continue;
                }
                let e = match (std::str::from_utf8(&gb), std::str::from_utf8(&ob)) {
                    // the dump's lines end in LF where the converter writes CRLF: one mark, not every line
                    (Ok(gs), Ok(os)) if !os.contains('\r') && gs.contains("\r\n") => {
                        let lf = gs.replace("\r\n", "\n");
                        let hs = if lf == os { vec![] } else { hunks(&lf, os) };
                        json!({"gen": hash(&gb), "eol": "lf", "hunks": hs})
                    }
                    (Ok(gs), Ok(os)) => json!({"gen": hash(&gb), "hunks": hunks(gs, os)}),
                    _ => {
                        use base64::Engine;
                        json!({"gen": hash(&gb), "whole": base64::engine::general_purpose::STANDARD.encode(&ob)})
                    }
                };
                files.insert(rel.clone(), e);
            }
        }
    }
    for (rel, gp) in &g {
        if !o.contains_key(rel) {
            files.insert(rel.clone(), json!({"gen": hash(&std::fs::read(gp)?), "remove": true}));
        }
    }
    let path = project.join(FILE);
    let n = files.len();
    if n == 0 {
        let _ = std::fs::remove_file(&path);
        return Ok(0);
    }
    let v = json!({
        "about": "edtconv: what this EDT project does not hold of its XML dump; edt2xml puts it back",
        "version": 1,
        "files": files,
    });
    std::fs::write(&path, serde_json::to_string_pretty(&v)? + "\n")?;
    Ok(n)
}

/// What [`apply`] did.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Applied {
    /// Files put back exactly as they were dumped.
    pub exact: usize,
    /// Files edited in EDT since: changes put in by their context.
    pub merged: usize,
    /// Changes not put in: their place is not found, or found more than once.
    pub stale: usize,
}

/// Finds `pat` in `hay`: the only start, or None (absent or more than once).
fn find_once(hay: &[&str], pat: &[String]) -> Option<usize> {
    if pat.is_empty() || pat.len() > hay.len() {
        return None;
    }
    let mut hit = None;
    for i in 0..=hay.len() - pat.len() {
        if hay[i..i + pat.len()].iter().zip(pat).all(|(a, b)| *a == b) {
            if hit.is_some() {
                return None;
            }
            hit = Some(i);
        }
    }
    hit
}

/// Puts what `<project>/.xml-keep` holds into the dump `dst` that edt2xml just wrote. None: no such file.
pub fn apply(project: &Path, dst: &Path) -> anyhow::Result<Option<Applied>> {
    let path = project.join(FILE);
    let Ok(text) = std::fs::read_to_string(&path) else { return Ok(None) };
    let v: Value = serde_json::from_str(&text).map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?;
    let mut r = Applied::default();
    let Some(files) = v.get("files").and_then(|f| f.as_object()) else { return Ok(Some(r)) };
    for (rel, e) in files {
        let p = crate::common::fs::rel_path(dst, rel);
        let cur = std::fs::read(&p).ok();
        let gen = e.get("gen").and_then(|g| g.as_str()).unwrap_or("");
        let same = match &cur {
            Some(b) => hash(b) == gen,
            None => gen.is_empty(),
        };
        if e.get("remove").and_then(|x| x.as_bool()) == Some(true) {
            if same {
                let _ = std::fs::remove_file(&p);
                r.exact += 1;
            } else if cur.is_some() {
                r.stale += 1;
                warn("loss", "xml-keep-stale", &format!("{rel}: файла не было в выгрузке, но он изменён в EDT — оставлен"));
            }
            continue;
        }
        if let Some(w) = e.get("whole").and_then(|x| x.as_str()) {
            use base64::Engine;
            let b = base64::engine::general_purpose::STANDARD.decode(w)?;
            // a file the converter did not write then and writes now (a newer edtconv): the kept one stays if it
            // differs from what is written only in line ends, which EDT does not keep
            let only_eol = || {
                let norm = |x: &[u8]| x.iter().copied().filter(|c| *c != b'\r').collect::<Vec<u8>>();
                gen.is_empty() && cur.as_deref().is_some_and(|c| norm(crate::common::fs::strip_bom(c)) == norm(crate::common::fs::strip_bom(&b)))
            };
            if same || cur.is_none() || only_eol() {
                crate::common::fs::write_file(dst, rel, &b)?;
                r.exact += 1;
            } else {
                r.stale += 1;
                warn("loss", "xml-keep-stale", &format!("{rel}: файл изменён в EDT, сохранённая выгрузка не поставлена"));
            }
            continue;
        }
        let Some(cur) = cur else {
            r.stale += 1;
            warn("loss", "xml-keep-stale", &format!("{rel}: файла больше нет, сохранённое не поставлено"));
            continue;
        };
        let Ok(mut cs) = String::from_utf8(cur) else { continue };
        if e.get("eol").and_then(|x| x.as_str()) == Some("lf") {
            cs = cs.replace("\r\n", "\n");
        }
        let mut g: Vec<String> = lines(&cs).into_iter().map(String::from).collect();
        let hs = e.get("hunks").and_then(|h| h.as_array()).cloned().unwrap_or_default();
        let mut lost = 0;
        // from the last change to the first: the places of the earlier ones stay where they were
        for h in hs.iter().rev() {
            let del = strs(&h["del"]);
            let add = strs(&h["add"]);
            let at = if same {
                h["at"].as_u64().map(|x| x as usize)
            } else {
                let (before, after) = (strs(&h["before"]), strs(&h["after"]));
                let refs: Vec<&str> = g.iter().map(String::as_str).collect();
                // the converter's output changed (a newer edtconv, or an edit in EDT): the full context first,
                // then a shorter one, each found only once; a change the output already has is not made twice
                let mut found = None;
                for n in (1..=CONTEXT).rev() {
                    let b = &before[before.len().saturating_sub(n)..];
                    let a = &after[..after.len().min(n)];
                    let done: Vec<String> = b.iter().chain(&add).chain(a).cloned().collect();
                    if !(add.is_empty() && b.is_empty() && a.is_empty()) && find_once(&refs, &done).is_some() {
                        let pat: Vec<String> = b.iter().chain(&del).chain(a).cloned().collect();
                        if find_once(&refs, &pat).is_none() {
                            found = Some(None);
                            break;
                        }
                    }
                    let pat: Vec<String> = b.iter().chain(&del).chain(a).cloned().collect();
                    if let Some(i) = find_once(&refs, &pat) {
                        found = Some(Some(i + b.len()));
                        break;
                    }
                }
                match found {
                    Some(None) => continue, // already there
                    Some(at) => at,
                    None => None,
                }
            };
            match at {
                Some(i) if i + del.len() <= g.len() && g[i..i + del.len()] == del[..] => {
                    g.splice(i..i + del.len(), add);
                }
                _ => {
                    lost += 1;
                    let what = add.first().or(del.first()).map(|s| s.trim()).unwrap_or("");
                    warn("loss", "xml-keep-stale", &format!("{rel}: место не найдено однозначно, не поставлено: {what}"));
                }
            }
        }
        std::fs::write(&p, g.concat())?;
        r.stale += lost;
        if same && lost == 0 {
            r.exact += 1;
        } else {
            r.merged += 1;
        }
    }
    Ok(Some(r))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(dir: &Path, rel: &str, s: &str) {
        crate::common::fs::write_file(dir, rel, s.as_bytes()).unwrap();
    }

    #[test]
    fn diff_gives_back_the_original() {
        let gen = "a\r\nb\r\nc\r\nd\r\ne\r\nf\r\n";
        let orig = "a\r\nB\r\nc\r\nd\r\nx\r\ne\r\nf\r\n";
        let hs = hunks(gen, orig);
        assert_eq!(hs.len(), 2);
        let mut g: Vec<String> = lines(gen).into_iter().map(String::from).collect();
        for h in hs.iter().rev() {
            let i = h["at"].as_u64().unwrap() as usize;
            let d = strs(&h["del"]).len();
            g.splice(i..i + d, strs(&h["add"]));
        }
        assert_eq!(g.concat(), orig);
    }

    #[test]
    fn exact_then_after_an_edit() {
        let t = std::env::temp_dir().join(format!("xml-keep-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        let (orig, gen, proj, out) = (t.join("orig"), t.join("gen"), t.join("proj"), t.join("out"));
        std::fs::create_dir_all(&proj).unwrap();
        let o = "<Form>\r\n\t<A>1</A>\r\n\t<ShowCommandBar>false</ShowCommandBar>\r\n\t<B>2</B>\r\n\t<C>3</C>\r\n\t<D>4</D>\r\n</Form>";
        let g = "<Form>\r\n\t<A>1</A>\r\n\t<B>2</B>\r\n\t<C>3</C>\r\n\t<D>4</D>\r\n</Form>";
        put(&orig, "F/Form.xml", o);
        put(&orig, "Only.xml", "<x/>");
        put(&orig, "ConfigDumpInfo.xml", "<v/>");
        put(&gen, "F/Form.xml", g);
        put(&gen, "Extra.xml", "<e/>");
        assert_eq!(record(&orig, &gen, &proj).unwrap(), 3);
        // the converter's output unchanged: everything back byte for byte
        put(&out, "F/Form.xml", g);
        put(&out, "Extra.xml", "<e/>");
        let r = apply(&proj, &out).unwrap().unwrap();
        assert_eq!((r.exact, r.merged, r.stale), (3, 0, 0));
        assert_eq!(std::fs::read_to_string(out.join("F/Form.xml")).unwrap(), o);
        assert_eq!(std::fs::read_to_string(out.join("Only.xml")).unwrap(), "<x/>");
        assert!(!out.join("Extra.xml").exists() && !out.join("ConfigDumpInfo.xml").exists());
        // edited in EDT (a line added at the end): the change goes in by its context
        let _ = std::fs::remove_dir_all(&out);
        put(&out, "F/Form.xml", &g.replace("</Form>", "\t<E>5</E>\r\n</Form>"));
        let r = apply(&proj, &out).unwrap().unwrap();
        assert_eq!((r.merged, r.stale), (1, 0));
        assert_eq!(std::fs::read_to_string(out.join("F/Form.xml")).unwrap(), o.replace("</Form>", "\t<E>5</E>\r\n</Form>"));
        // its context edited away: reported, not guessed
        let _ = std::fs::remove_dir_all(&out);
        put(&out, "F/Form.xml", &g.replace("\t<B>2</B>\r\n", ""));
        let r = apply(&proj, &out).unwrap().unwrap();
        assert_eq!(r.stale, 1);
        crate::common::warn::take();
        // ST-30: a newer converter writes the kept line itself: it is not put in twice
        let _ = std::fs::remove_dir_all(&out);
        put(&out, "F/Form.xml", &format!("<Form>\r\n\t<New/>\r\n{}", &o["<Form>\r\n".len()..]));
        let r = apply(&proj, &out).unwrap().unwrap();
        assert_eq!(r.stale, 0);
        assert_eq!(std::fs::read_to_string(out.join("F/Form.xml")).unwrap().matches("<ShowCommandBar>").count(), 1);
        let _ = std::fs::remove_dir_all(&t);
    }
}
