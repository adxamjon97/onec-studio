//! Infobase dump (.dt) without 1C, read-only (ST-39b).
//!
//! A .dt is `1CIBDmpF` + a version digit, then raw deflate. Inside is a stream of tagged values: the low 5 bits
//! of a tag give the type (digits 0..9, u8/u16/u32/i64, GUID, UTF-16 and 8-bit strings), bit 0x20 closes the
//! group before the value, bit 0x40 opens a group after it (the value then has children). Learned from our own
//! dumps (`ibcmd infobase dump`) and the public description of the tags (infostart, article 1865138).
//!
//! Top level: `CompatibilityMode`, `CustomFlag`…, then `Folder` items (Config, ConfigSave, Params, Files,
//! DepotFiles, ConfigCAS, ConfigCASSave) whose rows are stored files {name, created, modified, attributes, size,
//! data in chunks}, `Users`, `PasswordPolicies`, and `DataBase`: the schema of the tables (fields with type,
//! length, precision, subtables) and then one item of rows per table (subtables right after their table).
//! A row is the field values in order, with a `1` between them.
//!
//! The file is read as a stream: [`Dump::open`] keeps the summary (no data); [`folder_files`] and [`rows`] read
//! the stream again for what they need, so a dump of any size fits in memory.
use crate::config::StoredFile;
use anyhow::{bail, Context, Result};
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};

/// One value of the stream.
#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    None,
    Int(i64),
    Guid([u8; 16]),
    Str(String),
    Bytes(Vec<u8>),
}

impl Val {
    pub fn int(&self) -> Option<i64> {
        match self {
            Val::Int(i) => Some(*i),
            _ => None,
        }
    }
    /// 8-bit strings (names) as text.
    pub fn text(&self) -> Option<String> {
        match self {
            Val::Str(s) => Some(s.clone()),
            Val::Bytes(b) => std::str::from_utf8(b).ok().map(str::to_string),
            _ => None,
        }
    }
}

struct Tok {
    close: bool,
    open: bool,
    val: Val,
}

/// Tokens of the inflated stream.
struct Lexer<R: Read> {
    r: R,
    /// Bytes of 8-bit strings longer than this are skipped, not kept (data of files when only a summary is read).
    keep: usize,
}

impl<R: Read> Lexer<R> {
    fn byte(&mut self) -> Result<Option<u8>> {
        let mut b = [0u8; 1];
        loop {
            match self.r.read(&mut b) {
                Ok(0) => return Ok(None),
                Ok(_) => return Ok(Some(b[0])),
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e.into()),
            }
        }
    }
    fn bytes<const N: usize>(&mut self) -> Result<[u8; N]> {
        let mut b = [0u8; N];
        self.r.read_exact(&mut b).context("файл .dt обрывается")?;
        Ok(b)
    }
    fn blob(&mut self, n: u64, wide: bool) -> Result<Val> {
        let len = if wide { n * 2 } else { n };
        if !wide && len as usize > self.keep {
            std::io::copy(&mut (&mut self.r).take(len), &mut std::io::sink())?;
            return Ok(Val::Bytes(Vec::new()));
        }
        let mut v = vec![0u8; len as usize];
        self.r.read_exact(&mut v).context("файл .dt обрывается")?;
        Ok(if wide {
            let u: Vec<u16> = v.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            Val::Str(String::from_utf16_lossy(&u))
        } else {
            Val::Bytes(v)
        })
    }
    fn next(&mut self) -> Result<Option<Tok>> {
        let Some(t) = self.byte()? else { return Ok(None) };
        let ty = t & 0x1f;
        let val = match ty {
            0 => Val::None,
            1..=0x0a => Val::Int((ty - 1) as i64),
            0x0b => Val::Int(self.bytes::<1>()?[0] as i64),
            0x0d => Val::Int(u16::from_le_bytes(self.bytes()?) as i64),
            0x0f => Val::Int(u32::from_le_bytes(self.bytes()?) as i64),
            0x11 => Val::Int(i64::from_le_bytes(self.bytes()?)),
            // negative integers: the even tag after each unsigned size holds the magnitude (seen in 1C's own
            // template .dt as 0x0e + u16 among amounts; not met in our own dumps, the sign is inferred)
            0x0c => Val::Int(-(self.bytes::<1>()?[0] as i64)),
            0x0e => Val::Int(-(u16::from_le_bytes(self.bytes()?) as i64)),
            0x10 => Val::Int(-(u32::from_le_bytes(self.bytes()?) as i64)),
            0x15 => Val::Guid(self.bytes()?),
            // a number with a fraction: the tag is followed by its text as an 8-bit string ("7160.6")
            0x16 => {
                let inner = self.byte()?.context("файл .dt обрывается")?;
                let n = match inner & 0x1f {
                    0x1a => self.bytes::<1>()?[0] as u64,
                    0x1b => u16::from_le_bytes(self.bytes()?) as u64,
                    _ => bail!("после тега числа {t:#04x} — тег {inner:#04x}, а не строка"),
                };
                let mut v = vec![0u8; n as usize];
                self.r.read_exact(&mut v).context("файл .dt обрывается")?;
                Val::Str(String::from_utf8_lossy(&v).into_owned())
            }
            0x17 => {
                let n = self.bytes::<1>()?[0] as u64;
                self.blob(n, true)?
            }
            0x18 => {
                let n = u16::from_le_bytes(self.bytes()?) as u64;
                self.blob(n, true)?
            }
            0x19 => {
                let n = u64::from_le_bytes(self.bytes()?);
                self.blob(n, true)?
            }
            0x1a => {
                let n = self.bytes::<1>()?[0] as u64;
                self.blob(n, false)?
            }
            0x1b => {
                let n = u16::from_le_bytes(self.bytes()?) as u64;
                self.blob(n, false)?
            }
            0x1c => {
                let n = u64::from_le_bytes(self.bytes()?);
                self.blob(n, false)?
            }
            _ => bail!("неизвестный тег {t:#04x} в .dt"),
        };
        Ok(Some(Tok { close: t & 0x20 != 0, open: t & 0x40 != 0, val }))
    }
}

