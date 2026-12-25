//! The dump of a configuration or an extension: pass 1 names everything, pass 2 writes the files
//! (v8-cf-export.js unpackConfiguration, index, indexMembers, objectFiles, memberLines, dumpInfo).
use super::conv::{esc, text_breaks, NL};
use super::ctx::{CommonAttr, Ctx, Cur};
use super::element::{element_lines, internal_lines};
use super::prop::property;
use super::rec::{at, head_path, is_digits, is_group, is_uuid, js_str, list, record_of, signature, so, st, sv, tok, Rec, NIL};
use super::rules::rules_of;
use crate::container::format::{inflate, Container};
use crate::from_bin::{utf8, Val};
use crate::to_bin::brace::{parse, B};
use crate::to_bin::cf::data::r;
use anyhow::{anyhow, bail, Result};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

pub const CONFIG_PROPS: &str = "9cd510cd-abfc-11d4-9434-004095e12fc7";
pub const BOM: &str = "\u{feff}";

/// A file of the dump: generated text (its own line breaks still marked) or bytes as stored.
pub enum File {
    Text(String),
    Bin(Vec<u8>),
}

pub struct Export {
    pub name: String,
    pub kind: String,
    pub format: String,
    pub files: BTreeMap<String, Vec<u8>>,
    pub notes: Vec<String>,
    /// files the sink took as their objects were written (they are not in `files`)
    pub streamed: usize,
}

/// Where the files of an object go as soon as it is written (relative path → bytes): the dump of a large
/// configuration then never sits in memory whole (ST-38). An error stops nothing; the first one is returned.
fn hwm_mb() -> usize {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    s.lines().find(|l| l.starts_with("VmHWM:")).and_then(|l| l.split_whitespace().nth(1)).and_then(|v| v.parse::<usize>().ok()).unwrap_or(0) / 1024
}

pub type Sink<'a> = &'a (dyn Fn(Vec<(String, Vec<u8>)>) -> std::result::Result<(), String> + Sync);

fn file_bytes(files: BTreeMap<String, File>) -> Vec<(String, Vec<u8>)> {
    files
        .into_iter()
        .map(|(k, v)| {
            (
                k,
                match v {
                    File::Text(t) => text_breaks(&t).into_bytes(),
                    File::Bin(b) => b,
                },
            )
        })
        .collect()
}

/// The streams of the file, inflated when they were deflated, and their trees once read.
/// Where the streams are: in memory, as stored (deflated), or in the file, read when asked for (ST-38: a large
/// configuration's 0.6 GB of streams not kept in memory).
pub enum Store {
    Mem(HashMap<String, Vec<u8>>),
    File { f: std::fs::File, at: HashMap<String, Vec<(usize, usize)>> },
}
impl Store {
    fn has(&self, n: &str) -> bool {
        match self {
            Store::Mem(m) => m.contains_key(n),
            Store::File { at, .. } => at.contains_key(n),
        }
    }
    /// The size a stream has as stored.
    pub fn size(&self, n: &str) -> usize {
        match self {
            Store::Mem(m) => m.get(n).map_or(0, |d| d.len()),
            Store::File { at, .. } => at.get(n).map_or(0, |p| p.iter().map(|x| x.1).sum()),
        }
    }
    pub fn names(&self) -> Vec<String> {
        match self {
            Store::Mem(m) => m.keys().cloned().collect(),
            Store::File { at, .. } => at.keys().cloned().collect(),
        }
    }
    fn stored(&self, n: &str) -> Option<std::borrow::Cow<'_, [u8]>> {
        match self {
            Store::Mem(m) => m.get(n).map(|d| std::borrow::Cow::Borrowed(&d[..])),
            Store::File { f, at } => {
                let p = at.get(n)?;
                let mut out = vec![0u8; p.iter().map(|x| x.1).sum()];
                let mut o = 0;
                for &(off, len) in p {
                    read_at(f, &mut out[o..o + len], off as u64).ok()?;
                    o += len;
                }
                Some(std::borrow::Cow::Owned(out))
            }
        }
    }
}
#[cfg(unix)]
fn read_at(f: &std::fs::File, buf: &mut [u8], off: u64) -> std::io::Result<()> {
    std::os::unix::fs::FileExt::read_exact_at(f, buf, off)
}
#[cfg(windows)]
fn read_at(f: &std::fs::File, mut buf: &mut [u8], mut off: u64) -> std::io::Result<()> {
    while !buf.is_empty() {
        let n = std::os::windows::fs::FileExt::seek_read(f, buf, off)?;
        if n == 0 {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        buf = &mut buf[n..];
        off += n as u64;
    }
    Ok(())
}

/// The streams of the file, inflated when they are read, and their trees once read.
pub struct Src {
    /// shared with the threads that write the objects (each keeps its own trees)
    pub raw: std::sync::Arc<Store>,
    trees: RefCell<HashMap<String, Option<Rc<B>>>>,
}
impl Src {
    pub fn new(bytes: &[u8]) -> Result<Self> {
        let c = Container::parse_any(bytes)?;
        // in the container's order (a repeated name: the last one)
        let raw: HashMap<String, Vec<u8>> = c.entries.into_iter().map(|e| (e.name, e.data)).collect();
        Ok(Self { raw: std::sync::Arc::new(Store::Mem(raw)), trees: RefCell::new(HashMap::new()) })
    }
    /// The streams of a file, read from it when asked for: only where they lie stays in memory.
    pub fn open(path: &std::path::Path) -> Result<Self> {
        let f = std::fs::File::open(path)?;
        // only the table of contents and the page headers are read: mapped, not read whole (a large .cf is 600 MB
        // that stayed in the peak memory, ST-38c)
        // SAFETY: the map is read only while the file is open here; a file changed meanwhile gives wrong places,
        // which the reads of the streams then report as errors
        let map = unsafe { memmap2::Mmap::map(&f)? };
        let at: HashMap<String, Vec<(usize, usize)>> = Container::places_any(&map)?.into_iter().collect();
        drop(map);
        Ok(Self { raw: std::sync::Arc::new(Store::File { f, at }), trees: RefCell::new(HashMap::new()) })
    }
    /// The same streams for another thread, with trees of its own.
    pub fn shared(raw: std::sync::Arc<Store>) -> Self {
        Self { raw, trees: RefCell::new(HashMap::new()) }
    }
    pub fn has(&self, n: &str) -> bool {
        self.raw.has(n)
    }
    /// A stream, inflated (one that is not deflated as it is).
    pub fn load(&self, n: &str) -> Option<std::borrow::Cow<'_, [u8]>> {
        let d = self.raw.stored(n)?;
        if d.is_empty() {
            return Some(d);
        }
        Some(match inflate(&d) {
            Some(x) => std::borrow::Cow::Owned(x),
            None => d,
        })
    }
    pub fn tree(&self, n: &str) -> Option<Rc<B>> {
        if let Some(t) = self.trees.borrow().get(n) {
            return t.clone();
        }
        let t = self.load(n).filter(|b| !b.is_empty()).and_then(|b| parse(&utf8(&b)).ok()).map(Rc::new);
        self.trees.borrow_mut().insert(n.to_string(), t.clone());
        t
    }
    /// Forgets the parsed trees (after an object: the next one reads other streams).
    pub fn forget_trees(&self) {
        self.trees.borrow_mut().clear();
    }
}

#[derive(Clone)]
pub struct Obj {
    pub id: String,
    pub cls: String,
    pub kind: Option<String>,
    pub name: String,
    pub belong: Option<String>,
    pub base: Option<String>,
    pub owner: Option<String>,
}

struct Group {
    cls: String,
    ids: Vec<String>,
}

/// A member's record kept for pass 1's second half: the item it is the record of.
struct MemberRec {
    id: String,
    kind: String,
    item: Rc<B>,
}

pub fn ns(profile: &str) -> String {
    let base83 = "xmlns=\"http://v8.1c.ru/8.3/MDClasses\" xmlns:app=\"http://v8.1c.ru/8.2/managed-application/core\" xmlns:cfg=\"http://v8.1c.ru/8.1/data/enterprise/current-config\" xmlns:cmi=\"http://v8.1c.ru/8.2/managed-application/cmi\" xmlns:ent=\"http://v8.1c.ru/8.1/data/enterprise\" xmlns:lf=\"http://v8.1c.ru/8.2/managed-application/logform\" xmlns:style=\"http://v8.1c.ru/8.1/data/ui/style\" xmlns:sys=\"http://v8.1c.ru/8.1/data/ui/fonts/system\" xmlns:v8=\"http://v8.1c.ru/8.1/data/core\" xmlns:v8ui=\"http://v8.1c.ru/8.1/data/ui\" xmlns:web=\"http://v8.1c.ru/8.1/data/ui/colors/web\" xmlns:win=\"http://v8.1c.ru/8.1/data/ui/colors/windows\" xmlns:xen=\"http://v8.1c.ru/8.3/xcf/enums\" xmlns:xpr=\"http://v8.1c.ru/8.3/xcf/predef\" xmlns:xr=\"http://v8.1c.ru/8.3/xcf/readable\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"";
    if profile == "83" {
        return format!("{base83} version=\"2.20\"");
    }
    let base85 = base83.replace(
        "xmlns:lf=\"http://v8.1c.ru/8.2/managed-application/logform\"",
        "xmlns:lf=\"http://v8.1c.ru/8.2/managed-application/logform\" xmlns:pal=\"http://v8.1c.ru/8.1/data/ui/colors/palette\"",
    );
    format!("{base85} version=\"{}\"", if profile == "854" { "2.22" } else { "2.21" })
}
pub fn ext_version(ctx: &Ctx) -> &'static str {
    if ctx.profile == "854" {
        "2.22"
    } else if ctx.fmt == "85" {
        "2.21"
    } else {
        "2.20"
    }
}
pub fn document_of(lines: &[String]) -> String {
    format!("{BOM}<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n{}", lines.join("\r\n"))
}
/// indent(block, depth): normalized lines → lines at `depth` tabs; a text spanning lines keeps its breaks.
pub fn indent(block: &str, depth: i64) -> Vec<String> {
    let mut out = Vec::new();
    let mut d = depth;
    let mut open: Option<String> = None;
    for l in block.split(NL) {
        if let Some(o) = &open {
            out.push(l.to_string());
            if l.contains(&format!("</{o}>")) {
                open = None;
            }
            continue;
        }
        let closing = l.starts_with("</");
        if closing {
            d -= 1;
        }
        let mut l = l.to_string();
        if crate::re!(r#"^<[^>]* xmlns:d\d+p1=""#).is_match(&l) && !crate::re!(r#"xmlns:d\d+p1="[^"]*"[^>]*xmlns:d\d+p1=""#).is_match(&l) {
            l = crate::re!(r"\bd\d+p1\b").replace_all(&l, format!("d{}p1", d + 1).as_str()).into_owned();
        }
        out.push(format!("{}{l}", "\t".repeat(d.max(0) as usize)));
        if let Some(m) = crate::re!(r"^<([\w:]+)(?:\s[^>]*)?>(.*)$").captures(&l) {
            if !l.ends_with("/>") {
                if m[2].is_empty() {
                    d += 1;
                } else if !m[2].contains(&format!("</{}>", &m[1])) {
                    open = Some(m[1].to_string());
                }
            }
        }
    }
    out
}
fn metadata_object(ctx: &Ctx, el: &str) -> String {
    let mut lines = vec![format!("<MetaDataObject {}>", ns(&ctx.profile))];
    lines.extend(indent(el, 1));
    lines.push("</MetaDataObject>".into());
    document_of(&lines)
}

