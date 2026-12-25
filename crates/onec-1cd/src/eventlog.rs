//! The event log of a 1C infobase (журнал регистрации), read-only, without the platform (ST-39a).
//!
//! Two formats:
//! * old, text (8.0–8.3): `1Cv8.lgf` — dictionaries (users, computers, applications, events, metadata, servers,
//!   ports), `*.lgp` — events, one file a period; both in the 1C "brace" format after a header
//!   `1CV8LOG(ver 2.0)` + the base's id. An event:
//!   `{date yyyymmddhhmmss, transaction status, {transaction}, user, computer, application, connection, event,
//!   importance I/W/E/N, "comment", metadata, {data}, "data presentation", server, port, sync port, session, …}`;
//!   checked against `ibcmd eventlog export --format=json` on a base of our own.
//! * SQLite (8.3.6+): `1Cv8.lgd` — table `EventLog` and the dictionaries `UserCodes`, `ComputerCodes`, `AppCodes`,
//!   `EventCodes`, `MetadataCodes`, `WorkServerCodes`; date = seconds since 0001-01-01 × 10 000.
//!
//! Where the log is: a file base — `1Cv8Log` next to `1Cv8.1CD`; a base made by ibcmd — `<data>/log-data`;
//! a server base — the cluster's folder `reg_<port>/<base id>/1Cv8Log` on the server.
use crate::brace::{self, Node};
use anyhow::{bail, Context, Result};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Level {
    Info,
    Note,
    Warning,
    Error,
}

impl Level {
    pub fn ru(self) -> &'static str {
        match self {
            Level::Info => "Информация",
            Level::Note => "Примечание",
            Level::Warning => "Предупреждение",
            Level::Error => "Ошибка",
        }
    }
    fn from_char(c: &str) -> Level {
        match c {
            "E" => Level::Error,
            "W" => Level::Warning,
            "N" => Level::Note,
            _ => Level::Info,
        }
    }
}

/// One event, with the names from the dictionaries.
#[derive(Debug, Clone, Default)]
pub struct Event {
    /// yyyymmddhhmmss: sorts as the time does
    pub date: u64,
    pub level: Option<Level>,
    pub user: String,
    pub computer: String,
    /// as stored (`1CV8C`, `Designer`, `BackgroundJob` …)
    pub app: String,
    /// as stored (`_$Data$_.Post` …)
    pub event: String,
    pub comment: String,
    pub metadata: String,
    pub data: String,
    pub session: u64,
    pub connection: u64,
    pub server: String,
    /// `Зафиксирована`, `Отменена`, `Не завершена`, empty — no transaction
    pub transaction: &'static str,
}

impl Event {
    /// `21.12.2026 13:00:27`
    pub fn when(&self) -> String {
        let d = self.date;
        format!("{:02}.{:02}.{:04} {:02}:{:02}:{:02}", d / 1_000_000 % 100, d / 100_000_000 % 100, d / 10_000_000_000, d / 10_000 % 100, d / 100 % 100, d % 100)
    }
    pub fn level(&self) -> Level {
        self.level.unwrap_or(Level::Info)
    }
    pub fn app_ru(&self) -> String {
        app_ru(&self.app)
    }
    pub fn event_ru(&self) -> String {
        event_ru(&self.event)
    }
}

/// The format a log folder (or file) holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// `1Cv8.lgf` + `*.lgp`
    Text,
    /// `1Cv8.lgd`
    Sqlite,
}

/// Finds the log of `p`: the folder itself, its `1Cv8Log`, `data/log-data`, or a `.lgd`/`.lgf`/`.lgp` file.
pub fn locate(p: &Path) -> Option<(PathBuf, Format)> {
    let dir = if p.is_file() { p.parent()?.to_path_buf() } else { p.to_path_buf() };
    for d in [dir.clone(), dir.join("1Cv8Log"), dir.join("data/log-data"), dir.join("log-data")] {
        if d.join("1Cv8.lgd").is_file() {
            return Some((d, Format::Sqlite));
        }
        if d.join("1Cv8.lgf").is_file() {
            return Some((d, Format::Text));
        }
    }
    None
}