/// A value with its group.
#[derive(Clone, Debug, Default)]
pub struct Node {
    pub v: Option<Val>,
    pub kids: Vec<Node>,
    /// Number of children, also when they were read and dropped.
    pub n: usize,
}

impl Node {
    pub fn int(&self) -> Option<i64> {
        self.v.as_ref().and_then(Val::int)
    }
    pub fn text(&self) -> Option<String> {
        self.v.as_ref().and_then(Val::text)
    }
    fn kid(&self, i: usize) -> Option<&Node> {
        self.kids.get(i)
    }
    /// Bytes of a value stored in chunks (the children), or of the value itself.
    pub fn joined(&self) -> Vec<u8> {
        let mut out = Vec::new();
        if let Some(Val::Bytes(b)) = &self.v {
            out.extend_from_slice(b);
        }
        for k in &self.kids {
            match &k.v {
                Some(Val::Bytes(b)) => out.extend_from_slice(b),
                // a short chunk is written as a number (little-endian): one byte 0x31 as 49
                Some(Val::Int(i)) => out.extend_from_slice(&le_bytes(*i)),
                _ => {}
            }
        }
        out
    }
}

/// What a walk keeps and when it stops. `depth` 0 = a top-level item, `top` = its name, `index` = place in the parent.
trait Ctl {
    /// Whether the children of this group are stored (otherwise only counted).
    fn keep(&mut self, depth: usize, top: &str, index: usize) -> bool;
    /// A node at depth 0..=3 is complete; false stops the walk.
    fn done(&mut self, depth: usize, top: &str, index: usize, node: &Node) -> bool;
    /// Whether a complete node at `depth` stays in its parent (false: `done` took what it needed).
    fn hold(&self, _depth: usize) -> bool {
        true
    }
}

struct Frame {
    node: Node,
    store: bool,
}

/// Attaches a complete node to its parent (a top-level item goes to `ctl.done(0, …)`); false = stop.
fn attach(stack: &mut [Frame], n: Node, top: &str, top_index: &mut usize, ctl: &mut dyn Ctl) -> bool {
    let depth = stack.len();
    match stack.last_mut() {
        None => {
            let go = ctl.done(0, top, *top_index, &n);
            *top_index += 1;
            go
        }
        Some(p) => {
            let index = p.node.n;
            p.node.n += 1;
            let store = p.store;
            let go = depth > 3 || ctl.done(depth, top, index, &n);
            if store && ctl.hold(depth) {
                stack.last_mut().unwrap().node.kids.push(n);
            }
            go
        }
    }
}

/// Reads the stream and builds the groups, as `ctl` says.
fn walk<R: Read>(lx: &mut Lexer<R>, ctl: &mut dyn Ctl) -> Result<()> {
    let mut stack: Vec<Frame> = Vec::new();
    let mut top = String::new();
    let mut top_index = 0usize;
    while let Some(t) = lx.next()? {
        if t.close {
            let Some(f) = stack.pop() else { bail!("лишнее закрытие группы в .dt") };
            if !attach(&mut stack, f.node, &top, &mut top_index, ctl) {
                return Ok(());
            }
        }
        if matches!(t.val, Val::None) && !t.open {
            continue;
        }
        let n = Node { v: if matches!(t.val, Val::None) { None } else { Some(t.val) }, kids: Vec::new(), n: 0 };
        if stack.is_empty() {
            top = n.text().unwrap_or_default();
        }
        if t.open {
            let depth = stack.len();
            let index = stack.last().map_or(top_index, |p| p.node.n);
            let store = stack.last().is_none_or(|p| p.store) && ctl.keep(depth, &top, index);
            stack.push(Frame { node: n, store });
        } else if !attach(&mut stack, n, &top, &mut top_index, ctl) {
            return Ok(());
        }
    }
    while let Some(f) = stack.pop() {
        if !attach(&mut stack, f.node, &top, &mut top_index, ctl) {
            break;
        }
    }
    Ok(())
}

fn open_stream(path: &Path, keep: usize) -> Result<(u8, Lexer<impl Read>)> {
    let f = std::fs::File::open(path).with_context(|| format!("не открывается {}", path.display()))?;
    let mut r = BufReader::with_capacity(1 << 20, f);
    let mut h = [0u8; 9];
    r.read_exact(&mut h).context("файл короче заголовка .dt")?;
    if &h[..8] != b"1CIBDmpF" {
        bail!("это не выгрузка информационной базы .dt (нет заголовка 1CIBDmpF)");
    }
    let ver = h[8].wrapping_sub(b'0');
    let d = BufReader::with_capacity(1 << 20, flate2::read::DeflateDecoder::new(r));
    Ok((ver, Lexer { r: d, keep }))
}