fn rstr<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}
fn children_of(rules: Option<&Value>) -> Option<Vec<String>> {
    rules.and_then(|r| r.get("children")).and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
}
/// The groups of a tree to depth `max`: {class, n, items}.
fn groups_in<'a>(v: &'a B, d: usize, max: usize, out: &mut Vec<&'a B>) {
    let Some(l) = v.list() else { return };
    if d > max {
        return;
    }
    for y in l {
        if is_group(y) {
            out.push(y);
        } else {
            groups_in(y, d + 1, max, out);
        }
    }
}

pub struct Run<'s> {
    pub src: &'s Src,
    pub ctx: Ctx,
    pub files: BTreeMap<String, File>,
    pub notes: Vec<String>,
    /// what the forms ask of the configuration, built once after pass 1
    pub form_shared: Option<std::sync::Arc<super::form::Shared>>,
}

/// What one object wrote: its files and notes.
#[derive(Default)]
struct ObjectOut {
    files: BTreeMap<String, File>,
    notes: Vec<String>,
    ctx_notes: Vec<String>,
}

/// The objects written on `threads` threads. Each object only reads what pass 1 gathered, so a thread works on
/// its own copy of the context (and its own trees of the streams); the files and notes go back in the objects'
/// order, as one thread would have left them.
fn objects_parallel(run: &mut Run, objects: &[Obj], threads: usize, sink: Option<Sink>, sunk: &std::sync::Mutex<(usize, Option<String>)>) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let next = AtomicUsize::new(0);
    let outs: Vec<std::sync::Mutex<ObjectOut>> = objects.iter().map(|_| Default::default()).collect();
    let ctxs: Vec<Ctx> = (0..threads).map(|_| run.ctx.clone()).collect();
    if std::env::var_os("EDTCONV_TRACE").is_some() {
        eprintln!("trace: contexts of the threads, {}", crate::common::rss_trace());
    }
    let raw = run.src.raw.clone();
    // what the forms ask of the configuration: one for all the threads (ST-38)
    let form_shared = std::sync::Arc::new(super::form::Shared::new(&run.ctx));
    // the weight of an object: its own streams as stored. A thread waits with an object while those in work with it
    // would weigh more than the budget (unless none is in work): large binary templates on all cores at once are
    // what made the memory of a large configuration grow (ST-38)
    let weight = |o: &Obj| -> usize {
        let own = |n: &str| raw.size(n);
        own(&o.id) + (0..=12).map(|k| own(&format!("{}.{k}", o.id))).sum::<usize>()
    };
    let weights: Vec<usize> = objects.iter().map(weight).collect();
    let budget = crate::common::heavy_budget_bytes();

    let load = (std::sync::Mutex::new(0usize), std::sync::Condvar::new());

    std::thread::scope(|sc| {
        for mut ctx in ctxs {
            let raw = raw.clone();
            let (next, outs, load, weights) = (&next, &outs, &load, &weights);
            let form_shared = form_shared.clone();
            sc.spawn(move || {
                let src = Src::shared(raw);
                ctx.notes.clear();
                let mut w = Run { src: &src, ctx, files: BTreeMap::new(), notes: Vec::new(), form_shared: Some(form_shared) };
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(o) = objects.get(i) else { break };
                    let wt = weights[i];
                    {
                        let mut g = load.0.lock().unwrap();
                        while budget > 0 && *g > 0 && *g + wt > budget {
                            g = load.1.wait(g).unwrap();
                        }
                        *g += wt.max(1);
                    }
                    w.one_object(o);
                    src.forget_trees();
                    let mut files = std::mem::take(&mut w.files);
                    if let Some(sink) = sink {
                        let list = file_bytes(std::mem::take(&mut files));
                        let n = list.len();
                        let r = sink(list);
                        let mut g = sunk.lock().unwrap();
                        g.0 += n;
                        if let Err(e) = r {
                            g.1.get_or_insert(e);
                        }
                    }
                    *load.0.lock().unwrap() -= wt.max(1);
                    load.1.notify_all();
                    *outs[i].lock().unwrap() = ObjectOut {
                        files,
                        notes: std::mem::take(&mut w.notes),
                        ctx_notes: std::mem::take(&mut w.ctx.notes),
                    };
                }
            });
        }
    });
    for out in outs {
        let out = out.into_inner().unwrap();
        run.files.extend(out.files);
        run.notes.extend(out.notes);
        run.ctx.notes.extend(out.ctx_notes);
    }
}

impl<'s> Run<'s> {
    /// The files of one object (or why it has none).
    fn one_object(&mut self, o: &Obj) {
        let Some(kind) = &o.kind else {
            self.notes.push(format!("Неизвестный вид объекта {} ({})", o.cls, o.id));
            return;
        };
        if kind == "Queue" && self.ctx.profile != "854" {
            self.notes.push(format!("Queue.{}: требуется формат XML 2.22", if o.name.is_empty() { &o.id } else { &o.name }));
            return;
        }
        if o.name.is_empty() {
            self.notes.push(format!("Не найден блок имени объекта {kind} ({})", o.id));
            return;
        }
        self.ctx.me = None;
        self.ctx.cur = None;
        self.object_files(o);
    }
    fn put(&mut self, path: String, text: String) {
        self.files.insert(path, File::Text(text));
    }
    fn put_bin(&mut self, path: String, data: Vec<u8>) {
        self.files.insert(path, File::Bin(data));
    }

    // ------------------------------------------------------------ pass 1

    /// index: names and types of a record by its InternalInfo template.
    fn index(&mut self, kind: &str, rec: &Rec, full: &str, owner: Option<&str>, defined: &mut Vec<(String, Rc<B>, String)>, tree: Option<&Rc<B>>) {
        let ctx = &mut self.ctx;
        let rk = rules_of(&ctx.fmt, kind, &rec.sig, false);
        if !ctx.ext && kind == "Table" {
            if let Some(t) = rk.and_then(|r| r.get("props")).and_then(|p| p.get("TableDataType")) {
                if property("TableDataType", t, rec, ctx).as_deref() == Some("<TableDataType>ObjectData</TableDataType>") {
                    ctx.external_object_tables.insert(full.to_string());
                }
            }
        }
        if kind == "DefinedType" {
            if let Some(t) = rk.and_then(|r| r.get("props")).and_then(|p| p.get("Type")) {
                if property("Type", t, rec, ctx).unwrap_or_else(|| "null".into()).contains("xs:string") {
                    ctx.string_sets.insert(full.to_string());
                }
                if let Some(tree) = tree {
                    defined.push((full.to_string(), tree.clone(), rec.id.clone()));
                }
            }
        }
        let Some(rk) = rk else { return };
        let Some(tpl) = rstr(rk, "internal").filter(|t| !t.is_empty() && *t != "-") else { return };
        let Some(t) = internal_lines(tpl, rec, owner, kind) else { return };
        let lines: Vec<&str> = t.split(NL).collect();
        for (i, l) in lines.iter().enumerate() {
            if let Some(m) = crate::re!(r#"<xr:GeneratedType name="([^"]+)" category="([^"]+)">"#).captures(l) {
                if let Some(tid) = lines.get(i + 1).and_then(|n| crate::re!(r"<xr:TypeId>([^<]+)").captures(n)) {
                    ctx.types.insert(tid[1].to_string(), m[1].to_string());
                }
            }
        }
    }

    fn index_name(&mut self, id: &str, name: String, kind: &str, tag: &str, full: &str) {
        if let Some(prev) = self.ctx.names.get(id) {
            if *prev != name {
                self.ctx.duplicate_member_names.push((prev.clone(), id.to_string()));
            }
        }
        self.ctx.names.insert(id.to_string(), name.clone());
        if kind == "Task" && tag == "AddressingAttribute" {
            self.ctx.task_addressing.entry(full.to_string()).or_default().push(name);
        }
    }

    fn index_members(&mut self, kind: &str, t: &Rc<B>, full: &str, members: &mut Vec<MemberRec>, defined: &mut Vec<(String, Rc<B>, String)>) {
        let mut groups = Vec::new();
        groups_in(t, 0, 6, &mut groups);
        let tags = r(&["memberTags", kind]);
        for g in groups {
            let gl = g.items();
            let Some(tag) = tok(gl.first()).and_then(|c| tags.get(c)).and_then(Value::as_str) else { continue };
            for item in &gl[2..] {
                if let Some(sid) = tok(Some(item)) {
                    let Some(mt) = self.src.tree(sid) else { continue };
                    let Some(mr) = record_of(&mt, Some(sid), false) else { continue };
                    self.index_name(sid, format!("{full}.{tag}.{}", mr.name), kind, tag, full);
                    let mname = self.ctx.names[sid].clone();
                    if kind == "Subsystem" {
                        self.index_members(kind, &mt, &mname, members, defined);
                        continue;
                    }
                    if matches!(tag, "Recalculation" | "Table" | "Cube" | "DimensionTable") {
                        let owner = if tag == "DimensionTable" {
                            full.split('.').enumerate().filter(|(i, _)| *i == 1 || *i == 3).map(|x| x.1).collect::<Vec<_>>().join(".")
                        } else {
                            full.rsplit('.').next().unwrap_or("").to_string()
                        };
                        let mut mr = mr;
                        mr.kind = tag.into();
                        self.index(tag, &mr, &mname, Some(&owner), defined, Some(&mt));
                        self.index_members(tag, &mt, &mname, members, defined);
                    }
                    continue;
                }
                let Some(hp) = head_path(item, None) else { continue };
                let nb = hp[hp.len() - 1].items();
                let mid = nb.get(1).and_then(|h| h.items().get(2)).map(js_str).unwrap_or_default();
                let mname = st(nb.get(2)).unwrap_or("").to_string();
                let mfull = format!("{full}.{tag}.{mname}");
                self.index_name(&mid, mfull.clone(), kind, tag, full);
                let item_rc = Rc::new(item.clone());
                if let Some(mut mrec) = record_of(&item_rc, Some(&mid), false) {
                    let mk = format!("{kind}/{tag}");
                    mrec.kind = mk.clone();
                    members.push(MemberRec { id: mid.clone(), kind: mk.clone(), item: item_rc.clone() });
                    let owner = full.rsplit('.').next().unwrap_or("").to_string();
                    self.index(&mk, &mrec, &mfull, Some(&owner), defined, None);
                }
                // members of a member: a tabular section's attributes
                let sub_tags = r(&["memberTags", &format!("{kind}/{tag}")]);
                let mut sg = Vec::new();
                groups_in(item, 0, 6, &mut sg);
                for y in sg {
                    let yl = y.items();
                    let Some(sub) = tok(yl.first()).and_then(|c| sub_tags.get(c)).and_then(Value::as_str) else { continue };
                    for z in &yl[2..] {
                        if z.list().is_none() {
                            continue;
                        }
                        let Some(h) = head_path(z, None) else { continue };
                        let hnb = h[h.len() - 1].items();
                        let sid = hnb.get(1).and_then(|x| x.items().get(2)).map(js_str).unwrap_or_default();
                        let sname = st(hnb.get(2)).unwrap_or("").to_string();
                        self.index_name(&sid, format!("{mfull}.{sub}.{sname}"), kind, "", full);
                        let z_rc = Rc::new(z.clone());
                        if record_of(&z_rc, Some(&sid), false).is_some() {
                            members.push(MemberRec { id: sid, kind: format!("{kind}/{sub}"), item: z_rc });
                        }
                    }
                }
            }
        }
    }

