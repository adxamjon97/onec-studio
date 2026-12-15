//! A small local stand-in for releases.1c.ru and its login service, built only on `std`.
//!
//! It follows the shape of the real site as far as 1C_Loader relies on it: an unauthenticated
//! request is redirected to a login form with a hidden `execution` field, a good login sets
//! a session cookie and redirects back, and the catalog pages link products, versions and
//! files by the same URL patterns (`/project/<nick>`, `/version_files?nick=&ver=`,
//! `/version_file?nick=&ver=&path=`). The HTML itself is invented: it is not a copy of the site.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

pub const USER: &str = "demo";
pub const PASSWORD: &str = "secret";

/// Products: (nick, name, [(version, date, [files])]).
type Catalog = Vec<(&'static str, &'static str, Vec<(&'static str, &'static str, Vec<&'static str>)>)>;

fn catalog() -> Catalog {
    vec![
        (
            "Platform83",
            "Технологическая платформа 8.3",
            vec![
                ("8.3.25.1394", "18.11.24", vec!["deb64_8_3_25_1394.zip", "windows64full_8_3_25_1394.rar", "client_8_3_25_1394.deb64.zip"]),
                ("8.3.24.1342", "21.03.24", vec!["deb64_8_3_24_1342.zip", "windows64full_8_3_24_1342.rar"]),
                ("8.3.9.2170", "01.07.17", vec!["windows_8_3_9_2170.rar"]),
            ],
        ),
        (
            "DevelopmentTools10",
            "1C:Enterprise Development Tools",
            vec![
                ("2024.2.6", "10.12.24", vec!["1c_edt_distr_offline_2024.2.6_7_linux_x86_64.tar.gz", "1c_edt_distr_offline_2024.2.6_7_windows_x86_64.zip"]),
                ("2024.1.5", "02.07.24", vec!["1c_edt_distr_offline_2024.1.5_4_linux_x86_64.tar.gz"]),
            ],
        ),
        (
            "Trade",
            "Управление торговлей, редакция 11",
            vec![
                ("11.5.20.84", "05.11.26", vec!["1cv8.cfu", "Trade_11_5_20_84.setup.zip"]),
                ("11.4.13.71", "14.02.23", vec!["1cv8.cfu", "Trade_11_4_13_71.setup.zip", "news.htm"]),
            ],
        ),
    ]
}

/// Bytes served for a file: deterministic, so tests can check them. A configuration's
/// `*.setup.zip` is a real ZIP holding `setup.exe` (a stub) and a `1cv8.efd` template package.
pub fn file_bytes(path: &str) -> Vec<u8> {
    if let Some(name) = path.rsplit('\\').next().and_then(|n| n.strip_suffix(".setup.zip")) {
        // "Trade_11_5_20_84" → config "Trade", version folder "11_5_20_84".
        if let Some((config, ver)) = name.split_once('_') {
            let efd = efd(&[(&format!("1c\\{config}\\{ver}\\1cv8.mft"), format!("Vendor=Фирма \"1С\"\nName={config}\nVersion={}\n", ver.replace('_', ".")).into_bytes()),
                            (&format!("1c\\{config}\\{ver}\\1cv8.cf"), format!("cf {config} {ver}").repeat(500).into_bytes()),
                            (&format!("1c\\{config}\\{ver}\\ReadMe.txt"), "Демонстрационный шаблон".as_bytes().to_vec())],
                          config, "Фирма \"1С\"");
            return zip_stored(&[("setup.exe", b"MZ stub".to_vec()), ("1cv8.efd", efd)]);
        }
    }
    let seed = format!("{path}|");
    seed.bytes().cycle().take(64 * 1024 + path.len()).collect()
}

fn utf16(out: &mut Vec<u8>, s: &str) {
    let units: Vec<u16> = s.encode_utf16().collect();
    out.extend((units.len() as u32).to_le_bytes());
    for u in units {
        out.extend(u.to_le_bytes());
    }
}

/// A 1C template package (`1cv8.efd`) in the layout 1C's setup reads: raw deflate over
/// [version 1, language blocks, file table, file data]. Paths use `\`, relative to `tmplts`.
pub fn efd(files: &[(&str, Vec<u8>)], name: &str, vendor: &str) -> Vec<u8> {
    let mut raw = vec![];
    raw.extend(1u32.to_le_bytes());
    raw.extend(1u32.to_le_bytes());
    let mut lang = vec![];
    for s in ["ru", name, vendor, ""] {
        utf16(&mut lang, s);
    }
    raw.extend((lang.len() as u32 + 4).to_le_bytes());
    raw.extend(lang);
    raw.extend((files.len() as u32).to_le_bytes());
    let mut offset = 0u32;
    for (path, data) in files {
        let mut e = vec![];
        utf16(&mut e, path);
        e.extend(0x01dd_5b05_1074_3c00u64.to_le_bytes());
        e.extend(offset.to_le_bytes());
        e.extend((data.len() as u32).to_le_bytes());
        raw.extend((e.len() as u32 + 4).to_le_bytes());
        raw.extend(e);
        offset += data.len() as u32;
    }
    for (_, data) in files {
        raw.extend(data);
    }
    deflate_stored(&raw)
}

/// Raw deflate made of stored (uncompressed) blocks: valid input for any inflater.
pub fn deflate_stored(data: &[u8]) -> Vec<u8> {
    let mut out = vec![];
    let chunks: Vec<&[u8]> = if data.is_empty() { vec![&[][..]] } else { data.chunks(65535).collect() };
    for (i, c) in chunks.iter().enumerate() {
        out.push(if i + 1 == chunks.len() { 1 } else { 0 });
        out.extend((c.len() as u16).to_le_bytes());
        out.extend((!(c.len() as u16)).to_le_bytes());
        out.extend(*c);
    }
    out
}

pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

/// A ZIP archive with stored (uncompressed) entries.
pub fn zip_stored(entries: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let (mut out, mut central) = (vec![], vec![]);
    for (name, data) in entries {
        let (crc, len, at) = (crc32(data), data.len() as u32, out.len() as u32);
        let common = |v: &mut Vec<u8>| {
            v.extend(20u16.to_le_bytes()); // version needed
            v.extend(0u16.to_le_bytes()); // flags
            v.extend(0u16.to_le_bytes()); // stored
            v.extend(0u16.to_le_bytes()); // time
            v.extend(0x21u16.to_le_bytes()); // date 1980-01-01
            v.extend(crc.to_le_bytes());
            v.extend(len.to_le_bytes());
            v.extend(len.to_le_bytes());
            v.extend((name.len() as u16).to_le_bytes());
            v.extend(0u16.to_le_bytes()); // extra
        };
        out.extend(0x0403_4b50u32.to_le_bytes());
        common(&mut out);
        out.extend(name.as_bytes());
        out.extend(data);
        central.extend(0x0201_4b50u32.to_le_bytes());
        central.extend(20u16.to_le_bytes()); // made by
        common(&mut central);
        central.extend([0u8; 6]); // comment len, disk, internal attrs
        central.extend(0u32.to_le_bytes()); // external attrs
        central.extend(at.to_le_bytes());
        central.extend(name.as_bytes());
    }
    let cd_at = out.len() as u32;
    out.extend(&central);
    out.extend(0x0605_4b50u32.to_le_bytes());
    out.extend([0u8; 4]);
    out.extend((entries.len() as u16).to_le_bytes());
    out.extend((entries.len() as u16).to_le_bytes());
    out.extend((central.len() as u32).to_le_bytes());
    out.extend(cd_at.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out
}

pub struct Server {
    pub base: String,
    hits: Arc<AtomicUsize>,
}

impl Server {
    /// Starts on a free localhost port; the server lives as long as the process.
    pub fn start() -> Server {
        Self::start_on("127.0.0.1:0")
    }

    pub fn start_on(addr: &str) -> Server {
        let listener = TcpListener::bind(addr).expect("bind mock");
        let base = format!("http://{}", listener.local_addr().unwrap());
        let hits = Arc::new(AtomicUsize::new(0));
        let (b, h) = (base.clone(), hits.clone());
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (b, h) = (b.clone(), h.clone());
                thread::spawn(move || {
                    h.fetch_add(1, Ordering::SeqCst);
                    let _ = handle(stream, &b);
                });
            }
        });
        Server { base, hits }
    }

    /// Requests served so far.
    pub fn hits(&self) -> usize {
        self.hits.load(Ordering::SeqCst)
    }
}

