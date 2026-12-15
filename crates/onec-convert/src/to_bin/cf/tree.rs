//! Cells of a record tree: ".1.2" paths, the name block and its property states.
use crate::to_bin::brace::B;

pub const NIL: &str = "00000000-0000-0000-0000-000000000000";

pub fn is_uuid(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 36
        && b.iter().enumerate().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => *c == b'-',
            _ => c.is_ascii_digit() || (b'a'..=b'f').contains(c),
        })
}
pub fn is_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit())
}

/// The token of a cell ("" for a list or a string).
pub fn tok(v: &B) -> &str {
    match v {
        B::T(t) => t,
        _ => "",
    }
}
pub fn is_str(v: &B) -> bool {
    matches!(v, B::S(_))
}
pub fn str_of(v: &B) -> Option<&str> {
    match v {
        B::S(s) => Some(s),
        _ => None,
    }
}
/// JS SV(): the brace text of a value, strings quoted as JSON.
pub fn sv(v: &B) -> String {
    match v {
        B::L(l) => format!("{{{}}}", l.iter().map(sv).collect::<Vec<_>>().join(",")),
        B::S(s) => serde_json::to_string(s).unwrap(),
        B::T(t) | B::B64(t) => t.clone(),
    }
}

pub fn cell_path(p: &str) -> Vec<usize> {
    p.split('.').skip(1).map(|x| x.parse().unwrap_or(usize::MAX)).collect()
}
pub fn get_at<'a>(root: &'a B, path: &str) -> Option<&'a B> {
    let mut v = root;
    for k in cell_path(path) {
        v = v.list()?.get(k)?;
    }
    Some(v)
}
pub fn get_at_mut<'a>(root: &'a mut B, path: &str) -> Option<&'a mut B> {
    let mut v = root;
    for k in cell_path(path) {
        v = v.list_mut()?.get_mut(k)?;
    }
    Some(v)
}
/// JS setAt: every step must be a list, the last index inside it.
pub fn set_at(root: &mut B, path: &str, value: B) -> bool {
    let parts = cell_path(path);
    let Some((last, head)) = parts.split_last() else { return false };
    let mut v = root;
    for k in head {
        match v.list_mut().and_then(|l| l.get_mut(*k)) {
            Some(x) if matches!(x, B::L(_)) => v = x,
            _ => return false,
        }
    }
    match v.list_mut() {
        Some(l) if *last < l.len() => {
            l[*last] = value;
            true
        }
        _ => false,
    }
}
pub fn get_idx<'a>(root: &'a B, idx: &[usize]) -> Option<&'a B> {
    let mut v = root;
    for k in idx {
        v = v.list()?.get(*k)?;
    }
    Some(v)
}
pub fn get_idx_mut<'a>(root: &'a mut B, idx: &[usize]) -> Option<&'a mut B> {
    let mut v = root;
    for k in idx {
        v = v.list_mut()?.get_mut(*k)?;
    }
    Some(v)
}

/// The chain of lists down to a name block {n, {1|0, k, id}, "Name", ...} (E._.headPath), as index paths.
pub fn head_path(tree: &B, id: Option<&str>) -> Option<Vec<usize>> {
    fn walk(v: &B, id: Option<&str>, path: &mut Vec<usize>) -> bool {
        let Some(l) = v.list() else { return false };
        if let (Some(B::L(h)), Some(B::S(_))) = (l.get(1), l.get(2)) {
            if h.len() == 3 && matches!(tok(&h[0]), "1" | "0") && is_digits(tok(&h[1])) {
                let got = match &h[2] {
                    B::T(t) | B::S(t) => t.to_lowercase(),
                    _ => String::new(),
                };
                if match id {
                    Some(i) => got == i,
                    None => is_uuid(&got),
                } {
                    return true;
                }
            }
        }
        for (i, x) in l.iter().enumerate() {
            path.push(i);
            if walk(x, id, path) {
                return true;
            }
            path.pop();
        }
        false
    }
    let mut path = Vec::new();
    walk(tree, id, &mut path).then_some(path)
}

/// A record: the tree (root), where its name block is, its signature, id and name (E._.recordOf).
pub struct Rec {
    pub root: B,
    /// index path from root to the name block
    pub nb_at: Vec<usize>,
    pub sig: String,
    pub id: String,
    pub name: String,
    pub kind: String,
}
impl Rec {
    pub fn nb(&self) -> &Vec<B> {
        get_idx(&self.root, &self.nb_at).and_then(|b| b.list()).expect("name block")
    }
    pub fn nb_mut(&mut self) -> &mut Vec<B> {
        get_idx_mut(&mut self.root, &self.nb_at).and_then(|b| b.list_mut()).expect("name block")
    }
}

/// E._.recordOf(tree, id, inGroup=false): the record of the whole tree.
pub fn record_of(tree: B, id: Option<&str>) -> Option<Rec> {
    let chain = head_path(&tree, id)?;
    // signature: the lists between the root and the name block, as "first/length"
    let mut sig = Vec::new();
    let mut v = &tree;
    for (n, k) in chain.iter().enumerate() {
        v = &v.list()?[*k];
        if n + 1 < chain.len() {
            let l = v.list()?;
            sig.push(format!("{}/{}", sv(&l[0]), l.len()));
        }
    }
    let nb = v.list()?;
    let name = str_of(&nb[2]).unwrap_or("").to_string();
    let rid = match id {
        Some(i) => i.to_string(),
        None => nb[1].list().map(|h| sv(&h[2])).unwrap_or_default(),
    };
    Some(Rec { root: tree, nb_at: chain, sig: sig.join(">"), id: rid, name, kind: String::new() })
}

/// The property states of a name block: (property, state) pairs.
pub fn nb_pairs(nb: &[B]) -> Vec<(B, B)> {
    let k = nb.get(6).map(tok).filter(|t| is_digits(t)).map(|t| t.parse().unwrap()).unwrap_or(0usize);
    (0..k).map(|i| (nb[7 + 2 * i].clone(), nb[8 + 2 * i].clone())).collect()
}
/// JS setPairs(nb, pairs, eco).
pub fn set_pairs(nb: &mut Vec<B>, pairs: &[(B, B)], eco: Option<&str>) {
    let k = nb.get(6).map(tok).filter(|t| is_digits(t)).map(|t| t.parse().unwrap()).unwrap_or(0usize);
    let mut tail: Vec<B> = nb.get(7 + 2 * k..).map(|s| s.to_vec()).unwrap_or_default();
    let mut head: Vec<B> = nb[..6.min(nb.len())].to_vec();
    if let Some(e) = eco {
        if !tail.is_empty() {
            tail[0] = B::from(e);
        } else if e != NIL {
            if tok(&head[0]) == "1" {
                head[0] = B::from("2");
                if let Some(h) = head[1].list_mut() {
                    h[0] = B::from("1");
                }
            }
            tail = if tok(&head[0]) == "2" { vec![B::from(e)] } else { vec![B::from(e), B::from("0")] };
        }
    }
    let mut out = head;
    out.push(B::from(pairs.len()));
    for (a, b) in pairs {
        out.push(a.clone());
        out.push(b.clone());
    }
    out.extend(tail);
    *nb = out;
}