    fn pass1(&mut self, objects: &mut [Obj]) {
        let mut members: Vec<MemberRec> = Vec::new();
        let mut defined: Vec<(String, Rc<B>, String)> = Vec::new();
        let mut ref_checks: Vec<(String, Rc<B>, String, String)> = Vec::new();
        let mut owner_checks: Vec<(String, Rc<B>, String, String)> = Vec::new();
        for o in objects.iter_mut() {
            let Some(kind) = o.kind.clone() else { continue };
            let Some(t) = self.src.tree(&o.id) else { continue };
            let Some(mut rec) = record_of(&t, Some(&o.id), false) else { continue };
            rec.kind = kind.clone();
            o.name = rec.name.clone();
            o.belong = rec.nb.get(5).map(js_str);
            let full = format!("{kind}.{}", rec.name);
            self.ctx.names.insert(o.id.clone(), full.clone());
            if kind == "Constant" {
                if let Some(body) = t.items().get(1).and_then(|b| b.list()) {
                    let pattern = super::rec::at_path(&body[1], ".1.2").and_then(|x| x.list());
                    let storage = pattern.is_some_and(|p| p[1..].iter().any(|v| v.list().is_some_and(|v| tok(v.get(1)) == Some("e199ca70-93cf-46ce-a54b-6edc88c3a296"))));
                    if storage && pattern.is_some_and(|p| p.len() == 2) {
                        self.ctx.constants_value_storage.insert(o.id.clone());
                    }
                    let legacy = tok(body.first()) == Some("11") && body.len() == 11 && (tok(body.get(7)) == Some("1") || rec.sig == "11/11>24/22>2/3");
                    let current = matches!(tok(body.first()), Some("14" | "16")) && tok(body.get(11)) == Some("1");
                    if (legacy || current) && body.get(10).map(js_str).is_some_and(|x| is_uuid(&x)) {
                        self.ctx.constants_use_always.insert(o.id.clone(), if storage { "storage" } else { "value" }.into());
                    }
                }
            }
            self.index(&kind, &rec, &full, None, &mut defined, Some(&t));
            let rs = rules_of(&self.ctx.profile, &kind, &rec.sig, !self.ctx.ext);
            let props = rs.and_then(|r| r.get("props"));
            let pv = |tag: &str, ctx: &Ctx| -> Option<String> { props.and_then(|p| p.get(tag)).and_then(|q| property(tag, q, &rec, ctx)) };
            let inner = |s: Option<String>| s.and_then(|s| crate::re!(r">([^<]*)<").captures(&s).map(|m| m[1].to_string()));
            let own_rec = !self.ctx.ext || super::conv::belongs_own(&rec);
            if kind == "CommonAttribute" {
                self.index_common_attribute(&rec, rs);
            }
            if pv("UseStandardCommands", &self.ctx).as_deref() == Some("<UseStandardCommands>false</UseStandardCommands>") {
                self.ctx.no_std_commands.insert(o.id.clone());
            }
            if !self.ctx.ext && kind == "DataProcessor" {
                let p = |t: &str| props.and_then(|p| p.get(t)).and_then(|q| rstr(q, "path")).filter(|x| !x.is_empty());
                if let (Some(a), Some(b)) = (p("DefaultForm"), p("AuxiliaryForm")) {
                    if tok(at(&rec, a)) == Some(NIL) && tok(at(&rec, b)) == Some(NIL) {
                        self.ctx.no_processor_open_command.insert(o.id.clone());
                    }
                }
            }
            let wm = if kind == "InformationRegister" { pv("WriteMode", &self.ctx) } else { None };
            if wm.as_deref() == Some("<WriteMode>RecorderSubordinate</WriteMode>") {
                self.ctx.recorder_only.insert(o.id.clone());
            }
            if kind == "InformationRegister" && props.and_then(|p| p.get("InformationRegisterPeriodicity")).is_some() && own_rec {
                if let Some(pm) = inner(pv("InformationRegisterPeriodicity", &self.ctx)) {
                    self.ctx.periodic.insert(o.id.clone(), pm != "Nonperiodical");
                    if pm == "Nonperiodical" {
                        self.ctx.table_lacks.entry(full.clone()).or_default().insert("Period".into());
                    }
                    if pm == "RecorderPosition" && self.ctx.recorder_only.contains(&o.id) {
                        self.ctx.recorder_position.insert(full.clone());
                    }
                }
                if props.and_then(|p| p.get("WriteMode")).is_some() && !self.ctx.recorder_only.contains(&o.id) {
                    let lk = self.ctx.table_lacks.entry(full.clone()).or_default();
                    for x in ["Recorder", "LineNumber", "Active"] {
                        lk.insert(x.into());
                    }
                }
            }
            if kind == "AccumulationRegister" && own_rec && pv("RegisterType", &self.ctx).as_deref() == Some("<RegisterType>Turnovers</RegisterType>") {
                self.ctx.table_lacks.entry(full.clone()).or_default().insert("RecordType".into());
            }
            if props.is_some_and(|p| p.get("BasedOn").is_some() || p.get("Owners").is_some()) {
                ref_checks.push((o.id.clone(), t.clone(), o.id.clone(), kind.clone()));
            }
            if (kind == "Catalog" || kind == "ChartOfCharacteristicTypes") && props.is_some() && own_rec {
                let mut lacks = HashSet::new();
                let hier = inner(pv("Hierarchical", &self.ctx));
                if hier.as_deref() == Some("false") {
                    lacks.insert("Parent".to_string());
                    lacks.insert("IsFolder".to_string());
                } else if self.ctx.ext && hier.as_deref() == Some("true") {
                    self.ctx.own_hierarchical.insert(o.id.clone());
                }
                if inner(pv("HierarchyType", &self.ctx)).as_deref() == Some("HierarchyOfItems") {
                    lacks.insert("IsFolder".into());
                }
                if inner(pv("CodeLength", &self.ctx)).as_deref() == Some("0") {
                    lacks.insert("Code".into());
                }
                if inner(pv("DescriptionLength", &self.ctx)).as_deref() == Some("0") {
                    lacks.insert("Description".into());
                }
                if kind == "Catalog" && props.and_then(|p| p.get("Owners")).is_some() {
                    owner_checks.push((full.clone(), t.clone(), o.id.clone(), kind.clone()));
                }
                self.ctx.table_lacks.insert(full.clone(), lacks);
            }
            if kind == "Document" && props.and_then(|p| p.get("Posting")).is_some() {
                let posting = pv("Posting", &self.ctx);
                match posting.as_deref() {
                    Some("<Posting>Allow</Posting>") => {
                        self.ctx.cached_document_posting.insert(full.clone(), true);
                    }
                    Some("<Posting>Deny</Posting>") => {
                        self.ctx.cached_document_posting.insert(full.clone(), false);
                        let conv = props.and_then(|p| p.get("Posting")).and_then(|q| rstr(q, "conv"));
                        if conv != Some("const") && own_rec {
                            self.ctx.table_lacks.entry(full.clone()).or_default().insert("Posted".into());
                        }
                    }
                    _ => {}
                }
            }
            if kind == "Document" && own_rec && pv("NumberLength", &self.ctx).as_deref() == Some("<NumberLength>0</NumberLength>") {
                self.ctx.table_lacks.entry(full.clone()).or_default().insert("Number".into());
            }
            if kind == "DocumentJournal" && (!self.ctx.ext || o.belong.as_deref() == Some("0")) {
                if let Some(p) = props.and_then(|p| p.get("RegisteredDocuments")).and_then(|q| rstr(q, "path")) {
                    if let Some(d) = super::conv::mdref_ids(at(&rec, p)).filter(|d| !d.is_empty()) {
                        self.ctx.journal_documents.insert(o.id.clone(), d);
                    }
                }
            }
            drop(rec);
            self.index_members(&kind, &t, &full, &mut members, &mut defined);
            self.index_predefined(&kind, &full, &o.id);
        }
        // owners and what an object is based on, once all names are known
        for (full, t, id, kind) in owner_checks {
            let mut rec = record_of(&t, Some(&id), false).unwrap();
            rec.kind = kind.clone();
            let rs = rules_of(&self.ctx.profile, &kind, &rec.sig, !self.ctx.ext);
            let q = rs.and_then(|r| r.get("props")).and_then(|p| p.get("Owners"));
            let x = q.and_then(|q| property("Owners", q, &rec, &self.ctx)).unwrap_or_default();
            if !x.contains("<xr:Item") {
                self.ctx.table_lacks.entry(full).or_default().insert("Owner".into());
            }
        }
        for (oid, t, id, kind) in ref_checks {
            let mut rec = record_of(&t, Some(&id), false).unwrap();
            rec.kind = kind.clone();
            let rs = rules_of(&self.ctx.profile, &kind, &rec.sig, !self.ctx.ext);
            let items = |tag: &str| -> Option<Vec<String>> {
                let q = rs.and_then(|r| r.get("props")).and_then(|p| p.get(tag))?;
                let x = property(tag, q, &rec, &self.ctx)?;
                Some(crate::re!(r"<xr:Item[^>]*>([^<]+)<").captures_iter(&x).map(|m| m[1].to_string()).collect())
            };
            let b = items("BasedOn");
            let w = items("Owners");
            if let Some(b) = b {
                self.ctx.based_on.insert(oid.clone(), !b.is_empty());
            }
            if let Some(w) = w {
                if !(self.ctx.ext && w.is_empty() && super::rec::sat(&rec, "@belong") == "1") {
                    self.ctx.owners.insert(oid.clone(), w);
                }
            }
        }
        let names = self.ctx.names.clone();
        for attr in self.ctx.common_attributes.values_mut() {
            let objects = std::mem::take(&mut attr.objects);
            for (id, u) in objects {
                if let Some(n) = names.get(&id) {
                    attr.objects.insert(n.clone(), u);
                }
            }
        }
        self.after_members(members, defined);
    }

    fn index_common_attribute(&mut self, rec: &Rec, rules: Option<&Value>) {
        let Some(content) = super::rec::at_path(rec.root, ".1.2").and_then(|c| c.list()) else { return };
        if !tok(content.get(1)).is_some_and(is_digits) {
            return;
        }
        let p = |t: &str| rules.and_then(|r| r.get("props")).and_then(|ps| ps.get(t)).and_then(|q| property(t, q, rec, &self.ctx));
        let automatic = p("AutoUse").as_deref() == Some("<AutoUse>Use</AutoUse>");
        let separated = p("DataSeparation").as_deref() == Some("<DataSeparation>Separate</DataSeparation>");
        let simultaneous = separated && p("SeparatedDataUse").as_deref() == Some("<SeparatedDataUse>IndependentlyAndSimultaneously</SeparatedDataUse>");
        let mut a = CommonAttr::default();
        let mut i = 2;
        while i + 1 < content.len() {
            if let Some(c) = content[i + 1].list() {
                a.objects.insert(js_str(&content[i]), c.get(1).map(js_str).unwrap_or_default());
            }
            i += 2;
        }
        a.automatic = automatic;
        a.separated = separated;
        a.simultaneous = simultaneous;
        self.ctx.common_attributes.insert(rec.name.clone(), a);
    }

    fn index_predefined(&mut self, kind: &str, full: &str, id: &str) {
        let pd = r(&["predef", kind]);
        let Some(suffix) = pd["suffix"].as_str() else { return };
        if let Some(t) = self.src.tree(&format!("{id}{suffix}")) {
            super::predef::index_predefined(&mut self.ctx, kind, full, &t);
        }
    }