/// A stored file of a folder (Config, Params…), without data.
#[derive(Clone, Debug, PartialEq)]
pub struct FileInfo {
    pub name: String,
    pub created: i64,
    pub modified: i64,
    pub size: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Folder {
    pub name: String,
    pub files: Vec<FileInfo>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub name: String,
    /// N number, S string, B binary, L boolean, T date, I blob, R reference, V row version (not in rows),
    /// `*` composite (several types: the value is a type code, then the value of that type)
    pub kind: char,
    pub len: i64,
    pub prec: i64,
    pub nullable: bool,
    /// Of a composite field: its parts in order (`E` type code, then `Q` reference to any table = table +
    /// reference, `R` reference to one table, `N`, `S`…).
    pub types: Vec<char>,
    /// A reference to any of several tables (as `Recorder`): stored as the table number and the reference.
    pub with_table: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TableInfo {
    pub name: String,
    /// Name of the table this subtable belongs to (empty for a table).
    pub parent: String,
    pub fields: Vec<Field>,
    pub indexes: Vec<String>,
    pub rows: u64,
}

/// What a .dt holds, read without its data.
#[derive(Clone, Debug, Default)]
pub struct Dump {
    pub path: PathBuf,
    pub version: u8,
    /// e.g. 80325 = 8.3.25
    pub compatibility: Option<i64>,
    pub params: Vec<(String, String)>,
    pub folders: Vec<Folder>,
    pub users: u64,
    pub tables: Vec<TableInfo>,
}

impl Dump {
    pub fn compatibility_text(&self) -> Option<String> {
        self.compatibility.map(|c| format!("{}.{}.{}", c / 10000, c / 100 % 100, c % 100))
    }
    pub fn folder(&self, name: &str) -> Option<&Folder> {
        self.folders.iter().find(|f| f.name.eq_ignore_ascii_case(name))
    }
    pub fn rows(&self) -> u64 {
        self.tables.iter().map(|t| t.rows).sum()
    }
    pub fn table_index(&self, name: &str) -> Option<usize> {
        self.tables.iter().position(|t| t.name.eq_ignore_ascii_case(name))
    }
}

fn file_info(row: &Node) -> Option<FileInfo> {
    // {name, 1, created, 1, modified, 1, attributes, 1, size, 1, data}
    Some(FileInfo {
        name: row.kid(0)?.text()?,
        created: row.kid(2).and_then(Node::int).unwrap_or(0),
        modified: row.kid(4).and_then(Node::int).unwrap_or(0),
        size: row.kid(8).and_then(Node::int).unwrap_or(0).max(0) as u64,
    })
}

fn table_info(t: &Node, parent: &str, parent_fields: &[Field], out: &mut Vec<TableInfo>) {
    // {name, kind, number, 0, fields{…}, subtables{…}, indexes{…}, …}
    let name = t.text().unwrap_or_default();
    let mut fields: Vec<Field> = t
        .kid(3)
        .map(|f| {
            f.kids
                .iter()
                .map(|f| {
                    let ty = f.kid(1).and_then(|k| k.kid(0));
                    let many = f.kid(1).is_some_and(|k| k.kids.len() > 1);
                    let types = if many {
                        // a reference part to any table is `Q` (table number and reference), to one table `R`
                        f.kid(1)
                            .map(|k| {
                                k.kids
                                    .iter()
                                    .filter_map(|t| {
                                        let c = char::from_u32(t.int()? as u32)?;
                                        Some(if c == 'R' && t.kid(3).and_then(Node::int) == Some(4) { 'Q' } else { c })
                                    })
                                    .collect()
                            })
                            .unwrap_or_default()
                    } else {
                        Vec::new()
                    };
                    // a reference type is {82, …, table name or 0, 3 | 4}: 4 — to any table, stored with its number
                    let with_table = !many && ty.and_then(|t| t.kid(3)).and_then(Node::int) == Some(4);
                    Field {
                        with_table,
                        types,
                        name: f.text().unwrap_or_default(),
                        kind: if many { '*' } else { ty.and_then(Node::int).and_then(|c| char::from_u32(c as u32)).unwrap_or('?') },
                        len: ty.and_then(|t| t.kid(0)).and_then(Node::int).unwrap_or(0) & 0x7fff_ffff,
                        prec: ty.and_then(|t| t.kid(1)).and_then(Node::int).unwrap_or(0),
                        nullable: f.kid(0).and_then(Node::int) == Some(1),
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    if !parent.is_empty() {
        // rows of a tabular section start with fields the schema does not list (as in the .1CD: the owner's
        // reference, the data separator of the owner, KeyField)
        let plain = |name: String, kind, len| Field { name, kind, len, prec: 0, nullable: false, types: Vec::new(), with_table: false };
        // (the separator only where the owner has one, its last field; not in tabular sections of exchange
        // plan nodes, as 1C's own template dump has it)
        let sep = parent_fields
            .last()
            .filter(|f| f.kind == 'N' && f.name.starts_with("Fld") && !parent.starts_with("Node"))
            .map(|f| plain(f.name.clone(), 'N', 7));
        let head: Vec<Field> = [Some(plain(format!("{parent}_ID"), 'R', 16)), sep, Some(plain("KeyField".into(), 'B', 4))].into_iter().flatten().collect();
        fields.splice(0..0, head);
    }
    let indexes = t.kid(5).map(|i| i.kids.iter().filter_map(Node::text).collect()).unwrap_or_default();
    let sub: Vec<&Node> = t.kid(4).map(|s| s.kids.iter().collect()).unwrap_or_default();
    out.push(TableInfo { name: name.clone(), parent: parent.to_string(), fields: fields.clone(), indexes, rows: 0 });
    for s in sub {
        table_info(s, &name, &fields, out);
    }
}

/// DataBase → (group) → item 0 = the schema, items 1.. = rows of the tables in order.
fn is_rows(top: &str, depth: usize, index: usize) -> bool {
    top == "DataBase" && depth == 2 && index >= 1
}

struct Summary {
    d: Dump,
    counts: Vec<u64>,
}

impl Ctl for Summary {
    fn keep(&mut self, depth: usize, top: &str, index: usize) -> bool {
        !is_rows(top, depth, index)
    }
    fn done(&mut self, depth: usize, top: &str, index: usize, n: &Node) -> bool {
        if is_rows(top, depth, index) {
            self.counts.push(n.n as u64);
            return true;
        }
        if depth != 0 {
            return true;
        }
        match top {
            "CompatibilityMode" => self.d.compatibility = n.kid(0).and_then(Node::int),
            "Folder" => {
                let name = n.kid(0).and_then(Node::text).unwrap_or_default();
                let files = n.kid(1).map(|r| r.kids.iter().filter_map(file_info).collect()).unwrap_or_default();
                self.d.folders.push(Folder { name, files });
            }
            "Users" => self.d.users = n.kid(0).map_or(0, |u| u.n as u64),
            "DataBase" => {
                if let Some(list) = n.kid(0).and_then(|g| g.kid(0)).and_then(|s| s.kid(0)) {
                    for t in &list.kids {
                        table_info(t, "", &[], &mut self.d.tables);
                    }
                }
            }
            "PasswordPolicies" => {}
            other => {
                let v: Vec<String> = n.kids.iter().map(show).collect();
                self.d.params.push((other.to_string(), v.join(" ")));
            }
        }
        true
    }
}

fn show(n: &Node) -> String {
    match &n.v {
        None | Some(Val::None) => String::new(),
        Some(Val::Int(i)) => i.to_string(),
        Some(Val::Guid(g)) => guid(g),
        Some(Val::Str(s)) => s.clone(),
        Some(Val::Bytes(b)) => match std::str::from_utf8(b) {
            Ok(s) if s.chars().all(|c| !c.is_control()) => s.to_string(),
            _ => format!("<{} байт>", b.len()),
        },
    }
}

/// A GUID value as the .1CD keeps a reference (`_IDRRef`): the last 8 bytes, then the third, second and first
/// groups — so a reference reads the same in a .dt and in the base (`3bbf09e5-4ce6-11e7-80d2-d9273252cdc1` →
/// `80d2d9273252cdc111e74ce63bbf09e5`).
fn guid(g: &[u8; 16]) -> String {
    format!(
        "{}{:04x}{:04x}{:08x}",
        hex(&g[8..16]),
        u16::from_le_bytes([g[6], g[7]]),
        u16::from_le_bytes([g[4], g[5]]),
        u32::from_le_bytes([g[0], g[1], g[2], g[3]])
    )
}

/// The bytes of a number as 1C writes short binary data: little-endian, as few as hold it (at least one).
fn le_bytes(i: i64) -> Vec<u8> {
    let n = 8 - (i as u64).leading_zeros() as usize / 8;
    i.to_le_bytes()[..n.max(1)].to_vec()
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Reads what the .dt holds (folders, tables, numbers of rows), without keeping data.
pub fn open(path: &Path) -> Result<Dump> {
    let (version, mut lx) = open_stream(path, 256)?;
    let mut s = Summary { d: Dump { path: path.to_path_buf(), version, ..Default::default() }, counts: Vec::new() };
    walk(&mut lx, &mut s)?;
    for (t, c) in s.d.tables.iter_mut().zip(&s.counts) {
        t.rows = *c;
    }
    Ok(s.d)
}

struct Grab<'a> {
    folder: &'a str,
    want: &'a dyn Fn(&str) -> bool,
    files: Vec<StoredFile>,
}

impl Ctl for Grab<'_> {
    fn keep(&mut self, _: usize, top: &str, _: usize) -> bool {
        top == "Folder"
    }
    fn done(&mut self, depth: usize, top: &str, _: usize, n: &Node) -> bool {
        if depth != 0 || top != "Folder" {
            return true;
        }
        if !n.kid(0).and_then(Node::text).is_some_and(|f| f.eq_ignore_ascii_case(self.folder)) {
            return true;
        }
        for r in n.kid(1).map(|r| r.kids.as_slice()).unwrap_or_default() {
            let Some(fi) = file_info(r) else { continue };
            if (self.want)(&fi.name) {
                let data = r.kid(10).map(Node::joined).unwrap_or_default();
                self.files.push(StoredFile { name: fi.name, created: civil(fi.created), modified: civil(fi.modified), data });
            }
        }
        false
    }
}

/// Files of a folder with their stored (deflated) data; `want(name)` picks them.
pub fn folder_files(path: &Path, folder: &str, want: &dyn Fn(&str) -> bool) -> Result<Vec<StoredFile>> {
    let (_, mut lx) = open_stream(path, usize::MAX)?;
    let mut g = Grab { folder, want, files: Vec::new() };
    walk(&mut lx, &mut g)?;
    Ok(g.files)
}

/// Saves the configuration of the dump (folder Config, or ConfigSave) as a .cf; returns the number of files.
pub fn save_cf(path: &Path, save: bool, out: &Path) -> Result<usize> {
    let folder = if save { "ConfigSave" } else { "Config" };
    let files: Vec<StoredFile> = folder_files(path, folder, &|n| n != "DynamicallyUpdated")?
        .into_iter()
        .filter(|f| !f.data.is_empty())
        .collect();
    if files.is_empty() {
        bail!("в выгрузке папка {folder} пуста: конфигурации в ней нет");
    }
    let mut w = std::io::BufWriter::new(std::fs::File::create(out).with_context(|| format!("не создаётся {}", out.display()))?);
    crate::config::write_container(&mut w, &files)?;
    std::io::Write::flush(&mut w)?;
    Ok(files.len())
}

/// 1C names of the tables and fields (DBNames from Params, names and synonyms from Config).
pub fn names(path: &Path) -> Result<crate::NameMap> {
    let mut m = crate::NameMap::default();
    let dbn = folder_files(path, "Params", &|n| n == "DBNames")?;
    let dbn = dbn.first().context("в выгрузке нет файла DBNames")?;
    m.read_db_names(&crate::brace::utf8_text(&dbn.inflated()))?;
    let re = crate::names::names_re();
    for f in folder_files(path, "Config", &|n| n.len() == 36 && !n.contains('.'))? {
        m.add_names(&f.name, &crate::brace::utf8_text(&f.inflated()), &re);
    }
    Ok(m)
}

/// The field name as the .1CD has it (`ID` → `_IDRRef`, `Fld58` of a reference → `_Fld58RRef`).
pub fn raw_field(f: &Field) -> String {
    match (f.name.as_str(), f.kind) {
        ("ID", _) => "_IDRRef".into(),
        (n, 'R') => format!("_{n}RRef"),
        (n, _) => format!("_{n}"),
    }
}

/// What a reference points to: the table (index in [`Dump::tables`]) and the record's words for people
/// (Description or Code of a catalog, Number and date of a document).
/// Keyed by the reference as [`cell`] shows it (32 hex digits, or a GUID where the dump writes one).
pub type Refs = std::collections::HashMap<String, (usize, String)>;

/// (table, field of ID, fields that make the title).
type RefWant = (usize, usize, Vec<(usize, char)>);

struct RefCtl<'a> {
    dump: &'a Dump,
    /// item index → (table, field of ID, fields that make the title)
    want: std::collections::HashMap<usize, RefWant>,
    cur: Option<usize>,
    out: Refs,
}

impl Ctl for RefCtl<'_> {
    fn keep(&mut self, depth: usize, top: &str, index: usize) -> bool {
        if top != "DataBase" {
            return false;
        }
        match depth {
            0 | 1 => true,
            2 => {
                self.cur = self.want.contains_key(&index).then_some(index);
                self.cur.is_some()
            }
            _ => true,
        }
    }
    fn done(&mut self, depth: usize, top: &str, _: usize, n: &Node) -> bool {
        if top != "DataBase" || depth != 3 {
            return true;
        }
        let Some((t, id_f, title)) = self.cur.and_then(|c| self.want.get(&c)) else { return true };
        let fields = &self.dump.tables[*t].fields;
        let Some(pos) = positions(fields, n) else { return true };
        let val = |f: usize| pos.get(f).and_then(|p| p.first().copied().flatten()).and_then(|i| n.kids.get(i));
        let Some(id) = val(*id_f).map(|v| cell(&fields[*id_f], v)).filter(|s| !s.is_empty()) else { return true };
        let words: Vec<String> = title
            .iter()
            .filter_map(|(f, k)| val(*f).map(|v| cell(&self.dump.tables[*t].fields[*f], v)).filter(|s| !s.is_empty()).map(|s| if *k == 'T' { s.split(' ').next().unwrap_or("").to_string() } else { s }))
            .collect();
        self.out.insert(id, (*t, words.join(" от ")));
        true
    }
    fn hold(&self, depth: usize) -> bool {
        depth != 3
    }
}

/// Reads the records that other records refer to (tables with an `ID`), for showing references by name.
pub fn refs(dump: &Dump) -> Result<Refs> {
    let mut want = std::collections::HashMap::new();
    for (i, t) in dump.tables.iter().enumerate() {
        if t.rows == 0 || !t.parent.is_empty() {
            continue;
        }
        let Some(id) = t.fields.iter().position(|f| f.name == "ID" && f.kind == 'R') else { continue };
        let by = |n: &str| t.fields.iter().position(|f| f.name == n).map(|i| (i, t.fields[i].kind));
        let title: Vec<(usize, char)> = if let Some(d) = by("Description") {
            vec![d]
        } else if let Some(n) = by("Number") {
            [Some(n), by("Date_Time")].into_iter().flatten().collect()
        } else if let Some(c) = by("Code") {
            vec![c]
        } else {
            Vec::new()
        };
        if !title.is_empty() {
            want.insert(i + 1, (i, id, title));
        }
    }
    if want.is_empty() {
        return Ok(Refs::new());
    }
    let (_, mut lx) = open_stream(&dump.path, 1 << 16)?;
    let mut c = RefCtl { dump, want, cur: None, out: Refs::new() };
    walk(&mut lx, &mut c)?;
    Ok(c.out)
}

/// A value of a row, as text for the eye.
pub fn cell(f: &Field, n: &Node) -> String {
    match (f.kind, &n.v) {
        ('T', Some(Val::Int(t))) => date(*t),
        ('L', Some(Val::Int(b))) => (if *b != 0 { "Да" } else { "Нет" }).into(),
        // an empty string is written as the digit 0, a string of one character as its code ("1" as 49)
        ('S', Some(Val::Int(0))) => String::new(),
        // an empty reference is written as 0
        ('R', Some(Val::Int(0))) if n.kids.is_empty() => "0".repeat(32),
        ('S', Some(Val::Int(c))) => char::from_u32(*c as u32).map(String::from).unwrap_or_else(|| c.to_string()),
        // short binary data is written as a number (little-endian): 2 bytes 18 10 as 4120
        ('B' | 'I', Some(Val::Int(i))) if n.kids.is_empty() => {
            if *i == 0 {
                String::new()
            } else {
                hex(&le_bytes(*i))
            }
        }
        _ if !n.kids.is_empty() || matches!(n.v, Some(Val::Bytes(_))) && f.kind != 'S' => {
            let b = n.joined();
            if b.len() <= 32 {
                hex(&b)
            } else {
                format!("<{} байт>", b.len())
            }
        }
        _ => show(n),
    }
}

/// Ticks of 1/10000 s from 0001-01-01 as "dd.mm.yyyy hh:mm:ss" (empty for 0).
pub fn date(t: i64) -> String {
    if t <= 0 {
        return String::new();
    }
    let c = civil(t);
    format!("{:02}.{:02}.{:04} {:02}:{:02}:{:02}", c[2], c[1], c[0], c[3], c[4], c[5])
}

/// Ticks to [year, month, day, h, m, s].
pub fn civil(t: i64) -> [u16; 6] {
    let secs = t.max(0) / 10000;
    let days = secs / 86400 + 306; // days since 0000-03-01 (0001-01-01 is 306 days after it)
    let rem = secs % 86400;
    let era = days.div_euclid(146097);
    let doe = days - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    [y as u16, m as u16, d as u16, (rem / 3600) as u16, (rem / 60 % 60) as u16, (rem % 60) as u16]
}

/// Rows of one table: values in field order (text).
pub struct Rows {
    pub fields: Vec<Field>,
    pub rows: Vec<Vec<String>>,
    /// Rows whose shape did not match the fields (shown as read).
    pub odd: u64,
}

/// Keeps the rows `skip..skip+limit` of one table and stops after them.
struct RowTake {
    item: usize,
    skip: usize,
    limit: usize,
    rows: Vec<Node>,
    /// inside the item of our table
    inside: bool,
}

impl Ctl for RowTake {
    fn keep(&mut self, depth: usize, top: &str, index: usize) -> bool {
        if top != "DataBase" {
            return false;
        }
        match depth {
            0 | 1 => true,
            2 => {
                self.inside = index == self.item;
                self.inside
            }
            3 => index >= self.skip && index < self.skip + self.limit,
            _ => true,
        }
    }
    fn done(&mut self, depth: usize, top: &str, index: usize, n: &Node) -> bool {
        if top != "DataBase" {
            return true;
        }
        if depth == 3 && self.inside && index >= self.skip && index < self.skip + self.limit {
            self.rows.push(n.clone());
            return self.rows.len() < self.limit;
        }
        !(depth == 2 && index == self.item)
    }
}

/// Rows of every table checked against its fields in one pass: (table index, rows, rows of another shape).
pub fn shapes(dump: &Dump) -> Result<Vec<(usize, usize, usize)>> {
    struct Shapes<'a> {
        dump: &'a Dump,
        cur: Option<usize>,
        out: Vec<(usize, usize, usize)>,
    }
    impl Ctl for Shapes<'_> {
        fn keep(&mut self, depth: usize, top: &str, index: usize) -> bool {
            if top != "DataBase" {
                return false;
            }
            if depth == 2 {
                self.cur = index.checked_sub(1).filter(|t| *t < self.dump.tables.len());
                if let Some(t) = self.cur {
                    self.out.push((t, 0, 0));
                }
                return self.cur.is_some();
            }
            true
        }
        fn done(&mut self, depth: usize, top: &str, _: usize, n: &Node) -> bool {
            if top == "DataBase" && depth == 3 {
                if let (Some(t), Some(last)) = (self.cur, self.out.last_mut()) {
                    last.1 += 1;
                    if positions(&self.dump.tables[t].fields, n).is_none() {
                        last.2 += 1;
                    }
                }
            }
            true
        }
        fn hold(&self, depth: usize) -> bool {
            depth != 3
        }
    }
    let (_, mut lx) = open_stream(&dump.path, 1 << 20)?;
    let mut c = Shapes { dump, cur: None, out: Vec::new() };
    walk(&mut lx, &mut c)?;
    Ok(c.out)
}

/// The parts of each field among the children of a row (index of the value, `None` for NULL). Every value
/// but the first has a flag before it: `1` — the value follows, `0` — NULL, nothing follows. A row version
/// (`V`) is not stored; a reference to any table is the table number and the reference; a composite field is
/// all its parts (type code, then each type's value; a reference part to any table is again two).
/// `None` for a row of another shape.
fn positions(fields: &[Field], r: &Node) -> Option<Vec<Vec<Option<usize>>>> {
    let k = &r.kids;
    let mut i = 0;
    let mut first = true;
    let mut part = || -> Option<Option<usize>> {
        if !first {
            match k.get(i)?.int() {
                Some(1) => i += 1,
                Some(0) => {
                    i += 1;
                    return Some(None);
                }
                _ => return None,
            }
        }
        first = false;
        k.get(i)?;
        i += 1;
        Some(Some(i - 1))
    };
    let mut out = Vec::with_capacity(fields.len());
    for f in fields {
        let n = match f.kind {
            'V' => 0,
            '*' => 1 + f.types.iter().skip(1).map(|t| if *t == 'Q' { 2 } else { 1 }).sum::<usize>(),
            _ if f.with_table => 2,
            _ => 1,
        };
        let mut parts = Vec::with_capacity(n);
        for _ in 0..n {
            parts.push(part()?);
        }
        out.push(parts);
    }
    (i == k.len()).then_some(out)
}

/// A composite value for people: the part its type code points to; a reference as `таблица:ссылка`.
fn composite(f: &Field, parts: &[Option<&Node>]) -> String {
    // place of each type's part
    let mut at = std::collections::HashMap::new();
    let mut i = 1;
    for t in f.types.iter().skip(1) {
        at.insert(*t, i);
        i += if *t == 'Q' { 2 } else { 1 };
    }
    let pick = |t: char| at.get(&t).and_then(|i| parts.get(*i).copied().flatten());
    let plain = |n: Option<&Node>| n.map(show).unwrap_or_default();
    match parts.first().copied().flatten().and_then(Node::int) {
        Some(2) => match pick('L').and_then(Node::int) {
            Some(b) => (if b != 0 { "Да" } else { "Нет" }).into(),
            None => String::new(),
        },
        Some(3) => plain(pick('N')),
        Some(4) => pick('T').and_then(Node::int).map(date).unwrap_or_default(),
        Some(5) => plain(pick('S')),
        Some(8) if !at.contains_key(&'Q') => pick('R').map(|n| if n.kids.is_empty() { show(n) } else { hex(&n.joined()) }).unwrap_or_default(),
        Some(8) => {
            let i = at.get(&'Q').copied().unwrap_or(1);
            let r = parts.get(i + 1).copied().flatten().map(|n| if n.kids.is_empty() { show(n) } else { hex(&n.joined()) }).unwrap_or_default();
            format!("{}:{r}", plain(parts.get(i).copied().flatten()))
        }
        _ => String::new(),
    }
}

/// The value of a field for people, from its parts.
fn field_text(f: &Field, parts: &[Option<&Node>]) -> String {
    match f.kind {
        'V' => String::new(),
        '*' => composite(f, parts),
        _ if f.with_table => match (parts.first().copied().flatten(), parts.get(1).copied().flatten()) {
            (Some(t), Some(r)) => format!("{}:{}", show(t), cell(f, r)),
            _ => String::new(),
        },
        _ => parts.first().copied().flatten().map(|n| cell(f, n)).unwrap_or_default(),
    }
}

fn split_row(fields: &[Field], r: &Node) -> Option<Vec<String>> {
    let pos = positions(fields, r)?;
    Some(
        fields
            .iter()
            .zip(pos)
            .map(|(f, p)| field_text(f, &p.iter().map(|i| i.map(|i| &r.kids[i])).collect::<Vec<_>>()))
            .collect(),
    )
}

/// Reads rows of the table number `table` in [`Dump::tables`]: `skip` rows skipped, at most `limit`.
pub fn rows(dump: &Dump, table: usize, skip: usize, limit: usize) -> Result<Rows> {
    let t = dump.tables.get(table).context("нет такой таблицы")?;
    let (_, mut lx) = open_stream(&dump.path, usize::MAX)?;
    let mut tk = RowTake { item: table + 1, skip, limit, rows: Vec::new(), inside: false };
    walk(&mut lx, &mut tk)?;
    let mut out = Rows { fields: t.fields.clone(), rows: Vec::new(), odd: 0 };
    for r in &tk.rows {
        match split_row(&t.fields, r) {
            Some(v) => out.rows.push(v),
            None => {
                out.odd += 1;
                out.rows.push(r.kids.iter().map(show).collect());
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(civil(0), [1, 1, 1, 0, 0, 0]);
        assert_eq!(civil(crate::config::container_time(&[2026, 12, 21, 13, 5, 49]) as i64), [2026, 12, 21, 13, 5, 49]);
        assert_eq!(civil(crate::config::container_time(&[2000, 3, 1, 0, 0, 0]) as i64), [2000, 3, 1, 0, 0, 0]);
        assert_eq!(civil(crate::config::container_time(&[1999, 2, 28, 23, 59, 1]) as i64), [1999, 2, 28, 23, 59, 1]);
        assert_eq!(date(0), "");
    }

    /// A tiny stream: {Folder, Config, {row}}, then a table with one row.
    fn sample() -> Vec<u8> {
        let mut s = Vec::new();
        let name = |s: &mut Vec<u8>, tag: u8, t: &str| {
            s.push(tag);
            s.push(t.len() as u8);
            s.extend_from_slice(t.as_bytes());
        };
        name(&mut s, 0x5a, "CompatibilityMode");
        s.extend_from_slice(&[0x8f, 0xc5, 0x39, 0x01, 0x00]);
        name(&mut s, 0xfa, "Folder"); // close + name + open
        name(&mut s, 0x9a, "Config");
        s.push(0xc1); // 0, open: rows
        s.push(0xc2); // 1, open: a row
        name(&mut s, 0x9a, "root");
        for v in [0x82u8, 0x81, 0x82, 0x81, 0x82, 0x81, 0x82, 0x84, 0x82] {
            s.push(v); // 1 created(0) 1 modified(0) 1 attr(0) 1 size(3) 1
        }
        s.push(0xc1); // data, open: chunks
        name(&mut s, 0x9a, "abc");
        s.push(0x20); // end of chunks
        s.push(0x20); // end of row
        s.push(0x20); // end of rows
        s.push(0x20); // end of Folder
        s
    }

    #[test]
    fn reads_folders() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("s.dt");
        let mut f = b"1CIBDmpF3".to_vec();
        let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::fast());
        std::io::Write::write_all(&mut e, &sample()).unwrap();
        f.extend(e.finish().unwrap());
        std::fs::write(&p, f).unwrap();
        let d = open(&p).unwrap();
        assert_eq!(d.compatibility_text().as_deref(), Some("8.3.25"));
        assert_eq!(d.folders.len(), 1);
        assert_eq!(d.folders[0].files, vec![FileInfo { name: "root".into(), created: 0, modified: 0, size: 3 }]);
        let files = folder_files(&p, "Config", &|_| true).unwrap();
        assert_eq!(files[0].data, b"abc");
        assert!(open(&dir.path().join("none.dt")).is_err());
    }

    /// 0x16: a number with a fraction, its text right after as an 8-bit string (seen in 1C's own template .dt).
    #[test]
    fn fraction_numbers() {
        let s = [0x96u8, 0x1a, 6, b'7', b'1', b'6', b'0', b'.', b'6', 0x82, 0x96, 0x1a, 2, b'-', b'1'];
        let mut lx = Lexer { r: &s[..], keep: usize::MAX };
        let a = lx.next().unwrap().unwrap();
        assert_eq!(a.val, Val::Str("7160.6".into()));
        assert!(!a.open && !a.close);
        assert_eq!(lx.next().unwrap().unwrap().val, Val::Int(1));
        assert_eq!(lx.next().unwrap().unwrap().val, Val::Str("-1".into()));
        assert!(lx.next().unwrap().is_none());
        let bad = [0x96u8, 0x82];
        assert!(Lexer { r: &bad[..], keep: 0 }.next().is_err());
    }

    #[test]
    fn splits_rows() {
        let f = |n: &str, k| Field { name: n.into(), kind: k, len: 0, prec: 0, nullable: false, types: Vec::new(), with_table: false };
        let fields = [f("RegID", 'B'), f("Period", 'T'), f("Use", 'L'), f("Kind", 'N')];
        let v = |x: Val| Node { v: Some(x), kids: Vec::new(), n: 0 };
        let one = || v(Val::Int(1));
        let id = Node { v: Some(Val::Int(0)), kids: vec![v(Val::Bytes(vec![0xab; 16]))], n: 1 };
        let t = crate::config::container_time(&[2026, 12, 21, 9, 30, 0]) as i64;
        let row = Node { v: Some(Val::Int(1)), kids: vec![id, one(), v(Val::Int(t)), one(), one(), one(), v(Val::Int(9))], n: 7 };
        assert_eq!(split_row(&fields, &row).unwrap(), vec!["ab".repeat(16), "21.12.2026 09:30:00".into(), "Да".into(), "9".into()]);
        // a row of another shape is not split
        let short = Node { v: None, kids: row.kids[..3].to_vec(), n: 3 };
        assert!(split_row(&fields, &short).is_none());
        // a row version is not stored; a composite field keeps all its parts, the type code picks one
        let mut c = f("Value", '*');
        c.types = vec!['E', 'Q', 'N'];
        let fields2 = [f("ID", 'R'), f("Version", 'V'), c.clone(), c];
        let g = v(Val::Guid([7; 16]));
        let kids = vec![g, one(), v(Val::Int(8)), one(), v(Val::Int(852)), one(), v(Val::Guid([9; 16])), one(), v(Val::Int(0)), one(),
                        v(Val::Int(3)), one(), v(Val::Int(0)), one(), v(Val::Int(0)), one(), v(Val::Str("519.62".into()))];
        let r2 = Node { v: Some(Val::Int(1)), n: kids.len(), kids };
        let got = split_row(&fields2, &r2).unwrap();
        assert_eq!(got[1], "");
        assert!(got[2].starts_with("852:") && got[2].len() > 10, "{got:?}");
        assert_eq!(got[3], "519.62");
        // `0` instead of `1` before a value: NULL, nothing follows
        let mut nf = [f("ID", 'R'), f("Fld1", 'N'), f("Fld2", 'S')];
        nf[1].nullable = true;
        let r4 = Node { v: Some(Val::Int(1)), kids: vec![v(Val::Guid([1; 16])), v(Val::Int(0)), one(), v(Val::Str("x".into()))], n: 4 };
        let got = split_row(&nf, &r4).unwrap();
        assert_eq!((got[1].as_str(), got[2].as_str()), ("", "x"));
        let mut rec = f("Recorder", 'R');
        rec.with_table = true;
        let r3 = Node { v: Some(Val::Int(1)), kids: vec![v(Val::Int(520)), one(), v(Val::Guid([5; 16]))], n: 3 };
        assert!(split_row(&[rec], &r3).unwrap()[0].starts_with("520:"));
        // short data: a chunk as a number, a string of one character as its code
        let key = Node { v: Some(Val::Int(0)), kids: vec![v(Val::Int(49))], n: 1 };
        assert_eq!(cell(&f("RecordKey", 'B'), &key), "31");
        assert_eq!(cell(&f("JobKey", 'S'), &v(Val::Int(49))), "1");
        assert_eq!(cell(&f("Description", 'S'), &v(Val::Int(0))), "");
        assert_eq!(cell(&f("Fld1", 'R'), &v(Val::Int(0))), "0".repeat(32));
        assert_eq!(cell(&f("Parameters", 'B'), &v(Val::Int(4120))), "1810");
        // a GUID shows as the .1CD reference
        let g = [0xe5, 0x09, 0xbf, 0x3b, 0xe6, 0x4c, 0xe7, 0x11, 0x80, 0xd2, 0xd9, 0x27, 0x32, 0x52, 0xcd, 0xc1];
        assert_eq!(guid(&g), "80d2d9273252cdc111e74ce63bbf09e5");
        assert_eq!(raw_field(&f("ID", 'R')), "_IDRRef");
        assert_eq!(raw_field(&f("Fld58", 'R')), "_Fld58RRef");
        assert_eq!(raw_field(&f("Description", 'S')), "_Description");
    }
}