/// All the events of the log at `p` (see [`locate`]), oldest first.
pub fn read(p: &Path) -> Result<Vec<Event>> {
    let (d, f) = locate(p).with_context(|| format!("не найден журнал регистрации (1Cv8.lgf или 1Cv8.lgd): {}", p.display()))?;
    match f {
        Format::Text => read_text(&d),
        Format::Sqlite => read_lgd(&d.join("1Cv8.lgd")),
    }
}

/// The dictionaries of `1Cv8.lgf`: (kind, number) → name.
#[derive(Default, Debug)]
pub struct Dict {
    map: HashMap<(u32, u64), String>,
}

impl Dict {
    pub fn parse(text: &str) -> Dict {
        let mut d = Dict::default();
        for r in records(body(text)) {
            let Ok(n) = brace::parse(r) else { continue };
            let l = n.list();
            let num = |i: usize| l.get(i).and_then(Node::text).and_then(|t| t.parse::<u64>().ok());
            let Some(kind) = num(0) else { continue };
            // users and metadata: {kind, uuid, "name", n}; the rest: {kind, "name" or port, n}
            let (name, idx) = match kind {
                1 | 5 => (l.get(2), num(3)),
                _ => (l.get(1), num(2)),
            };
            if let (Some(name), Some(idx)) = (name.and_then(Node::text), idx) {
                d.map.insert((kind as u32, idx), name.to_string());
            }
        }
        d
    }
    pub fn get(&self, kind: u32, idx: u64) -> &str {
        self.map.get(&(kind, idx)).map(String::as_str).unwrap_or("")
    }
}

/// The text after the header `1CV8LOG(ver 2.0)` and the id line.
fn body(text: &str) -> &str {
    let t = text.trim_start_matches('\u{feff}');
    if !t.starts_with("1CV8LOG") {
        return t;
    }
    let mut rest = t;
    for _ in 0..2 {
        rest = rest.find('\n').map_or("", |i| &rest[i + 1..]);
    }
    rest
}

/// The top-level `{…}` records of a body, skipping an unfinished last one (the platform may be writing it).
fn records(s: &str) -> Vec<&str> {
    let b = s.as_bytes();
    let (mut out, mut depth, mut start, mut quoted) = (Vec::new(), 0usize, 0usize, false);
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if quoted {
            if c == b'"' {
                if b.get(i + 1) == Some(&b'"') {
                    i += 1;
                } else {
                    quoted = false;
                }
            }
        } else {
            match c {
                b'"' => quoted = true,
                b'{' => {
                    if depth == 0 {
                        start = i;
                    }
                    depth += 1;
                }
                b'}' if depth > 0 => {
                    depth -= 1;
                    if depth == 0 {
                        out.push(&s[start..=i]);
                    }
                }
                _ => {}
            }
        }
        i += 1;
    }
    out
}

fn read_text(dir: &Path) -> Result<Vec<Event>> {
    let dict = Dict::parse(&brace::utf8_text(&std::fs::read(dir.join("1Cv8.lgf"))?));
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)?.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lgp"))).collect();
    files.sort();
    let mut out = Vec::new();
    for f in files {
        let text = brace::utf8_text(&std::fs::read(&f)?);
        for r in records(body(&text)) {
            if let Ok(n) = brace::parse(r) {
                if let Some(e) = event_of(&n, &dict) {
                    out.push(e);
                }
            }
        }
    }
    out.sort_by_key(|e| e.date);
    Ok(out)
}