    fn after_members(&mut self, members: Vec<MemberRec>, defined: Vec<(String, Rc<B>, String)>) {
        let mut query_references: Vec<(String, Vec<String>)> = Vec::new();
        let mut member_defined: Vec<(String, String)> = Vec::new();
        for m in &members {
            let Some(mut mr) = record_of(&m.item, Some(&m.id), false) else { continue };
            mr.kind = m.kind.clone();
            let rk = rules_of(&self.ctx.fmt, &m.kind, &mr.sig, false);
            let props = rk.and_then(|r| r.get("props"));
            let tx = props.and_then(|p| p.get("Type")).and_then(|q| property("Type", q, &mr, &self.ctx));
            if crate::re!(r"^(?:Catalog/Attribute|InformationRegister/(?:Attribute|Resource))$").is_match(&m.kind) {
                if props.and_then(|p| p.get("PasswordMode")).and_then(|q| property("PasswordMode", q, &mr, &self.ctx)).as_deref() == Some("<PasswordMode>true</PasswordMode>") {
                    if let Some(n) = self.ctx.names.get(&m.id) {
                        let n: Vec<&str> = n.split('.').collect();
                        if n.len() == 4 {
                            self.ctx.masked_list_fields.insert(format!("{}.{}.{}", n[0], n[1], n[3]).to_lowercase());
                        }
                    }
                }
            }
            if !self.ctx.ext || self.ctx.with_parent {
                if let Some(t) = closed_reference_targets(tx.as_deref()) {
                    query_references.push((m.id.clone(), t));
                }
            }
            if let Some(tx) = &tx {
                let ts: Vec<String> = crate::re!(r"cfg:(\w+)Ref\.[^<]+").find_iter(tx).map(|x| x.as_str().to_string()).collect();
                if ts.len() == 1 {
                    let k = crate::re!(r"^cfg:(\w+)Ref\..*$").replace(&ts[0], "$1").into_owned();
                    self.ctx.ref_kinds.insert(m.id.clone(), k);
                    self.ctx.ref_types.insert(m.id.clone(), ts[0][4..].to_string());
                } else if ts.is_empty() && tx.matches("<v8:TypeSet>").count() == 1 && !tx.contains("<v8:Type>") {
                    if let Some(dm) = crate::re!(r"<v8:TypeSet>cfg:(DefinedType\.[^<]+)</v8:TypeSet>").captures(tx) {
                        member_defined.push((m.id.clone(), dm[1].to_string()));
                    }
                }
                if let Some(rs) = crate::re!(r"^<Type>\s*<v8:Type>(cfg:(?:Accounting|Accumulation|Calculation|Information)RegisterRecordSet\.[^<]+)</v8:Type>\s*</Type>$").captures(tx) {
                    self.ctx.record_set_types.insert(m.id.clone(), rs[1].to_string());
                }
                if let Some(mt) = crate::re!(r"^<Type>\s*<v8:Type>(v8:(?:StandardBeginningDate|StandardPeriod|ValueListType))</v8:Type>\s*</Type>$").captures(tx) {
                    self.ctx.metadata_member_types.insert(m.id.clone(), mt[1].to_string());
                }
                if crate::re!(r"<v8:Type[ >]").find_iter(tx).count() == 1 && tx.contains("dcsset:SettingsComposer<") {
                    self.ctx.composers.insert(m.id.clone());
                }
            }
            if m.kind.ends_with("/Dimension") && props.and_then(|p| p.get("Master")).and_then(|q| property("Master", q, &mr, &self.ctx)).as_deref() == Some("<Master>true</Master>") {
                if self.ctx.masters.insert(m.id.clone()) {
                    self.ctx.masters_order.push(m.id.clone());
                }
            }
            if m.kind == "DocumentJournal/Column" {
                if let Some(c) = mr.root.items().first().and_then(|c| c.list()) {
                    if c.get(2).and_then(|x| x.list()).is_some_and(|x| tok(x.first()) == Some("0")) {
                        self.ctx.untyped_columns.insert(m.id.clone());
                    }
                }
            }
        }
        let mut defined_targets: HashMap<String, Vec<String>> = HashMap::new();
        let mut untyped_defined: HashSet<String> = HashSet::new();
        for (full, tree, id) in &defined {
            let Some(mut dr) = record_of(tree, Some(id), false) else { continue };
            dr.kind = "DefinedType".into();
            let rd = rules_of(&self.ctx.fmt, "DefinedType", &dr.sig, false);
            let tx = rd.and_then(|r| r.get("props")).and_then(|p| p.get("Type")).and_then(|q| property("Type", q, &dr, &self.ctx));
            if let Some(tx) = &tx {
                let ts: Vec<String> = crate::re!(r"cfg:\w+Ref\.[^<]+").find_iter(tx).map(|x| x.as_str()[4..].to_string()).collect();
                if !ts.is_empty() {
                    self.ctx.defined_refs.insert(full.clone(), ts);
                }
            }
            if !self.ctx.ext || self.ctx.with_parent {
                if let Some(t) = closed_reference_targets(tx.as_deref()) {
                    defined_targets.insert(full.clone(), t);
                }
            }
            if rd.is_some() && !crate::re!(r"<v8:Type(?:Set)?>").is_match(tx.as_deref().unwrap_or("")) {
                untyped_defined.insert(full.clone());
            }
        }
        for (id, d) in &member_defined {
            if untyped_defined.contains(d) {
                self.ctx.untyped_members.insert(id.clone());
            }
            if let Some(dr) = self.ctx.defined_refs.get(d).filter(|x| x.len() == 1) {
                let k = crate::re!(r"^(\w+)Ref\..*$").replace(&dr[0], "$1").into_owned();
                let t = dr[0].clone();
                self.ctx.ref_kinds.insert(id.clone(), k);
                self.ctx.ref_types.insert(id.clone(), t);
            }
            if let Some(t) = defined_targets.get(d) {
                query_references.retain(|q| q.0 != *id);
                query_references.push((id.clone(), t.clone()));
            }
        }
        for (id, targets) in query_references {
            if let Some(m) = crate::re!(r"^([^.]+\.[^.]+(?:\.TabularSection\.[^.]+)?)\.(?:Attribute|Dimension|Resource)\.([^.]+)$").captures(self.ctx.names.get(&id).map(String::as_str).unwrap_or("")) {
                self.ctx.query_reference_members.insert(format!("{}.{}", &m[1], &m[2]).to_lowercase(), targets);
            }
        }
    }

    // ------------------------------------------------------------ pass 2

    fn module_text(&self, bytes: &[u8]) -> Option<String> {
        crate::from_bin::external::module_text(bytes)
    }

    fn object_files(&mut self, o: &Obj) {
        let kind = o.kind.clone().unwrap_or_default();
        let dir = r(&["dirs", &kind]).as_str();
        if dir.is_none() && o.base.is_none() {
            self.notes.push(format!("Нет каталога для вида {kind}"));
            return;
        }
        let base = o.base.clone().unwrap_or_else(|| format!("{}/{}", dir.unwrap_or(""), o.name));
        self.ctx.me = self.ctx.names.get(&o.id).cloned();
        let Some(t) = self.src.tree(&o.id) else { return };
        let Some(rec) = record_of(&t, Some(&o.id), false) else { return };
        let rk = rules_of(&self.ctx.fmt, &kind, &rec.sig, false);
        let tags = r(&["memberTags", &kind]);
        self.ctx.cur = Some(Cur { kind: kind.clone(), full: self.ctx.names.get(&o.id).cloned().unwrap_or_default() });
        let mut by_tag: Vec<(String, Vec<B>)> = Vec::new();
        let mut groups = Vec::new();
        groups_in(&t, 0, 6, &mut groups);
        for g in groups {
            let gl = g.items();
            if let Some(tag) = tok(gl.first()).and_then(|c| tags.get(c)).and_then(Value::as_str) {
                let e = match by_tag.iter().position(|x| x.0 == tag) {
                    Some(i) => i,
                    None => {
                        by_tag.push((tag.to_string(), Vec::new()));
                        by_tag.len() - 1
                    }
                };
                by_tag[e].1.extend(gl[2..].iter().cloned());
            }
        }
        let has = |tag: &str| by_tag.iter().any(|x| x.0 == tag);
        let mut order: Vec<String> = children_of(rk).unwrap_or_else(|| by_tag.iter().map(|x| x.0.clone()).collect());
        let form_before_template = kind == "Enum" || !self.ctx.ext && self.ctx.fmt == "83" && kind == "Catalog" && rec.sig == "47/53>0/2";
        let pos = |order: &[String], t: &str| order.iter().position(|x| x == t);
        if form_before_template && has("Form") && has("Template") && pos(&order, "Template").is_some() && pos(&order, "Form") > pos(&order, "Template") {
            order = order.into_iter().map(|t| if t == "Form" { "Template".into() } else if t == "Template" { "Form".into() } else { t }).collect();
        }
        if !self.ctx.ext && self.ctx.fmt == "85" && kind == "InformationRegister" && rec.sig == "29/36>0/2" && pos(&order, "Command").is_some() && pos(&order, "Command") < pos(&order, "Template") {
            order = order.into_iter().map(|t| if t == "Command" { "Template".into() } else if t == "Template" { "Command".into() } else { t }).collect();
        }
        let extra: Vec<String> = by_tag.iter().map(|x| x.0.clone()).filter(|k| !order.contains(k)).collect();
        order.extend(extra);
        let mut children: Vec<String> = Vec::new();
        let mut file_members: Vec<(String, String)> = Vec::new();
        for tag in &order {
            let Some(items) = by_tag.iter().find(|x| &x.0 == tag).map(|x| x.1.clone()) else { continue };
            for it in &items {
                if let Some(sid) = tok(Some(it)) {
                    let Some(mt) = self.src.tree(sid) else { continue };
                    let Some(mr) = record_of(&mt, Some(sid), false) else { continue };
                    file_members.push((tag.clone(), sid.to_string()));
                    children.push(format!("<{tag}>{}</{tag}>", esc(&mr.name)));
                } else {
                    let Some(hp) = head_path(it, None) else { continue };
                    let mid = hp[hp.len() - 1].items().get(1).and_then(|h| h.items().get(2)).map(js_str).unwrap_or_default();
                    let Some(mut mrec) = record_of(it, Some(&mid), false) else { continue };
                    let mname = mrec.name.clone();
                    let line = self.member_lines(&format!("{kind}/{tag}"), &mut mrec, Some(&o.name), &format!("{base}:{tag}.{mname}"), "");
                    children.push(line);
                    if tag == "Command" {
                        if let Some(b) = self.src.load(&format!("{mid}.2")).filter(|b| !b.is_empty()) {
                            if let Some(t) = self.module_text(&b) {
                                self.put(format!("{base}/Commands/{mname}/Ext/CommandModule.bsl"), t);
                            }
                        }
                    }
                }
            }
        }
        let mut rec = rec;
        let mut notes = std::mem::take(&mut self.notes);
        let el = element_lines(&self.ctx, &kind, &mut rec, o.owner.as_deref(), &mut notes, &base, &children, "");
        self.notes = notes;
        let desc = metadata_object(&self.ctx, &el);
        self.put(format!("{base}.xml"), desc.clone());
        match kind.as_str() {
            "CommonForm" => self.form_files(o, &o.id, &rec, &base),
            "CommonTemplate" => {
                let tt = self.template_type(&format!("{base}.xml"));
                self.template_files(&o.id, &o.name, &tt, &base);
            }
            "ScheduledJob" => {
                if let Some(t) = self.src.tree(&format!("{}.0", o.id)) {
                    if let Some(x) = super::extra::schedule_xml(&self.ctx, &t, &mut self.notes, &base) {
                        self.put(format!("{base}/Ext/Schedule.xml"), x);
                    }
                }
            }
            "ExchangePlan" => {
                if let Some(t) = self.src.tree(&format!("{}.1", o.id)) {
                    let x = super::extra::exchange_content(&self.ctx, &t, &mut self.notes, &base);
                    self.put(format!("{base}/Ext/Content.xml"), x);
                }
            }
            "XDTOPackage" => {
                if let Some(b) = self.src.load(&format!("{}.0", o.id)).filter(|b| !b.is_empty()) {
                    let data = if b.starts_with(&[0xef, 0xbb]) { b.to_vec() } else { [&[0xef, 0xbb, 0xbf][..], &b].concat() };
                    self.files.insert(format!("{base}/Ext/Package.bin"), File::Bin(data));
                }
            }
            // a WS reference: <id>.0 is a container of 0.wsdl and the schemas it imports
            "WSReference" => {
                if let Some(b) = self.src.load(&format!("{}.0", o.id)).filter(|b| !b.is_empty()) {
                    match crate::container::format::Container::parse_any(&b) {
                        Ok(c) => {
                            for e in &c.entries {
                                let d = if crate::container::format::Container::is_container(&e.data) { e.data.clone() } else { crate::container::format::inflate(&e.data).unwrap_or_else(|| e.data.clone()) };
                                if e.name == "0.wsdl" {
                                    let text = utf8(&d);
                                    let text = text.trim_start_matches('\u{feff}');
                                    let text = super::wsdl::canonical_wsdl_namespaces(text);
                                    self.put(format!("{base}/Ext/WSDefinition.xml"), format!("{}{text}", crate::from_bin::BOM));
                                } else {
                                    self.put_bin(format!("{base}/Ext/{}", e.name), d);
                                }
                            }
                        }
                        Err(e) => self.notes.push(format!("{base}: WS-ссылка не разобрана ({e})")),
                    }
                }
            }
            // an interface of the ordinary application: its stream as it is
            "Interface" => {
                if let Some(b) = self.src.load(&format!("{}.0", o.id)).filter(|b| !b.is_empty()) {
                    self.files.insert(format!("{base}/Ext/Interface.bin"), File::Bin(b.to_vec()));
                }
            }
            _ => self.role_files(o, &base, &desc),
        }
        self.additional_indexes(o, &base);
        self.aggregates(o, &base);
        self.module_files(o, &base);
        for (tag, id) in file_members {
            self.member_files(o, &tag, &id, &base);
        }
    }