struct Req {
    method: String,
    path: String,
    query: HashMap<String, String>,
    headers: HashMap<String, String>,
    body: String,
}

fn decode(s: &str) -> String {
    let s = s.replace('+', " ");
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16)
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn parse_form(s: &str) -> HashMap<String, String> {
    s.split('&')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (k, v) = p.split_once('=').unwrap_or((p, ""));
            (decode(k), decode(v))
        })
        .collect()
}

fn read_req(stream: &TcpStream) -> Option<Req> {
    let mut r = BufReader::new(stream);
    let mut line = String::new();
    r.read_line(&mut line).ok()?;
    let mut parts = line.split_whitespace();
    let method = parts.next()?.to_string();
    let target = parts.next()?.to_string();
    let mut headers = HashMap::new();
    loop {
        let mut h = String::new();
        r.read_line(&mut h).ok()?;
        let h = h.trim_end();
        if h.is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
    let len: usize = headers.get("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut body = vec![0; len];
    r.read_exact(&mut body).ok()?;
    let (path, q) = target.split_once('?').unwrap_or((&target, ""));
    Some(Req {
        method,
        path: path.to_string(),
        query: parse_form(q),
        headers,
        body: String::from_utf8_lossy(&body).into_owned(),
    })
}

fn respond(mut s: &TcpStream, status: &str, headers: &[(&str, String)], body: &[u8]) -> std::io::Result<()> {
    let mut head = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n", body.len());
    for (k, v) in headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str("\r\n");
    s.write_all(head.as_bytes())?;
    s.write_all(body)?;
    s.flush()
}

fn html(s: &TcpStream, body: String) -> std::io::Result<()> {
    let page = format!("<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>mock</title></head><body>{body}</body></html>");
    respond(s, "200 OK", &[("Content-Type", "text/html; charset=utf-8".into())], page.as_bytes())
}

fn login_form(service: &str, error: bool) -> String {
    let err = if error { "<div class=\"alert alert-danger\" id=\"credential.errors\">Неверный логин или пароль</div>" } else { "" };
    format!(
        "<h1>Вход</h1>{err}<form id=\"loginForm\" method=\"post\" action=\"/login?service={}\">\
         <input id=\"username\" name=\"username\" type=\"text\"/>\
         <input id=\"password\" name=\"password\" type=\"password\"/>\
         <input type=\"checkbox\" name=\"rememberMe\" value=\"true\"/>\
         <input type=\"hidden\" name=\"inviteCode\" value=\"\"/>\
         <input type=\"hidden\" name=\"execution\" value=\"e1s1-mock\"/>\
         <input type=\"hidden\" name=\"_eventId\" value=\"submit\"/>\
         <input type=\"submit\" value=\"Войти\"/></form>",
        encode(service)
    )
}

fn handle(stream: TcpStream, base: &str) -> std::io::Result<()> {
    let Some(req) = read_req(&stream) else { return Ok(()) };
    let authed = req.headers.get("cookie").is_some_and(|c| c.contains("MOCKSESSION=ok"));
    let q = |k: &str| req.query.get(k).cloned().unwrap_or_default();

    if req.path == "/login" {
        let service = q("service");
        if req.method == "POST" {
            let f = parse_form(&req.body);
            let get = |k: &str| f.get(k).map(String::as_str).unwrap_or("");
            if get("username") == USER && get("password") == PASSWORD && get("execution") == "e1s1-mock" && get("_eventId") == "submit" {
                let to = if service.is_empty() { format!("{base}/total") } else { service };
                return respond(&stream, "302 Found", &[("Location", to), ("Set-Cookie", "MOCKSESSION=ok; Path=/".into())], b"");
            }
            return html(&stream, login_form(&service, true));
        }
        return html(&stream, login_form(&service, false));
    }
    if req.path == "/logout" {
        return respond(&stream, "302 Found", &[("Location", format!("{base}/login")), ("Set-Cookie", "MOCKSESSION=; Path=/; Max-Age=0".into())], b"");
    }
    if req.path == "/dl" {
        // Download mirror: no login cookie needed, the link itself is the ticket.
        let data = file_bytes(&q("path"));
        if let Some(range) = req.headers.get("range").and_then(|r| r.strip_prefix("bytes=")) {
            let start: usize = range.trim_end_matches('-').parse().unwrap_or(0).min(data.len());
            let part = &data[start..];
            return respond(&stream, "206 Partial Content", &[("Content-Type", "application/octet-stream".into()), ("Content-Range", format!("bytes {start}-{}/{}", data.len() - 1, data.len()))], part);
        }
        return respond(&stream, "200 OK", &[("Content-Type", "application/octet-stream".into())], &data);
    }
    if !authed {
        let service = format!("{base}{}", req.path);
        return respond(&stream, "302 Found", &[("Location", format!("{base}/login?service={}", encode(&service)))], b"");
    }
    let cat = catalog();
    match req.path.as_str() {
        "/" | "/total" => {
            let mut rows = String::new();
            for (nick, name, vers) in &cat {
                let (v, d, _) = &vers[0];
                rows.push_str(&format!(
                    "<tr><td class=\"nameColumn\"><a href=\"/project/{nick}\">{name}</a></td>\
                     <td class=\"versionColumn actualVersionColumn\"><a href=\"/version_files?nick={nick}&ver={v}\">{v}</a></td>\
                     <td class=\"releaseDate\">{d}</td></tr>"
                ));
            }
            html(&stream, format!("<div class=\"user\">{USER} <a href=\"/logout\">Выход</a></div><table id=\"actualTable\"><tbody>{rows}</tbody></table>"))
        }
        p if p.starts_with("/project/") => {
            let nick = &p["/project/".len()..];
            let Some((_, name, vers)) = cat.iter().find(|(n, _, _)| *n == nick) else {
                return respond(&stream, "404 Not Found", &[], b"no such project");
            };
            // Like the real site: only the latest versions unless `?allUpdates=true`.
            let all = q("allUpdates") == "true";
            let rows: String = vers
                .iter()
                .take(if all { usize::MAX } else { 1 })
                .map(|(v, d, _)| format!("<tr><td class=\"versionColumn\"><a href=\"/version_files?nick={nick}&ver={v}\">{v}</a></td><td class=\"dateColumn\">{d}</td><td>8.3.20</td></tr>"))
                .collect();
            let more = if all { "" } else { "<div align=\"center\"><a href=\"?allUpdates=true#updates\">Показать все обновления</a></div>" };
            html(&stream, format!("<h1>{name}</h1><table id=\"versionsTable\"><tbody>{rows}</tbody></table>{more}"))
        }
        "/version_files" => {
            let (nick, ver) = (q("nick"), q("ver"));
            let Some(files) = cat.iter().find(|(n, _, _)| *n == nick).and_then(|(_, _, vs)| vs.iter().find(|(v, _, _)| *v == ver)).map(|(_, _, f)| f) else {
                return respond(&stream, "404 Not Found", &[], b"no such version");
            };
            let items: String = files
                .iter()
                .map(|f| {
                    let path = format!("{nick}\\{}\\{f}", ver.replace('.', "_"));
                    format!("<div class=\"formLine\"><a href=\"/version_file?nick={nick}&ver={ver}&path={}\">Файл {f}</a></div>", encode(&path))
                })
                .collect();
            html(&stream, format!("<h1>{nick} {ver}</h1><div class=\"files\">{items}</div>"))
        }
        // Like the real site: an .htm "file" is a page of its own under /content/, with no download link.
        "/version_file" if q("path").to_lowercase().ends_with(".htm") => {
            respond(&stream, "302 Found", &[("Location", format!("{base}/content/{}", q("path").replace('\\', "/")))], b"")
        }
        p if p.starts_with("/content/") => html(&stream, format!("<h1>Новое в версии</h1><p>{}</p>", &p["/content/".len()..])),
        "/version_file" => {
            let path = q("path");
            html(&stream, format!("<div class=\"downloadDist\"><a href=\"{base}/dl?path={}\">Скачать дистрибутив</a></div><a href=\"{base}/dl?path={}&mirror=2\">Скачать дистрибутив с зеркала</a>", encode(&path), encode(&path)))
        }
        _ => respond(&stream, "404 Not Found", &[], b"not found"),
    }
}