/// An event of `.lgp`.
pub fn event_of(n: &Node, d: &Dict) -> Option<Event> {
    let l = n.list();
    let t = |i: usize| l.get(i).and_then(Node::text).unwrap_or("");
    let num = |i: usize| t(i).parse::<u64>().unwrap_or(0);
    let date = t(0).parse::<u64>().ok()?;
    let metadata = match l.get(10) {
        Some(Node::List(v)) => v.iter().skip(1).filter_map(Node::text).filter_map(|x| x.parse().ok()).map(|i| d.get(5, i).to_string()).collect::<Vec<_>>().join(", "),
        _ => d.get(5, num(10)).to_string(),
    };
    Some(Event {
        date,
        level: Some(Level::from_char(t(8))),
        transaction: match t(1) {
            "U" => "Зафиксирована",
            "R" => "Отменена",
            "C" => "Не завершена",
            _ => "",
        },
        user: d.get(1, num(3)).to_string(),
        computer: d.get(2, num(4)).to_string(),
        app: d.get(3, num(5)).to_string(),
        connection: num(6),
        event: d.get(4, num(7)).to_string(),
        comment: t(9).to_string(),
        metadata,
        data: t(12).to_string(),
        server: d.get(6, num(13)).to_string(),
        session: num(16),
    })
}

/// 1C date of `.lgd` (seconds since 0001-01-01 × 10 000) → yyyymmddhhmmss.
pub fn lgd_date(v: i64) -> u64 {
    let secs = v / 10_000;
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // days since 0001-01-01 → civil date (proleptic Gregorian), H. Hinnant's algorithm shifted to 0000-03-01
    let z = days + 306;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + if month <= 2 { 1 } else { 0 };
    (year as u64) * 10_000_000_000 + (month as u64) * 100_000_000 + (day as u64) * 1_000_000 + (rest / 3600) as u64 * 10_000 + (rest / 60 % 60) as u64 * 100 + (rest % 60) as u64
}