    fn template_type(&self, path: &str) -> String {
        match self.files.get(path) {
            Some(File::Text(x)) => crate::re!(r"<TemplateType>([^<]+)<").captures(x).map(|m| m[1].to_string()).unwrap_or_default(),
            _ => String::new(),
        }
    }

    fn member_lines(&mut self, kind: &str, rec: &mut Rec, owner: Option<&str>, where_: &str, owner_kind: &str) -> String {
        let tags = r(&["memberTags", kind]);
        let mut rk = rules_of(&self.ctx.fmt, kind, &rec.sig, false);
        if self.ctx.ext && super::rec::sat(rec, "@belong") == "1" {
            if let Some(o) = rk.and_then(|r| r.get("order")).and_then(Value::as_array) {
                if !o.iter().any(|x| x.as_str() == Some("ObjectBelonging")) {
                    if let Some(all) = r(&["kinds", &self.ctx.fmt, kind]).as_object() {
                        if let Some((s, v)) = all.iter().find(|(_, v)| v.get("order").and_then(Value::as_array).is_some_and(|o| o.iter().any(|x| x.as_str() == Some("ObjectBelonging")))) {
                            rk = Some(v);
                            rec.sig = s.clone();
                        }
                    }
                }
            }
        }
        let mut by_tag: Vec<(String, Vec<&B>)> = Vec::new();
        let mut groups = Vec::new();
        groups_in(rec.root, 0, 6, &mut groups);
        for g in groups {
            let gl = g.items();
            if let Some(tag) = tok(gl.first()).and_then(|c| tags.get(c)).and_then(Value::as_str) {
                match by_tag.iter_mut().find(|x| x.0 == tag) {
                    Some(e) => e.1.extend(gl[2..].iter()),
                    None => by_tag.push((tag.to_string(), gl[2..].iter().collect())),
                }
            }
        }
        let order = children_of(rk).unwrap_or_else(|| by_tag.iter().map(|x| x.0.clone()).collect());
        let mut children = Vec::new();
        let head = kind.split('/').next().unwrap_or(kind).to_string();
        for tag in order {
            let Some(items) = by_tag.iter().find(|x| x.0 == tag).map(|x| x.1.clone()) else { continue };
            for it in items {
                if it.list().is_none() {
                    continue;
                }
                let Some(hp) = head_path(it, None) else { continue };
                let mid = hp[hp.len() - 1].items().get(1).and_then(|h| h.items().get(2)).map(js_str).unwrap_or_default();
                let Some(mut mr) = record_of(it, Some(&mid), false) else { continue };
                let w = format!("{where_}.{tag}.{}", mr.name);
                let owner_name = rec.name.clone();
                children.push(self.member_lines(&format!("{head}/{tag}"), &mut mr, Some(&owner_name), &w, kind));
            }
        }
        let mut notes = std::mem::take(&mut self.notes);
        let el = element_lines(&self.ctx, kind, rec, owner, &mut notes, where_, &children, owner_kind);
        self.notes = notes;
        el
    }

    fn module_files(&mut self, o: &Obj, base: &str) {
        let kind = o.kind.clone().unwrap_or_default();
        if let Some(mods) = r(&["modules", &kind]).as_array() {
            for m in mods {
                let (Some(suffix), Some(file)) = (m.get(0).and_then(Value::as_str), m.get(1).and_then(Value::as_str)) else { continue };
                let Some(b) = self.src.load(&format!("{}{suffix}", o.id)) else { continue };
                if b.is_empty() && !self.ctx.ext {
                    continue;
                }
                match self.module_text(&b) {
                    Some(t) => self.put(format!("{base}/Ext/{file}"), t),
                    None => {
                        let b = b.to_vec();
                        self.put_bin(format!("{base}/Ext/{}", file.strip_suffix(".bsl").map(|f| format!("{f}.bin")).unwrap_or(file.to_string())), b)
                    }
                }
            }
        }
        if kind == "CommonForm" {
            return;
        }
        let suffixes: &[&str] = if matches!(kind.as_str(), "Table" | "Cube" | "DimensionTable") { &[".0"] } else { &[".1", ".0", ".5"] };
        self.help_files(&o.id, base, suffixes);
    }

    pub fn help_files(&mut self, id: &str, base: &str, suffixes: &[&str]) {
        if base.starts_with("CommonTemplates/") {
            return;
        }
        let is_help = |b: &[u8]| {
            let head = utf8(&b[..b.len().min(64)]);
            !b.is_empty() && crate::re!(r#"^\x{feff}?\{\d+,\d+,""#).is_match(&head)
        };
        let Some(data) = suffixes.iter().find_map(|s| self.src.load(&format!("{id}{s}")).filter(|b| is_help(b))) else { return };
        let ext = if base.is_empty() { "Ext/".to_string() } else { format!("{base}/Ext/") };
        let mut out: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        let mut notes = Vec::new();
        crate::from_bin::external::add_help(&mut out, &ext, &data, ext_version(&self.ctx), &mut notes);
        self.notes.extend(notes);
        for (k, v) in out {
            if k.ends_with(".html") && k.starts_with(&format!("{ext}Help/")) {
                let page = super::extra::html_link_page(&self.ctx, &String::from_utf8_lossy(&v));
                self.put(k, page);
            } else if k.ends_with(".html") || k.ends_with(".xml") {
                self.put(k, String::from_utf8_lossy(&v).into_owned());
            } else {
                self.put_bin(k, v);
            }
        }
    }

    fn additional_indexes(&mut self, o: &Obj, base: &str) {
        let kind = o.kind.as_deref().unwrap_or("");
        let suffix = match kind {
            "Catalog" => ".1d",
            "Document" | "InformationRegister" => ".3",
            "AccumulationRegister" => ".4",
            "DocumentJournal" => ".2",
            _ => return,
        };
        let Some(b) = self.src.load(&format!("{}{suffix}", o.id)).filter(|b| !b.is_empty()) else { return };
        let text = utf8(&b);
        if !text.chars().take(80).collect::<String>().contains("4b3b32e1-14f6-4ce8-b4c4-1bc85a74237e") {
            return;
        }
        match super::extra::additional_indexes(&self.ctx, kind, &text, base) {
            Ok((x, bad)) => {
                if bad > 0 {
                    self.notes.push(format!("{base}: в дополнительных индексах не опознано полей: {bad}"));
                }
                self.put(format!("{base}/Ext/AdditionalIndexes.xml"), x);
            }
            Err(e) => self.notes.push(format!("{base}: дополнительные индексы не разобраны ({e})")),
        }
    }

    fn aggregates(&mut self, o: &Obj, base: &str) {
        if o.kind.as_deref() != Some("AccumulationRegister") {
            return;
        }
        let Some(b) = self.src.load(&format!("{}.3", o.id)).filter(|b| !b.is_empty()) else { return };
        let text = utf8(&b);
        match super::extra::aggregates(&self.ctx, &text) {
            Ok((x, bad)) => {
                if bad > 0 {
                    self.notes.push(format!("{base}: в агрегатах не опознано измерений: {bad}"));
                }
                self.put(format!("{base}/Ext/Aggregates.xml"), x);
            }
            Err(e) => self.notes.push(format!("{base}: агрегаты не разобраны ({e})")),
        }
    }

    fn member_files(&mut self, o: &Obj, tag: &str, id: &str, base: &str) {
        let Some(dir) = r(&["memberDirs", tag]).as_str() else { return };
        let Some(mt) = self.src.tree(id) else { return };
        let Some(mut mr) = record_of(&mt, Some(id), false) else { return };
        let mbase = format!("{base}/{dir}/{}", mr.name);
        if tag == "Subsystem" || matches!(tag, "Table" | "Cube" | "DimensionTable") {
            let owner = match tag {
                "Subsystem" => None,
                "DimensionTable" => Some(format!("{}.{}", o.owner.clone().unwrap_or_default(), o.name)),
                _ => Some(o.name.clone()),
            };
            let sub = Obj { id: id.into(), cls: String::new(), kind: Some(tag.into()), name: mr.name.clone(), belong: None, base: Some(mbase), owner };
            let (me, cur) = (self.ctx.me.clone(), self.ctx.cur.clone());
            self.object_files(&sub);
            self.ctx.me = me;
            self.ctx.cur = cur;
            return;
        }
        let el = if tag == "Recalculation" {
            self.member_lines(tag, &mut mr, Some(&o.name), &mbase, "")
        } else {
            let mut notes = std::mem::take(&mut self.notes);
            let el = element_lines(&self.ctx, tag, &mut mr, Some(&o.name), &mut notes, &mbase, &[], "");
            self.notes = notes;
            el
        };
        let desc = metadata_object(&self.ctx, &el);
        self.put(format!("{mbase}.xml"), desc);
        if tag == "Form" {
            self.form_files(o, id, &mr, &mbase);
        } else if tag == "Template" {
            let tt = self.template_type(&format!("{mbase}.xml"));
            self.template_files(id, &mr.name, &tt, &mbase);
        }
    }

    fn template_files(&mut self, id: &str, name: &str, tt: &str, mbase: &str) {
        let mut notes = Vec::new();
        // the stream is read in place, not copied: a binary template can be 100 MB (ST-38c)
        let outs = {
            let Some(b) = self.src.load(&format!("{id}.0")) else { return };
            super::extra::template_content(&self.ctx, name, tt, &b, &mut notes)
        };
        self.notes.extend(notes.into_iter().map(|n| format!("{mbase}: {n}")));
        for (f, d) in outs {
            // htmlLinks: an HTML template's pages link metadata and pictures by name
            let d = match d {
                File::Bin(b) if tt == "HTMLDocument" && f.starts_with("Template/") && f.ends_with(".html") => {
                    File::Text(super::extra::html_link_page(&self.ctx, &String::from_utf8_lossy(&b)))
                }
                d => d,
            };
            self.files.insert(format!("{mbase}/Ext/{f}"), d);
        }
    }

    fn form_files(&mut self, o: &Obj, id: &str, rec: &Rec, mbase: &str) {
        let desc_path = format!("{mbase}.xml");
        let desc = match self.files.remove(&desc_path) {
            Some(File::Text(t)) => Some(t),
            Some(f) => {
                self.files.insert(desc_path.clone(), f);
                None
            }
            None => None,
        };
        self.help_files(id, mbase, &[".1", ".0", ".5"]);
        let b = self.src.load(&format!("{id}.0")).map(|b| b.to_vec());
        let adopted = self.ctx.ext && tok(rec.nb.get(5)) == Some("1");
        if let Some(d) = desc {
            let d = match &b {
                Some(b) if !adopted => crate::from_bin::external::with_form_type(&d, crate::from_bin::external::managed_content(b)),
                _ => d,
            };
            self.put(desc_path, d);
        }
        let Some(b) = b else { return };
        let s = utf8(&b);
        if !s.starts_with('{') {
            self.put_bin(format!("{mbase}/Ext/Form.bin"), b);
            return;
        }
        match super::form::form_files(self, o, id, rec, &s) {
            Ok(out) => {
                for (p, f) in out.files {
                    self.files.insert(format!("{mbase}/Ext/{p}"), f);
                }
                for n in out.notes {
                    self.notes.push(format!("{mbase}: {n}"));
                }
            }
            Err(e) => {
                self.put_bin(format!("{mbase}/Ext/Form.bin"), b);
                self.notes.push(format!("{mbase}: обычная или нераспознанная форма ({e})"));
            }
        }
    }

    fn role_files(&mut self, o: &Obj, base: &str, desc: &str) {
        let kind = o.kind.as_deref().unwrap_or("");
        let pd = r(&["predef", kind]);
        if pd.is_object() {
            let suffix = pd["suffix"].as_str().unwrap_or("");
            let Some(t) = self.src.tree(&format!("{}{suffix}", o.id)) else { return };
            let mut options = super::predef::PredefOptions::default();
            if kind == "Catalog" && (!self.ctx.ext || o.belong.as_deref() == Some("0")) && desc.contains("<CodeType>String</CodeType>") {
                options.code_length = crate::re!(r"<CodeLength>(\d{1,4})</CodeLength>").captures(desc).and_then(|c| c[1].parse().ok());
                options.fixed_code = desc.contains("<CodeAllowedLength>Fixed</CodeAllowedLength>");
            }
            let mut notes = Vec::new();
            if let Some(x) = super::predef::predef_xml(&self.ctx, kind, &t, &mut notes, base, o.belong.as_deref(), &options) {
                self.put(format!("{base}/Ext/Predefined.xml"), x);
            }
            self.notes.extend(notes);
            return;
        }
        match kind {
            "BusinessProcess" => {
                if let Some(t) = self.src.tree(&format!("{}.7", o.id)) {
                    let mut notes = Vec::new();
                    for (p, f) in super::flowchart::flowchart_files(&self.ctx, &t, desc, base, &mut notes) {
                        self.files.insert(p, f);
                    }
                    self.notes.extend(notes);
                }
            }
            "Subsystem" => {
                if let Some(t) = self.src.tree(&format!("{}.1", o.id)) {
                    let mut notes = Vec::new();
                    if let Some(x) = super::extra::ci_xml(&self.ctx, &t, &mut notes, base) {
                        self.put(format!("{base}/Ext/CommandInterface.xml"), x);
                    }
                    self.notes.extend(notes);
                }
            }
            "CommonPicture" => {
                if let Some(t) = self.src.tree(&format!("{}.0", o.id)) {
                    if let Some((xml, file)) = super::extra::picture_content(&t) {
                        let mut lines = vec![
                            format!("<ExtPicture xmlns=\"http://v8.1c.ru/8.3/xcf/extrnprops\" xmlns:xr=\"http://v8.1c.ru/8.3/xcf/readable\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" version=\"{}\">", ext_version(&self.ctx)),
                            "\t<Picture>".to_string(),
                        ];
                        lines.extend(xml.iter().map(|l| format!("\t\t{l}")));
                        lines.push("\t</Picture>".into());
                        lines.push("</ExtPicture>".into());
                        self.put(format!("{base}/Ext/Picture.xml"), document_of(&lines));
                        if let Some((n, d)) = file {
                            self.put_bin(format!("{base}/Ext/Picture/{n}"), d);
                        }
                    }
                }
            }
            "Role" => {
                if let Some(t) = self.src.tree(&format!("{}.0", o.id)) {
                    let mut notes = Vec::new();
                    let own = self.ctx.ext && o.belong.as_deref() == Some("0");
                    if let Some(x) = super::rights::rights_xml(&self.ctx, &t, &mut notes, base, own) {
                        self.put(format!("{base}/Ext/Rights.xml"), x);
                    }
                    self.notes.extend(notes);
                }
            }
            _ => {}
        }
    }

    // ------------------------------------------------------------ the root

    fn config_record(&self, cfg: &Rc<B>) -> Option<(String, String, String)> {
        let sec = cfg.items().iter().filter(|s| s.list().is_some_and(|l| tok(l.first()) == Some(CONFIG_PROPS))).last()?;
        let hp = head_path(sec, None)?;
        let nb = hp[hp.len() - 1].items();
        let pid = nb.get(1).and_then(|h| h.items().get(2)).map(js_str)?;
        let sig = signature(&head_path(cfg, Some(&pid))?, 0);
        Some((pid, sig, st(nb.get(2)).unwrap_or("").to_string()))
    }
    fn config_rec<'a>(&self, cfg: &'a B, pid: &str, root_id: &str) -> Option<Rec<'a>> {
        let hp = head_path(cfg, Some(pid))?;
        let nb = hp[hp.len() - 1].items();
        Some(Rec { root: cfg, nb, sig: signature(&hp, 0), id: root_id.into(), name: st(nb.get(2)).unwrap_or("").into(), kind: String::new(), type_xml: None })
    }

    fn root_props(&mut self, cfg: &Rc<B>, root_id: &str) {
        self.ctx.root_id = root_id.into();
        let Some((pid, _, name)) = self.config_record(cfg) else { return };
        self.ctx.names.entry(root_id.into()).or_insert_with(|| format!("Configuration.{name}"));
        self.ctx.config_properties_id = pid.clone();
        let Some(mut crec) = self.config_rec(cfg, &pid, root_id) else { return };
        let ctext = element_lines(&self.ctx, "Configuration", &mut crec, None, &mut Vec::new(), "Configuration", &[], "");
        if let Some(m) = crate::re!(r"<ScriptVariant>(Russian|English)</").captures(&ctext) {
            self.ctx.script_variant = Some(m[1].to_string());
        }
        let mode = xml_compatibility_mode(&ctext, false);
        self.ctx.main_compatibility_mode = mode;
        let compatibility = mode.or_else(|| xml_compatibility_mode(&ctext, true));
        if let Some(c) = compatibility {
            self.ctx.compat = Some(c);
            self.ctx.any_ib = any_infobase_reference(self.ctx.ext, Some(c), self.ctx.any_ib);
        }
    }

    fn configuration_files(&mut self, cfg: &Rc<B>, root_id: &str, groups: &[Group]) {
        let Some((pid, _, name)) = self.config_record(cfg) else {
            self.notes.push("Не найдены свойства конфигурации".into());
            return;
        };
        self.ctx.config_name = name;
        let mut by_tag: Vec<(String, Vec<String>)> = Vec::new();
        for g in groups {
            let Some(kind) = r(&["classes", &g.cls]).as_str() else { continue };
            for id in &g.ids {
                if let Some(n) = self.ctx.names.get(id) {
                    let short = n.split('.').skip(1).collect::<Vec<_>>().join(".");
                    match by_tag.iter_mut().find(|x| x.0 == kind) {
                        Some(e) => e.1.push(short),
                        None => by_tag.push((kind.to_string(), vec![short])),
                    }
                }
            }
        }
        let mut crec = self.config_rec(cfg, &pid, root_id).unwrap();
        let rk = rules_of(&self.ctx.fmt, "Configuration", &crec.sig, false);
        let order = children_of(rk).unwrap_or_else(|| by_tag.iter().map(|x| x.0.clone()).collect());
        let mut children = Vec::new();
        for tag in order {
            if let Some(e) = by_tag.iter().find(|x| x.0 == tag) {
                for n in &e.1 {
                    children.push(format!("<{tag}>{}</{tag}>", esc(n)));
                }
            }
        }
        let mut notes = std::mem::take(&mut self.notes);
        let el = element_lines(&self.ctx, "Configuration", &mut crec, None, &mut notes, "Configuration", &children, "");
        self.notes = notes;
        let x = metadata_object(&self.ctx, &el);
        self.put("Configuration.xml".into(), x);
        if let Some(mods) = r(&["modules", "Configuration"]).as_array() {
            for m in mods {
                let (Some(suffix), Some(file)) = (m.get(0).and_then(Value::as_str), m.get(1).and_then(Value::as_str)) else { continue };
                let Some(b) = self.src.load(&format!("{pid}{suffix}")).filter(|b| !b.is_empty()) else { continue };
                if let Some(t) = self.module_text(&b) {
                    self.put(format!("Ext/{file}"), t);
                }
            }
        }
        self.root_ext_files(&pid);
    }

    fn root_ext_files(&mut self, id: &str) {
        if let Some(b) = self.src.load(&format!("{id}.10")).filter(|b| !b.is_empty()) {
            let b = b.to_vec();
            self.put_bin("Ext/MobileClientSignature.bin".into(), b);
        }
        self.help_files(id, "", &[".3"]);
        if let Some(b) = self.src.load(&format!("{id}.4")).filter(|b| !b.is_empty()) {
            let b = b.to_vec();
            let head = utf8(&b[..b.len().min(4096)]);
            self.put_bin("Ext/ParentConfigurations.bin".into(), b);
            if !crate::re!(r"^\x{feff}?\{[46],\d+,0(?:,|\})").is_match(&head) {
                self.notes.push("Родительские конфигурации: файлы .cf пока не выгружаются".into());
            }
        }
        for (suffix, file, label) in [(".9", "MainSectionCommandInterface.xml", "Основной раздел"), (".a", "CommandInterface.xml", "Конфигурация")] {
            if let Some(t) = self.src.tree(&format!("{id}{suffix}")) {
                let mut notes = Vec::new();
                if let Some(x) = super::extra::ci_xml(&self.ctx, &t, &mut notes, label) {
                    self.put(format!("Ext/{file}"), x);
                }
                self.notes.extend(notes);
            }
        }
        for (suffix, what) in [(".1", "Logo"), (".2", "Splash"), (".c", "MainSectionPicture")] {
            let Some(t) = self.src.tree(&format!("{id}{suffix}")) else { continue };
            if let Some((xml, file)) = super::extra::picture_content(&t) {
                let mut lines = vec![
                    format!("<ExtPicture xmlns=\"http://v8.1c.ru/8.3/xcf/extrnprops\" xmlns:xr=\"http://v8.1c.ru/8.3/xcf/readable\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" version=\"{}\">", ext_version(&self.ctx)),
                    "\t<Picture>".to_string(),
                ];
                lines.extend(xml.iter().map(|l| format!("\t\t{l}")));
                lines.push("\t</Picture>".into());
                lines.push("</ExtPicture>".into());
                self.put(format!("Ext/{what}.xml"), document_of(&lines));
                if let Some((n, d)) = file {
                    self.put_bin(format!("Ext/{what}/{n}"), d);
                }
            }
        }
        let mut notes = Vec::new();
        if let Some(t) = self.src.tree(&format!("{id}.8")) {
            if let Some(x) = super::root::home_page_xml(&self.ctx, &t, &mut notes) {
                self.put("Ext/HomePageWorkArea.xml".into(), x);
            }
        }
        if let Some(t) = self.src.tree(&format!("{id}.b")) {
            if let Some(x) = super::root::interface_xml(&t, &mut notes) {
                self.put("Ext/ClientApplicationInterface.xml".into(), x);
            }
        }
        if let Some(t) = self.src.tree(&format!("{id}.f")) {
            if let Some(x) = super::root::standalone_xml(&self.ctx, &t, &mut notes) {
                self.put("Ext/StandaloneConfigurationContent.bin".into(), x);
            }
        }
        self.notes.extend(notes);
    }

    // ------------------------------------------------------------ ConfigDumpInfo

    fn dump_info(&mut self, versions: &B, objects: &[Obj]) -> Option<String> {
        let ctx = &self.ctx;
        let start = if ctx.ext { 1 } else { 2 };
        let v = versions.list()?;
        let n: usize = tok(v.get(start - 1)).filter(|t| is_digits(t))?.parse().ok()?;
        if !ctx.ext && tok(v.first()) != Some("1") || v.len() != start + 2 * n {
            return None;
        }
        struct Row {
            id: String,
            name: String,
            version: Option<String>,
            children: Vec<(String, String)>,
        }
        let mut rows: Vec<Row> = Vec::new();
        let mut by_name: HashMap<String, usize> = HashMap::new();
        let mut ids: HashSet<String> = HashSet::new();
        let mut unknown: Vec<String> = Vec::new();
        let add_unknown = |u: String, unknown: &mut Vec<String>| {
            if !unknown.contains(&u) {
                unknown.push(u);
            }
        };
        let mut expected = 0i64;
        let mut first_unmatched: Option<String> = None;
        let registered: HashSet<&str> = objects.iter().map(|o| o.id.as_str()).collect();
        let mut i = start;
        while i < v.len() {
            let idv = &v[i];
            let stamp = v.get(i + 1);
            i += 2;
            let id = match idv {
                B::S(s) => s.clone(),
                B::T(t) => t.clone(),
                _ => {
                    expected += 1;
                    add_unknown("?".into(), &mut unknown);
                    continue;
                }
            };
            if matches!(id.as_str(), "" | "root" | "version" | "versions") {
                continue;
            }
            expected += 1;
            let mut name = ctx.names.get(&id).cloned();
            if name.is_none()
                && !ctx.ext
                && (id == ctx.config_properties_id
                    || id.starts_with(&format!("{}.", ctx.root_id)) && is_uuid(&id[ctx.root_id.len() + 1..])
                    || id.find('.').is_some_and(|p| p > 0) && !ctx.has(&id))
            {
                expected -= 1;
                continue;
            }
            if name.is_none() && id.find('.').is_some_and(|p| p > 0) {
                let parts: Vec<&str> = id.split('.').collect();
                let (owner, suffix) = (parts[0], parts[1]);
                if !ctx.ext && parts.len() == 2 && owner == ctx.config_properties_id && suffix == "d" {
                    expected -= 1;
                    continue;
                }
                let full = if owner == ctx.config_properties_id { ctx.names.get(&ctx.root_id).cloned() } else { ctx.names.get(owner).cloned() };
                if full.is_none() && parts.len() == 2 && suffix == "2" && is_uuid(owner) && !ctx.has(owner) {
                    expected -= 1;
                    continue;
                }
                let kind = full.as_ref().and_then(|f| f.split('.').enumerate().filter(|(j, _)| j % 2 == 0).map(|x| x.1).last().map(str::to_string));
                if ctx.ext && kind.as_deref() == Some("Language") && parts.len() == 2 && suffix == "0" && self.src.load(&id).is_some_and(|d| d.is_empty()) {
                    expected -= 1;
                    continue;
                }
                let k = kind.clone().unwrap_or_default();
                let module = r(&["modules", &k]).as_array().and_then(|a| a.iter().find(|m| m.get(0).and_then(Value::as_str) == Some(&format!(".{suffix}"))));
                let mut property_name = module.and_then(|m| m.get(1)).and_then(Value::as_str).map(|f| f.strip_suffix(".bsl").unwrap_or(f).to_string()).or_else(|| dump_stream_name(&k, suffix).map(str::to_string));
                let index_suffix = match k.as_str() {
                    "Catalog" => Some(".1d"),
                    "Document" | "InformationRegister" => Some(".3"),
                    "AccumulationRegister" => Some(".4"),
                    "DocumentJournal" => Some(".2"),
                    _ => None,
                };
                if property_name.is_none() && index_suffix == Some(&format!(".{suffix}")) {
                    property_name = Some("AdditionalIndexes".into());
                }
                if property_name.is_none() && suffix == "1" && crate::re!(r"^(Catalog|DataProcessor|Document|Report|SettingsStorage|ChartOfCalculationTypes)$").is_match(&k) {
                    property_name = Some("Help".into());
                }
                match (&full, &property_name) {
                    (Some(f), Some(p)) => name = Some(format!("{f}.{p}")),
                    _ => add_unknown(format!("{}.{suffix}", kind.unwrap_or_else(|| "?".into())), &mut unknown),
                }
            } else if name.is_none() {
                add_unknown("?".into(), &mut unknown);
            }
            let stamp_s = tok(stamp).map(str::to_string);
            if name.is_none() && !ctx.ext && stamp_s.as_deref() == Some(NIL) {
                let detached = id.split('.').next().unwrap_or("");
                if is_uuid(detached) && !ctx.names.contains_key(detached) && !registered.contains(detached) {
                    expected -= 1;
                    continue;
                }
            }
            let mut version = None;
            if let Some(s) = &stamp_s {
                if ctx.ext && crate::re!(r"^[A-Za-z0-9+/]{27}=$").is_match(s) {
                    version = Some(crate::from_bin::b64(s).iter().map(|b| format!("{b:02x}")).collect::<String>());
                } else if !ctx.ext && is_uuid(s) {
                    version = Some(config_version(s));
                }
            }
            let (Some(nm), Some(_)) = (&name, &version) else {
                first_unmatched.get_or_insert(id.clone());
                if let Some(nm) = &name {
                    add_unknown(nm.clone(), &mut unknown);
                }
                continue;
            };
            if by_name.contains_key(nm) {
                first_unmatched.get_or_insert(id.clone());
                add_unknown(nm.clone(), &mut unknown);
                continue;
            }
            if !ctx.ext && stamp_s.as_deref() == Some(NIL) && ctx.profile != "854" {
                version = None;
            }
            by_name.insert(nm.clone(), rows.len());
            rows.push(Row { id: id.clone(), name: nm.clone(), version, children: Vec::new() });
            ids.insert(id);
        }
        if rows.len() as i64 != expected {
            let detail = first_unmatched.map(|f| format!(". Первый поток {}", serde_json::to_string(&f.chars().take(128).collect::<String>()).unwrap_or_default())).unwrap_or_default();
            self.notes.push(format!("ConfigDumpInfo.xml: не сопоставлены потоки ({}){detail}", unknown.join(", ")));
            return None;
        }
        let add_member = |name: &str, id: &str, rows: &mut Vec<Row>| {
            if !is_uuid(id) || ids.contains(id) || ctx.parent_names.as_ref().is_some_and(|p| p.contains_key(id)) {
                return;
            }
            let mut parent = &name[..name.rfind('.').unwrap_or(0)];
            while !parent.is_empty() && !by_name.contains_key(parent) {
                parent = &parent[..parent.rfind('.').unwrap_or(0)];
            }
            if let Some(&p) = by_name.get(parent) {
                rows[p].children.push((id.to_string(), name.to_string()));
            }
        };
        for (id, name) in ctx.names.iter() {
            add_member(name, id, &mut rows);
        }
        for (name, id) in &ctx.duplicate_member_names {
            if ctx.names.get(id) != Some(name) {
                add_member(name, id, &mut rows);
            }
        }
        let mut out = vec![
            format!("<ConfigDumpInfo xmlns=\"http://v8.1c.ru/8.3/xcf/dumpinfo\" xmlns:xen=\"http://v8.1c.ru/8.3/xcf/enums\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" format=\"Hierarchical\" version=\"{}\">", ext_version(ctx)),
            "\t<ConfigVersions>".to_string(),
        ];
        let attrs = |id: &str, name: &str| format!("<Metadata name=\"{}\" id=\"{id}\"", esc(name));
        rows.sort_by(|a, b| a.name.encode_utf16().cmp(b.name.encode_utf16()));
        for row in &mut rows {
            let header = format!("\t\t{}{}", attrs(&row.id, &row.name), row.version.as_ref().map(|v| format!(" configVersion=\"{v}\"")).unwrap_or_default());
            if row.children.is_empty() {
                out.push(format!("{header}/>"));
                continue;
            }
            out.push(format!("{header}>"));
            row.children.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
            for (cid, cname) in &row.children {
                out.push(format!("\t\t\t{}/>", attrs(cid, cname)));
            }
            out.push("\t\t</Metadata>".into());
        }
        out.push("\t</ConfigVersions>".into());
        out.push("</ConfigDumpInfo>".into());
        Some(document_of(&out))
    }
}