fn read_lgd(path: &Path) -> Result<Vec<Event>> {
    use rusqlite::{Connection, OpenFlags};
    let c = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
    let dict = |table: &str| -> HashMap<i64, String> {
        c.prepare(&format!("SELECT code, name FROM {table}"))
            .and_then(|mut s| s.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1).unwrap_or_default())))?.collect::<rusqlite::Result<HashMap<_, _>>>())
            .unwrap_or_default()
    };
    let (users, computers, apps, events, metadata, servers) =
        (dict("UserCodes"), dict("ComputerCodes"), dict("AppCodes"), dict("EventCodes"), dict("MetadataCodes"), dict("WorkServerCodes"));
    let name = |m: &HashMap<i64, String>, k: i64| m.get(&k).cloned().unwrap_or_default();
    let mut s = c.prepare(
        "SELECT date, severity, userCode, computerCode, appCode, eventCode, comment, metadataCodes, dataPresentation, session, connectID, workServerCode, transactionStatus FROM EventLog ORDER BY date",
    )?;
    let rows = s.query_map([], |r| {
        let md: String = r.get::<_, Option<String>>(7)?.unwrap_or_default();
        Ok(Event {
            date: lgd_date(r.get(0)?),
            // 1 information, 2 warning, 3 error, 4 note
            level: Some(match r.get::<_, i64>(1)? {
                3 => Level::Error,
                2 => Level::Warning,
                4 => Level::Note,
                _ => Level::Info,
            }),
            user: name(&users, r.get(2).unwrap_or(0)),
            computer: name(&computers, r.get(3).unwrap_or(0)),
            app: name(&apps, r.get(4).unwrap_or(0)),
            event: name(&events, r.get(5).unwrap_or(0)),
            comment: r.get::<_, Option<String>>(6)?.unwrap_or_default(),
            metadata: md.split(',').filter_map(|x| x.trim().parse().ok()).map(|k| name(&metadata, k)).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", "),
            data: r.get::<_, Option<String>>(8)?.unwrap_or_default(),
            session: r.get::<_, i64>(9).unwrap_or(0) as u64,
            connection: r.get::<_, i64>(10).unwrap_or(0) as u64,
            server: name(&servers, r.get(11).unwrap_or(0)),
            transaction: match r.get::<_, i64>(12).unwrap_or(0) {
                1 => "Зафиксирована",
                2 => "Не завершена",
                3 => "Отменена",
                _ => "",
            },
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    if out.is_empty() && !path.exists() {
        bail!("нет файла {}", path.display());
    }
    Ok(out)
}

/// What to keep. Empty fields keep everything; text fields match a part, without case.
#[derive(Debug, Clone, Default)]
pub struct Filter {
    pub from: Option<u64>,
    pub to: Option<u64>,
    pub levels: Vec<Level>,
    pub user: String,
    pub event: String,
    pub metadata: String,
    pub text: String,
}

impl Filter {
    pub fn keeps(&self, e: &Event) -> bool {
        let has = |hay: &str, needle: &str| needle.is_empty() || hay.to_lowercase().contains(&needle.to_lowercase());
        self.from.is_none_or(|f| e.date >= f)
            && self.to.is_none_or(|t| e.date <= t)
            && (self.levels.is_empty() || self.levels.contains(&e.level()))
            && has(&e.user, &self.user)
            && (has(&e.event, &self.event) || has(&e.event_ru(), &self.event))
            && has(&e.metadata, &self.metadata)
            && (has(&e.comment, &self.text) || has(&e.data, &self.text))
    }
}

/// `2026-12-21`, `21.12.2026`, `2026-12-21T13:00` … → yyyymmddhhmmss (the start of the day when no time; `end` — its end).
pub fn parse_date(s: &str, end: bool) -> Option<u64> {
    let d: Vec<u64> = s.split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty()).filter_map(|x| x.parse().ok()).collect();
    let (y, m, dd, rest) = match d.as_slice() {
        [a, b, c, r @ ..] if *a > 31 => (*a, *b, *c, r),
        [a, b, c, r @ ..] => (*c, *b, *a, r),
        _ => return None,
    };
    let (h, mi, se) = match rest {
        [] if end => (23, 59, 59),
        [] => (0, 0, 0),
        [h] => (*h, if end { 59 } else { 0 }, if end { 59 } else { 0 }),
        [h, mi] => (*h, *mi, if end { 59 } else { 0 }),
        [h, mi, se, ..] => (*h, *mi, *se),
    };
    Some(y * 10_000_000_000 + m * 100_000_000 + dd * 1_000_000 + h * 10_000 + mi * 100 + se)
}

/// What the log says in figures: counts by level, the most frequent errors, activity by user, events by hour.
#[derive(Debug, Default)]
pub struct Stats {
    pub total: usize,
    pub by_level: BTreeMap<Level, usize>,
    /// (count, event, comment) of errors and warnings with the same event and text, most frequent first
    pub top_errors: Vec<(usize, String, String)>,
    /// (user, events), most active first; an empty name — `<не указан>`
    pub by_user: Vec<(String, usize)>,
    pub by_event: Vec<(String, usize)>,
    /// hour 0–23 → events
    pub by_hour: [usize; 24],
    pub first: u64,
    pub last: u64,
}

pub fn stats(events: &[Event]) -> Stats {
    let mut s = Stats { total: events.len(), ..Default::default() };
    let mut errors: HashMap<(String, String), usize> = HashMap::new();
    let (mut users, mut evs): (HashMap<String, usize>, HashMap<String, usize>) = Default::default();
    for e in events {
        *s.by_level.entry(e.level()).or_default() += 1;
        if matches!(e.level(), Level::Error | Level::Warning) {
            let first = e.comment.lines().next().unwrap_or("").chars().take(200).collect::<String>();
            *errors.entry((e.event_ru(), first)).or_default() += 1;
        }
        *users.entry(if e.user.is_empty() { "<не указан>".into() } else { e.user.clone() }).or_default() += 1;
        *evs.entry(e.event_ru()).or_default() += 1;
        s.by_hour[(e.date / 10_000 % 100).min(23) as usize] += 1;
        s.first = if s.first == 0 { e.date } else { s.first.min(e.date) };
        s.last = s.last.max(e.date);
    }
    s.top_errors = errors.into_iter().map(|((ev, c), n)| (n, ev, c)).collect();
    s.top_errors.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    s.by_user = users.into_iter().collect();
    s.by_user.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    s.by_event = evs.into_iter().collect();
    s.by_event.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    s
}

/// The events as CSV (`;`, UTF-8 with BOM: Excel opens it as is).
pub fn to_csv(events: &[Event]) -> String {
    let q = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
    let mut out = String::from("\u{feff}Дата;Важность;Пользователь;Компьютер;Приложение;Событие;Метаданные;Комментарий;Данные;Сеанс;Транзакция\n");
    for e in events {
        out += &[e.when(), e.level().ru().into(), q(&e.user), q(&e.computer), q(&e.app_ru()), q(&e.event_ru()), q(&e.metadata), q(&e.comment), q(&e.data), e.session.to_string(), e.transaction.into()].join(";");
        out.push('\n');
    }
    out
}

/// The name of an application as the platform shows it.
pub fn app_ru(a: &str) -> String {
    match a {
        "1CV8" => "Толстый клиент",
        "1CV8C" => "Тонкий клиент",
        "WebClient" => "Веб-клиент",
        "Designer" => "Конфигуратор",
        "COMConnection" => "COM-соединение",
        "WSConnection" => "Сеанс web-сервиса",
        "HTTPServiceConnection" => "Соединение с HTTP-сервисом",
        "BackgroundJob" => "Фоновое задание",
        "SystemBackgroundJob" => "Системное фоновое задание",
        "SrvrConsole" => "Консоль кластера",
        "COMConsole" => "COM-администратор",
        "JobScheduler" => "Планировщик заданий",
        "Debugger" => "Отладчик",
        "OpenIDProvider" => "OpenID провайдер",
        "RAS" => "Сервер администрирования",
        "MobileClient" => "Мобильный клиент",
        _ => return a.to_string(),
    }
    .to_string()
}

/// The name of an event as the platform shows it (the usual ones; others as stored).
pub fn event_ru(e: &str) -> String {
    let known = match e {
        "_$Session$_.Start" => "Сеанс. Начало",
        "_$Session$_.Finish" => "Сеанс. Завершение",
        "_$Session$_.Authentication" => "Сеанс. Аутентификация",
        "_$Session$_.AuthenticationError" => "Сеанс. Ошибка аутентификации",
        "_$Session$_.ConfigExtensionApplyError" => "Сеанс. Ошибка применения расширения конфигурации",
        "_$Data$_.New" => "Данные. Добавление",
        "_$Data$_.Update" => "Данные. Изменение",
        "_$Data$_.Delete" => "Данные. Удаление",
        "_$Data$_.Post" => "Данные. Проведение",
        "_$Data$_.Unpost" => "Данные. Отмена проведения",
        "_$Data$_.NewPredefinedData" => "Данные. Добавление предопределенных данных",
        "_$Data$_.TotalsPeriodUpdate" => "Данные. Изменение периода рассчитанных итогов",
        "_$Transaction$_.Begin" => "Транзакция. Начало",
        "_$Transaction$_.Commit" => "Транзакция. Фиксация",
        "_$Transaction$_.Rollback" => "Транзакция. Отмена",
        "_$InfoBase$_.ConfigUpdate" => "Информационная база. Изменение конфигурации",
        "_$InfoBase$_.DBConfigUpdate" => "Информационная база. Изменение конфигурации базы данных",
        "_$InfoBase$_.DBConfigUpdateStart" => "Информационная база. Запуск обновления конфигурации базы данных",
        "_$InfoBase$_.DBConfigExtensionUpdate" => "Информационная база. Изменение расширения конфигурации",
        "_$InfoBase$_.PredefinedDataUpdate" => "Информационная база. Обновление предопределенных данных",
        "_$InfoBase$_.DumpStart" => "Информационная база. Начало выгрузки в файл",
        "_$InfoBase$_.DumpFinish" => "Информационная база. Окончание выгрузки в файл",
        "_$InfoBase$_.DumpError" => "Информационная база. Ошибка выгрузки в файл",
        "_$InfoBase$_.RestoreStart" => "Информационная база. Начало загрузки из файла",
        "_$InfoBase$_.RestoreFinish" => "Информационная база. Окончание загрузки из файла",
        "_$InfoBase$_.RestoreError" => "Информационная база. Ошибка загрузки из файла",
        "_$InfoBase$_.SetPredefinedDataUpdate" => "Информационная база. Установка обновления предопределенных данных",
        "_$InfoBase$_.EventLogSettingsUpdate" => "Информационная база. Изменение параметров журнала регистрации",
        "_$InfoBase$_.EventLogReduce" => "Информационная база. Сокращение журнала регистрации",
        "_$User$_.New" => "Пользователи. Добавление",
        "_$User$_.Update" => "Пользователи. Изменение",
        "_$User$_.Delete" => "Пользователи. Удаление",
        "_$User$_.AuthenticationLock" => "Пользователи. Блокировка аутентификации",
        "_$Job$_.Start" => "Фоновое задание. Запуск",
        "_$Job$_.Succeed" => "Фоновое задание. Успешное завершение",
        "_$Job$_.Fail" => "Фоновое задание. Ошибка выполнения",
        "_$Job$_.Cancel" => "Фоновое задание. Отмена",
        "_$Job$_.Terminate" => "Фоновое задание. Принудительное завершение",
        "_$PerformError$_" => "Ошибка выполнения",
        "_$Access$_.Access" => "Доступ. Доступ",
        "_$Access$_.AccessDenied" => "Доступ. Отказ в доступе",
        _ => "",
    };
    if known.is_empty() {
        e.to_string()
    } else {
        known.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LGF: &str = "\u{feff}1CV8LOG(ver 2.0)\na73b41a8-2bef-444c-83fb-38230fe7e3b3\n\n{1,071523a4-516f-4fce-ba4b-0d11ab7a1893,\"\",1},\n{1,11111111-516f-4fce-ba4b-0d11ab7a1893,\"Иванов\",2},\n{2,\"pc-1\",1},\n{3,\"Designer\",1},\n{3,\"1CV8C\",2},\n{6,\"srv\",1},\n{4,\"_$InfoBase$_.DBConfigUpdateStart\",1},\n{4,\"_$Data$_.Post\",2},\n{5,f9b413e4-7a81-4567-8e35-6b8f42f69e49,\"Документ.Реализация\",1}";
    const LGP: &str = "\u{feff}1CV8LOG(ver 2.0)\na73b41a8-2bef-444c-83fb-38230fe7e3b3\n\n{20261221130027,N,\n{0,0},1,1,1,1352044,1,I,\"\",0,\n{\"U\"},\"\",1,0,0,2,0,\n{0}\n},\n{20261221140510,R,\n{2451a2b,3},2,1,2,77,2,E,\"Недостаточно товара \"\"Ручка\"\"\",1,\n{\"R\",123},\"Реализация 5\",1,0,0,9,0,\n{0}\n},\n{20261221140511,U,\n{0,0},2,1,2,77,2,E,\"Недостаточно товара \"\"Ручка\"\"\",1,\n{\"U\"},\"\",1,0,0,9,0,\n{0}\n},\n{2026122114";

    fn sample() -> Vec<Event> {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("1Cv8.lgf"), LGF).unwrap();
        std::fs::write(dir.path().join("20261221000000.lgp"), LGP).unwrap();
        read(dir.path()).unwrap()
    }

    /// names come from the dictionaries; the unfinished last record is skipped; quotes are unescaped
    #[test]
    fn reads_the_text_log() {
        let ev = sample();
        assert_eq!(ev.len(), 3);
        assert_eq!(ev[0].when(), "21.12.2026 13:00:27");
        assert_eq!(ev[0].app_ru(), "Конфигуратор");
        assert_eq!(ev[0].event_ru(), "Информационная база. Запуск обновления конфигурации базы данных");
        assert_eq!(ev[1].user, "Иванов");
        assert_eq!(ev[1].level(), Level::Error);
        assert_eq!(ev[1].comment, "Недостаточно товара \"Ручка\"");
        assert_eq!(ev[1].metadata, "Документ.Реализация");
        assert_eq!(ev[1].data, "Реализация 5");
        assert_eq!(ev[1].transaction, "Отменена");
        assert_eq!(ev[1].session, 9);
        assert_eq!(ev[1].app_ru(), "Тонкий клиент");
    }

    #[test]
    fn filter_and_stats() {
        let ev = sample();
        let f = Filter { levels: vec![Level::Error], user: "иван".into(), from: parse_date("21.12.2026 14:00", false), ..Default::default() };
        assert_eq!(ev.iter().filter(|e| f.keeps(e)).count(), 2);
        let s = stats(&ev);
        assert_eq!(s.by_level[&Level::Error], 2);
        assert_eq!(s.top_errors[0], (2, "Данные. Проведение".to_string(), "Недостаточно товара \"Ручка\"".to_string()));
        assert_eq!(s.by_user[0], ("Иванов".to_string(), 2));
        assert_eq!(s.by_hour[14], 2);
        assert!(to_csv(&ev).lines().nth(2).unwrap().contains("\"Недостаточно товара \"\"Ручка\"\"\""));
    }

    #[test]
    fn dates() {
        assert_eq!(parse_date("2026-12-21", true), Some(20261221235959));
        assert_eq!(parse_date("21.12.2026 9:05", false), Some(20261221090500));
        // 2026-12-21 13:00:27 as .lgd keeps it
        let days_to_2026: i64 = (1..2026).map(|y: i64| if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) { 366 } else { 365 }).sum::<i64>() + 334 + 20;
        assert_eq!(lgd_date((days_to_2026 * 86_400 + 13 * 3600 + 27) * 10_000), 20261221130027);
    }

    /// .lgd: a file with the platform's tables
    #[test]
    fn reads_sqlite_log() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("1Cv8.lgd");
        let c = rusqlite::Connection::open(&p).unwrap();
        c.execute_batch(
            "CREATE TABLE EventLog (rowID INTEGER PRIMARY KEY, severity INTEGER, date INTEGER, connectID INTEGER, session INTEGER, transactionStatus INTEGER, transactionDate INTEGER, transactionID INTEGER, userCode INTEGER, computerCode INTEGER, appCode INTEGER, eventCode INTEGER, comment TEXT, metadataCodes TEXT, sessionDataSplitCode INTEGER, dataType INTEGER, data TEXT, dataPresentation TEXT, workServerCode INTEGER, primaryPortCode INTEGER, secondaryPortCode INTEGER);
             CREATE TABLE UserCodes (code INTEGER PRIMARY KEY, uuid TEXT, name TEXT);
             CREATE TABLE ComputerCodes (code INTEGER PRIMARY KEY, name TEXT);
             CREATE TABLE AppCodes (code INTEGER PRIMARY KEY, name TEXT);
             CREATE TABLE EventCodes (code INTEGER PRIMARY KEY, name TEXT);
             CREATE TABLE MetadataCodes (code INTEGER PRIMARY KEY, uuid TEXT, name TEXT);
             CREATE TABLE WorkServerCodes (code INTEGER PRIMARY KEY, name TEXT);
             INSERT INTO UserCodes VALUES (1, 'u', 'Петров');
             INSERT INTO AppCodes VALUES (1, 'BackgroundJob');
             INSERT INTO EventCodes VALUES (1, '_$Job$_.Fail');
             INSERT INTO MetadataCodes VALUES (1, 'm', 'Документ.Заказ');",
        )
        .unwrap();
        let days: i64 = (1..2026).map(|y: i64| if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) { 366 } else { 365 }).sum::<i64>() + 334 + 20;
        c.execute(
            "INSERT INTO EventLog (severity, date, connectID, session, transactionStatus, userCode, computerCode, appCode, eventCode, comment, metadataCodes, dataPresentation, workServerCode) VALUES (3, ?1, 5, 7, 0, 1, 0, 1, 1, 'тайм-аут', '1', '', 0)",
            [(days * 86_400 + 8 * 3600) * 10_000],
        )
        .unwrap();
        drop(c);
        let ev = read(dir.path()).unwrap();
        assert_eq!(ev.len(), 1);
        assert_eq!(ev[0].when(), "21.12.2026 08:00:00");
        assert_eq!((ev[0].level(), ev[0].user.as_str(), ev[0].metadata.as_str()), (Level::Error, "Петров", "Документ.Заказ"));
        assert_eq!(ev[0].event_ru(), "Фоновое задание. Ошибка выполнения");
    }
}