fn dump_stream_name(kind: &str, suffix: &str) -> Option<&'static str> {
    Some(match (kind, suffix) {
        ("Configuration", "1") => "Logo",
        ("Configuration", "2") => "Splash",
        ("Configuration", "3") => "Help",
        ("Configuration", "4") => "ParentConfigurations",
        ("Configuration", "8") => "HomePageWorkArea",
        ("Configuration", "9") => "MainSectionCommandInterface",
        ("Configuration", "a") => "CommandInterface",
        ("Configuration", "b") => "ClientApplicationInterface",
        ("Configuration", "c") => "MainSectionPicture",
        ("Configuration", "f") => "StandaloneConfigurationContent",
        ("Configuration", "10") => "MobileClientSignature",
        ("Form" | "CommonForm", "0") => "Form",
        ("Form" | "CommonForm", "1") => "Help",
        ("Template" | "CommonTemplate", "0") => "Template",
        ("Command", "2") => "CommandModule",
        ("CommonCommand", "1") => "Help",
        ("CommonPicture", "0") => "Picture",
        ("DocumentJournal" | "Table" | "Cube" | "DimensionTable", "0") => "Help",
        ("Subsystem", "0") => "Help",
        ("Subsystem", "1") => "CommandInterface",
        ("AccountingRegister", "5") => "Help",
        ("AccumulationRegister", "0") => "Help",
        ("AccumulationRegister", "3") => "Aggregates",
        ("CalculationRegister" | "InformationRegister", "0") => "Help",
        ("BusinessProcess", "5") => "Help",
        ("BusinessProcess", "7") => "Flowchart",
        ("Task", "5") => "Help",
        ("ExchangePlan", "0") => "Help",
        ("ExchangePlan", "1") => "Content",
        ("Catalog", "1c") => "Predefined",
        ("ChartOfAccounts", "5") => "Help",
        ("ChartOfAccounts", "9") => "Predefined",
        ("ChartOfCharacteristicTypes", "5") => "Help",
        ("ChartOfCharacteristicTypes", "7") => "Predefined",
        ("ChartOfCalculationTypes", "2") => "Predefined",
        ("Role", "0") => "Rights",
        ("Interface", "0") => "Interface",
        ("Style", "0") => "Style",
        ("ScheduledJob", "0") => "Schedule",
        ("WSReference", "0") => "WSDefinition",
        ("XDTOPackage", "0") => "Package",
        _ => return None,
    })
}

fn config_version(id: &str) -> String {
    let parts: Vec<&str> = id.split('-').collect();
    let mut out = String::new();
    for p in &parts[..3] {
        let b: Vec<&str> = (0..p.len()).step_by(2).map(|i| &p[i..i + 2]).collect();
        out.extend(b.iter().rev().copied());
    }
    format!("{out}{}{}00000000", parts[3], parts[4])
}

fn closed_reference_targets(type_xml: Option<&str>) -> Option<Vec<String>> {
    let t = type_xml?;
    if t.is_empty() || crate::re!(r"<v8:TypeSet[ >]").is_match(t) {
        return None;
    }
    let types: Vec<&str> = crate::re!(r"<v8:Type>([^<]+)</v8:Type>").captures_iter(t).map(|m| m.get(1).unwrap().as_str()).collect();
    let reference = crate::re!(r"^cfg:\w+Ref\.[^.]+$");
    let scalar = crate::re!(r"^xs:(?:string|decimal|boolean|dateTime)$");
    if !types.iter().all(|x| reference.is_match(x) || scalar.is_match(x)) {
        return None;
    }
    let targets: Vec<String> = types
        .iter()
        .filter(|x| reference.is_match(x))
        .map(|x| {
            let s = &x[4..];
            let i = s.find("Ref.").unwrap();
            format!("{}.{}", &s[..i], &s[i + 4..]).to_lowercase()
        })
        .collect();
    (!targets.is_empty()).then_some(targets)
}

/// xmlCompatibilityMode: the configuration's (or the extension's) compatibility mode as a number.
fn xml_compatibility_mode(xml: &str, extension: bool) -> Option<u32> {
    let tag = if extension { "ConfigurationExtensionCompatibilityMode" } else { "CompatibilityMode" };
    let re = crate::from_bin::dyn_re(&format!(r"<{tag}>Version(\d+)_(\d+)_(\d+)</{tag}>")).ok()?;
    let m = re.captures(xml)?;
    Some(m[1].parse::<u32>().ok()? * 10000 + m[2].parse::<u32>().ok()? * 100 + m[3].parse::<u32>().ok()?)
}
fn any_infobase_reference(extension: bool, compatibility: Option<u32>, file_uses: bool) -> bool {
    let Some(c) = compatibility.filter(|c| *c > 0) else { return file_uses };
    c >= 80324 || (!extension && file_uses && c > 80308)
}

/// `.cf`/`.cfe` → the files of its XML dump. `format`: 83, 85 or 854 (by default the one that saved it).
pub fn unpack_configuration(bytes: &[u8], format: Option<&str>) -> Result<Export> {
    unpack_configuration_to(bytes.to_vec(), format, None)
}

/// The same, the objects' files given to `sink` as each object is written (see [`Sink`]).
/// It takes the bytes of the file to free them once the streams are read out of them (ST-38).
pub fn unpack_configuration_to(bytes: Vec<u8>, format: Option<&str>, sink: Option<Sink>) -> Result<Export> {
    let src = Src::new(&bytes)?;
    drop(bytes);
    unpack_src(src, format, sink)
}

/// The same from a file whose streams are read from it as the objects need them (ST-38).
pub fn unpack_configuration_file(path: &std::path::Path, format: Option<&str>, sink: Option<Sink>) -> Result<Export> {
    unpack_src(Src::open(path)?, format, sink)
}

fn unpack_src(src: Src, format: Option<&str>, sink: Option<Sink>) -> Result<Export> {
    let trace = std::env::var_os("EDTCONV_TRACE").is_some();
    let t0 = std::time::Instant::now();
    let lap = |what: &str| {
        if trace {
            eprintln!("trace: {what} {:.2} s, {}", t0.elapsed().as_secs_f64(), crate::common::rss_trace());
        }
    };
    lap("inflate");
    let mut is_ext = false;
    let mut version: u32 = 0;
    let mut extension_versions: Option<String> = None;
    let root_id = if src.has("root") {
        let t = utf8(&src.load("root").unwrap_or_default());
        crate::re!(r"^\s*\{2,([0-9a-f-]{36})[,}]").captures(&t).map(|m| m[1].to_string())
    } else {
        let t = utf8(&src.load("configinfo").ok_or_else(|| anyhow!("Не найден корневой объект"))?);
        let m = crate::re!(r"\{2,([0-9a-f-]{36}),").captures(&t);
        if let Some(v) = crate::re!(r"\{21[67],0,\s*\{(\d+)").captures(&t) {
            version = v[1].parse().unwrap_or(0);
        }
        if let Some(m) = &m {
            let end = m.get(0).unwrap().end();
            if let Some(close) = t[end..].find('}') {
                let rest = &t[end + close + 1..];
                if let Some(l) = crate::re!(r"^\s*,\s*(\{[\s\S]*)$").captures(rest) {
                    extension_versions = Some(l[1].to_string());
                }
            }
        }
        is_ext = true;
        m.map(|m| m[1].to_string())
    };
    let root_id = root_id.ok_or_else(|| anyhow!("Не найден корневой объект"))?;
    let cfg = src.tree(&root_id).ok_or_else(|| anyhow!("Не найден корневой объект"))?;
    let stored = src.load("version").map(|b| utf8(&b));
    if let Some(s) = &stored {
        if let Some(v) = crate::re!(r"\{21[67],0,\s*\{(\d+)").captures(s) {
            version = v[1].parse().unwrap_or(0);
        }
    }
    let html82 = stored.as_deref().is_some_and(|s| crate::re!(r"^\s*\{\s*\{216,0\s*\}\s*\}\s*$").is_match(s.trim_start_matches('\u{feff}')));
    let props = cfg.items().iter().find(|e| e.list().is_some_and(|l| tok(l.first()) == Some(CONFIG_PROPS)));
    let body = props.and_then(|p| super::rec::at_path(p, ".1.1")).and_then(|b| b.list());
    let modern = body.is_some_and(|b| tok(b.first()) == Some("79") && b.len() == 81);
    let stored_compat = if !is_ext {
        body.filter(|b| tok(b.first()) == Some("76") && b.len() == 77).and_then(|b| tok(b.get(26))).filter(|x| crate::re!(r"^80[1-9]\d\d$").is_match(x)).and_then(|x| x.parse::<u32>().ok()).unwrap_or(0)
    } else {
        0
    };
    let platform = version.max(stored_compat);
    // the record of 8.5 (79 cells) with the version of 8.3.16 is what 8.5.4 saves; a configuration that says 8.5.1
    // has the same record and is 8.5.1 (its platform exports 2.21). An extension's record 79 holds the properties
    // 8.5.4 brought (DefaultExtensionPropertyCheckAction and the others, 8.5.1 has none of them): it is 8.5.4 whatever
    // its version says (8.5.4 writes the extension's compatibility mode there, 8.5.1 for example).
    let source_profile = if platform >= 80504 || is_ext && modern {
        "854"
    } else if platform >= 80500 {
        "85"
    } else if modern {
        "854"
    } else {
        "83"
    };
    let profile = format.unwrap_or(source_profile).to_string();
    if !matches!(profile.as_str(), "83" | "85" | "854") {
        bail!("Неподдерживаемый профиль выгрузки: {profile}");
    }
    let fmt = if profile == "854" { "85" } else { profile.as_str() }.to_string();
    let mut groups: Vec<Group> = Vec::new();
    for sec in cfg.items().iter().skip(3) {
        let Some(sl) = sec.list() else { continue };
        if !tok(sl.first()).is_some_and(is_uuid) {
            continue;
        }
        fn walk(x: &B, d: usize, out: &mut Vec<Group>) {
            let Some(l) = x.list() else { return };
            if d > 4 {
                return;
            }
            if is_group(x) {
                out.push(Group { cls: js_str(&l[0]), ids: l[2..].iter().map(js_str).collect() });
                return;
            }
            for y in l {
                walk(y, d + 1, out);
            }
        }
        if let Some(b) = sl.get(1) {
            walk(b, 0, &mut groups);
        }
    }
    let mut ctx = Ctx { fmt, profile: profile.clone(), ext: is_ext, any_ib: version >= 80324, html82, ..Default::default() };
    ctx.streams = src.raw.names().into_iter().collect();
    let mut objects: Vec<Obj> = Vec::new();
    for g in &groups {
        let kind = r(&["classes", &g.cls]).as_str().map(str::to_string);
        for (i, id) in g.ids.iter().enumerate() {
            let _ = i;
            if kind.as_deref() == Some("StyleItem") {
                let n = ctx.style_item_order.len();
                ctx.style_item_order.insert(id.clone(), n);
            }
            objects.push(Obj { id: id.clone(), cls: g.cls.clone(), kind: kind.clone(), name: String::new(), belong: None, base: None, owner: None });
        }
    }
    let mut run = Run { src: &src, ctx, files: BTreeMap::new(), notes: Vec::new(), form_shared: None };
    run.pass1(&mut objects);
    lap("pass 1");
    run.root_props(&cfg, &root_id);
    // what pass 1 needs later it keeps itself; the threads read the streams again
    run.src.forget_trees();
    // 8 threads: a large configuration (9 600 objects) is written as fast as with 12–16 (the disk and the shared
    // parts wait), and each thread holds ~100 MB of its own; measured 21.12.2026: 8 — 18 s, 1.9 GB; 16 — 2.2 GB (ST-38)
    let threads = crate::common::threads(8);
    let sunk = std::sync::Mutex::new((0usize, None::<String>));
    let trace_obj = std::env::var_os("EDTCONV_TRACE_OBJECTS").is_some();
    if objects.len() >= crate::common::parallel_min() && threads > 1 && std::env::var_os("EDTCONV_SERIAL").is_none() {
        objects_parallel(&mut run, &objects, threads, sink, &sunk);
    } else {
        for o in &objects {
            match sink {
                None => run.one_object(o),
                Some(sink) => {
                    let before = std::mem::take(&mut run.files);
                    let hwm = trace_obj.then(hwm_mb);
                    run.one_object(o);
                    if let Some(h) = hwm {
                        let now = hwm_mb();
                        if now > h + 10 {
                            eprintln!("trace: object {} {} +{} MB (peak {} MB)", o.kind.as_deref().unwrap_or("?"), o.name, now - h, now);
                        }
                    }
                    run.src.forget_trees();
                    let list = file_bytes(std::mem::replace(&mut run.files, before));
                    let mut g = sunk.lock().unwrap();
                    g.0 += list.len();
                    if let Err(e) = sink(list) {
                        g.1.get_or_insert(e);
                    }
                }
            }
        }
    }
    let (streamed, sink_error) = sunk.into_inner().unwrap();
    if let Some(e) = sink_error {
        bail!("{e}");
    }
    lap("objects");
    run.ctx.me = None;
    run.ctx.cur = None;
    run.configuration_files(&cfg, &root_id, &groups);
    lap("configuration");
    let versions = if is_ext { extension_versions.as_deref().and_then(|v| parse(v).ok()) } else if src.has("versions") { src.tree("versions").map(|t| (*t).clone()) } else { None };
    if is_ext || src.has("versions") {
        match versions {
            Some(v) => {
                if let Some(x) = run.dump_info(&v, &objects) {
                    run.put("ConfigDumpInfo.xml".into(), x);
                }
            }
            None => run.notes.push("ConfigDumpInfo.xml: версии не прочитаны".into()),
        }
    }
    let name = run.ctx.config_name.clone();
    lap("dump info");
    let files = file_bytes(run.files).into_iter().collect();
    Ok(Export { name, kind: if is_ext { "ConfigurationExtension" } else { "Configuration" }.into(), format: profile, files, notes: run.notes, streamed })
}

#[allow(unused)]
fn _unused(_: &Value) -> Option<&str> {
    list(None).map(|_| "").or(so(None).is_empty().then_some("")).or(sv(&B::T(String::new())).is_empty().then_some(""))
}
