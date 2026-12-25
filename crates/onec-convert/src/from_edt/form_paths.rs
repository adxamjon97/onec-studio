//! Знак ~ неразрешённого пути данных динамического списка: Конфигуратор пишет `~Список.Поле` для пути, который
//! не разрешается, EDT хранит путь без знака. Перенос form-paths.mjs (v8conv, MIT).
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::LazyLock;

const W: &str = r"[\wА-Яа-яЁё]";

const STD: &[(&str, &str)] = &[
    ("Catalog", "Ref Ссылка DeletionMark ПометкаУдаления Predefined Предопределенный PredefinedDataName ИмяПредопределенныхДанных Code Код Description Наименование Owner Владелец Parent Родитель IsFolder ЭтоГруппа"),
    ("Document", "Ref Ссылка DeletionMark ПометкаУдаления Date Дата Number Номер Posted Проведен"),
    ("Enum", "Ref Ссылка Order Порядок"),
    ("ChartOfCharacteristicTypes", "Ref Ссылка DeletionMark ПометкаУдаления Predefined Предопределенный PredefinedDataName ИмяПредопределенныхДанных Code Код Description Наименование Parent Родитель IsFolder ЭтоГруппа ValueType ТипЗначения"),
    ("ChartOfAccounts", "Ref Ссылка DeletionMark ПометкаУдаления Predefined Предопределенный PredefinedDataName ИмяПредопределенныхДанных Code Код Description Наименование Parent Родитель Order Порядок Type Вид OffBalance Забалансовый"),
    ("ChartOfCalculationTypes", "Ref Ссылка DeletionMark ПометкаУдаления Predefined Предопределенный PredefinedDataName ИмяПредопределенныхДанных Code Код Description Наименование ActionPeriodIsBasic ПериодДействияБазовый"),
    ("ExchangePlan", "Ref Ссылка DeletionMark ПометкаУдаления Code Код Description Наименование SentNo НомерОтправленного ReceivedNo НомерПринятого ThisNode ЭтотУзел"),
    ("BusinessProcess", "Ref Ссылка DeletionMark ПометкаУдаления Date Дата Number Номер Started Стартован Completed Завершен HeadTask ВедущаяЗадача"),
    ("Task", "Ref Ссылка DeletionMark ПометкаУдаления Date Дата Number Номер Executed Выполнена Description Наименование BusinessProcess БизнесПроцесс RoutePoint ТочкаМаршрута"),
    ("DocumentJournal", "Ref Ссылка Type Тип Date Дата Number Номер Posted Проведен DeletionMark ПометкаУдаления"),
    ("InformationRegister", "Period Период Recorder Регистратор LineNumber НомерСтроки Active Активность"),
    ("AccumulationRegister", "Period Период Recorder Регистратор LineNumber НомерСтроки Active Активность RecordType ВидДвижения"),
    ("AccountingRegister", "Period Период Recorder Регистратор LineNumber НомерСтроки Active Активность Account Счет AccountDr СчетДт AccountCr СчетКт PeriodAdjustment УточнениеПериода"),
    ("CalculationRegister", "Recorder Регистратор LineNumber НомерСтроки Active Активность CalculationType ВидРасчета RegistrationPeriod ПериодРегистрации ReversingEntry Сторно ActionPeriod ПериодДействия BegOfActionPeriod ПериодДействияНачало EndOfActionPeriod ПериодДействияКонец BegOfBasePeriod БазовыйПериодНачало EndOfBasePeriod БазовыйПериодКонец"),
];
const VERSIONED: &[&str] = &[
    "Catalog", "Document", "ChartOfCharacteristicTypes", "ChartOfAccounts", "ChartOfCalculationTypes", "ExchangePlan",
    "BusinessProcess", "Task",
];
const FOLDER: &[(&str, &str, &str)] = &[
    ("Catalog", "Catalogs", "Справочник"),
    ("Document", "Documents", "Документ"),
    ("Enum", "Enums", "Перечисление"),
    ("ChartOfCharacteristicTypes", "ChartsOfCharacteristicTypes", "ПланВидовХарактеристик"),
    ("ChartOfAccounts", "ChartsOfAccounts", "ПланСчетов"),
    ("ChartOfCalculationTypes", "ChartsOfCalculationTypes", "ПланВидовРасчета"),
    ("ExchangePlan", "ExchangePlans", "ПланОбмена"),
    ("BusinessProcess", "BusinessProcesses", "БизнесПроцесс"),
    ("Task", "Tasks", "Задача"),
    ("DocumentJournal", "DocumentJournals", "ЖурналДокументов"),
    ("InformationRegister", "InformationRegisters", "РегистрСведений"),
    ("AccumulationRegister", "AccumulationRegisters", "РегистрНакопления"),
    ("AccountingRegister", "AccountingRegisters", "РегистрБухгалтерии"),
    ("CalculationRegister", "CalculationRegisters", "РегистрРасчета"),
];
const QUERY_ONLY: &[&str] = &[
    "presentation", "представление", "pointintime", "моментвремени", "extdimensiontypes", "видысубконто",
    "basecalculationtypes", "базовыевидырасчета", "leadingcalculationtypes", "ведущиевидырасчета",
    "displacingcalculationtypes", "вытесняющиевидырасчета",
];
const LIST_ALL: &[&str] = &["defaultpicture", "стандартнаякартинка"];
const SERVICE: &[&str] =
    &["ref", "ссылка", "deletionmark", "пометкаудаления", "isfolder", "этогруппа", "posted", "проведен", "owner", "владелец"];
const LIST_PROPS: &[&str] = &[
    "filter", "отбор", "order", "порядок", "group", "группировка", "parameters", "параметры", "conditionalappearance",
    "условноеоформление", "settingscomposer", "компоновщикнастроек",
];

fn std_of(kind: &str) -> Option<String> {
    let s = STD.iter().find(|x| x.0 == kind)?.1;
    Some(if VERSIONED.contains(&kind) { format!("{s} DataVersion ВерсияДанных") } else { s.to_string() })
}
/// The standard attributes of a kind of object: (Russian name, English name); the platform keeps the English one.
pub fn std_names(kind: &str) -> Vec<(String, String)> {
    let Some(s) = std_of(kind) else { return vec![] };
    let w: Vec<&str> = s.split_whitespace().collect();
    w.chunks(2).filter(|c| c.len() == 2).map(|c| (c[1].to_string(), c[0].to_string())).collect()
}
fn folder(kind: &str) -> Option<&'static str> {
    FOLDER.iter().find(|x| x.0 == kind).map(|x| x.1)
}
/// Вид таблицы языка запросов (русский или английский, нижний регистр) -> вид.
fn kind_of(w: &str) -> Option<&'static str> {
    let w = w.to_lowercase();
    FOLDER.iter().find(|x| x.0.to_lowercase() == w || x.2.to_lowercase() == w).map(|x| x.0)
}
fn kinds_alt() -> String {
    FOLDER.iter().flat_map(|x| [x.0.to_lowercase(), x.2.to_lowercase()]).collect::<Vec<_>>().join("|")
}

static PAIR: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    let mut m = HashMap::new();
    for (k, _) in STD {
        let s = std_of(k).unwrap().to_lowercase();
        let w: Vec<&str> = s.split(' ').collect();
        for p in w.chunks(2) {
            if p.len() == 2 {
                m.insert(p[0].to_string(), p[1].to_string());
                m.insert(p[1].to_string(), p[0].to_string());
            }
        }
    }
    m
});

fn other_name(f: &str) -> Option<String> {
    static A: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(extdimensiontype|extdimension)(dr|cr)?(\d)$").unwrap());
    static B: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(видсубконто|субконто)(дт|кт)?(\d)$").unwrap());
    static C: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(.+)(dr|cr)$").unwrap());
    static D: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(.+)(дт|кт)$").unwrap());
    if let Some(p) = PAIR.get(f) {
        return Some(p.clone());
    }
    if let Some(m) = A.captures(f) {
        let side = m.get(2).map_or("", |s| if s.as_str() == "dr" { "дт" } else { "кт" });
        return Some(format!("{}{side}{}", if &m[1] == "extdimension" { "субконто" } else { "видсубконто" }, &m[3]));
    }
    if let Some(m) = B.captures(f) {
        let side = m.get(2).map_or("", |s| if s.as_str() == "дт" { "dr" } else { "cr" });
        return Some(format!("{}{side}{}", if &m[1] == "субконто" { "extdimension" } else { "extdimensiontype" }, &m[3]));
    }
    if let Some(m) = C.captures(f) {
        return Some(format!("{}{}", &m[1], if &m[2] == "dr" { "дт" } else { "кт" }));
    }
    if let Some(m) = D.captures(f) {
        return Some(format!("{}{}", &m[1], if &m[2] == "дт" { "dr" } else { "cr" }));
    }
    None
}

struct Common {
    name: String,
    auto: bool,
    use_: HashMap<String, String>,
}

fn common_attributes(src: &Path) -> Vec<Common> {
    static R: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"<content>\s*<metadata>([^<]+)</metadata>(?:\s*<use>([^<]+)</use>)?").unwrap());
    let d = src.join("CommonAttributes");
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(&d) else { return out };
    let mut names: Vec<String> = rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    for n in names {
        let Ok(t) = std::fs::read_to_string(d.join(&n).join(format!("{n}.mdo"))) else { continue };
        let use_ = R
            .captures_iter(&t)
            .map(|m| (m[1].to_string(), m.get(2).map_or("Auto", |x| x.as_str()).to_string()))
            .collect();
        out.push(Common { name: n.to_lowercase(), auto: !t.contains("<autoUse>DontUse<"), use_ });
    }
    out
}

#[derive(Default)]
struct Table {
    has: HashSet<String>,
    std: HashSet<String>,
    hidden: HashSet<String>,
    tabular: HashSet<String>,
    keys: HashSet<String>,
}
impl Table {
    fn has(&self, f: &str) -> bool {
        self.has.contains(f)
    }
}

fn top<'a>(t: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("\n  <{tag}>");
    let i = t.find(&open)? + open.len();
    let rest = &t[i..];
    Some(&rest[..rest.find('<').unwrap_or(rest.len())])
}

fn table_fields(src: &Path, table: &str, common: &[Common]) -> Option<Table> {
    let mut it = table.split('.');
    let kind = it.next()?;
    let name = it.next()?;
    let file = src.join(folder(kind)?).join(name).join(format!("{name}.mdo"));
    let t = std::fs::read_to_string(file).ok()?;
    let std_s = std_of(kind)?.to_lowercase();
    let mut out = Table::default();
    out.has = std_s.split(' ').map(String::from).collect();
    out.std = out.has.clone();
    let drop = |o: &mut Table, w: &[&str]| {
        for x in w {
            o.has.remove(*x);
        }
    };
    let num = |v: Option<&str>| v.and_then(|x| x.trim().parse::<f64>().ok()).unwrap_or(0.0);
    if matches!(kind, "Catalog" | "ChartOfCharacteristicTypes" | "ChartOfAccounts" | "ChartOfCalculationTypes" | "ExchangePlan") {
        if num(top(&t, "codeLength")) == 0.0 {
            drop(&mut out, &["code", "код"]);
        }
        if num(top(&t, "descriptionLength")) == 0.0 {
            drop(&mut out, &["description", "наименование"]);
        }
    }
    if kind == "Catalog" && !t.contains("\n  <owners>") {
        drop(&mut out, &["owner", "владелец"]);
    }
    static SA: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\n {2}<standardAttributes>\s*(?:<[^n][^>]*>[^<]*</[^>]+>\s*)*<name>(\w+)</name>").unwrap()
    });
    for m in SA.captures_iter(&t) {
        let l = m[1].to_lowercase();
        if !PAIR.contains_key(&l) {
            out.has.insert(l);
        }
    }
    let periodic = top(&t, "informationRegisterPeriodicity").unwrap_or("Nonperiodical") != "Nonperiodical";
    if kind == "InformationRegister" && !periodic {
        drop(&mut out, &["period", "период"]);
    }
    if matches!(kind, "Catalog" | "ChartOfCharacteristicTypes") {
        if top(&t, "hierarchical") != Some("true") {
            drop(&mut out, &["parent", "родитель", "isfolder", "этогруппа"]);
        } else if top(&t, "hierarchyType") == Some("HierarchyOfItems") {
            drop(&mut out, &["isfolder", "этогруппа"]);
        }
    }
    let object = format!("{kind}.{name}");
    for c in common {
        let u = c.use_.get(&object).map_or("Auto", String::as_str);
        if u == "Use" || (u == "Auto" && c.auto) {
            out.has.insert(c.name.clone());
        }
    }
    if kind != "Enum" {
        for x in LIST_ALL {
            out.has.insert(x.to_string());
        }
    }
    static MEM: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\n {2}<(attributes|dimensions|resources|columns|accountingFlags|addressingAttributes)(?: [^>]*)?>\s*<name>([^<]+)</name>").unwrap()
    });
    for m in MEM.captures_iter(&t) {
        let n = m[2].to_lowercase();
        let s = m.get(0).unwrap();
        let end = t[s.end()..].find("\n  <").map_or(t.len(), |i| s.end() + i);
        if t[s.start()..end].contains("\n    <passwordMode>true<") {
            out.hidden.insert(n);
            continue;
        }
        if kind == "AccountingRegister" && &m[1] != "attributes" {
            for x in ["dr", "cr", "дт", "кт"] {
                out.has.insert(format!("{n}{x}"));
            }
        }
        out.has.insert(n);
    }
    static TS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\n {2}<tabularSections[^>]*>").unwrap());
    for m in TS.find_iter(&t) {
        let rest = &t[m.end()..];
        if let Some(i) = rest.find("\n    <name>") {
            let r = &rest[i + 11..];
            if let Some(j) = r.find("</name>") {
                out.tabular.insert(r[..j].to_lowercase());
            }
        }
    }
    if kind == "InformationRegister" && top(&t, "writeMode") != Some("RecorderSubordinate") {
        if periodic {
            out.keys.insert("period".into());
            out.keys.insert("период".into());
        }
        static DIM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\n {2}<dimensions[^>]*>\s*<name>([^<]+)</name>").unwrap());
        for m in DIM.captures_iter(&t) {
            out.keys.insert(m[1].to_lowercase());
        }
    }
    if kind == "AccountingRegister" {
        for i in 1..=9 {
            for x in [
                "ExtDimensionDr", "ExtDimensionCr", "ExtDimension", "СубконтоДт", "СубконтоКт", "Субконто", "ExtDimensionTypeDr",
                "ExtDimensionTypeCr", "ВидСубконтоДт", "ВидСубконтоКт",
            ] {
                out.has.insert(format!("{x}{i}").to_lowercase());
            }
        }
    }
    Some(out)
}

pub struct Query {
    fields: HashSet<String>,
    implicit: HashSet<String>,
    star: bool,
    refs: Vec<(String, String)>,
    selected: Vec<(String, String)>,
    tables: Vec<String>,
    batch: bool,
}

fn is_w(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}
/// Слово `re` (без учёта регистра) на границе слова, первое вхождение: начало и конец совпадения.
fn word(t: &str, words: &str) -> Option<(usize, usize)> {
    let re = Regex::new(&format!(r"(?i)\b(?:{words})\b")).unwrap();
    re.find(t).map(|m| (m.start(), m.end()))
}
fn prev_char(t: &str, i: usize) -> Option<char> {
    t[..i].chars().next_back()
}

/// Поля списка выбора запроса (нижний регистр); None - запрос не читается.
pub fn query_fields(text: &str) -> Option<Query> {
    static COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"//[^\n]*").unwrap());
    static STR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#""(?:[^"]|"")*""#).unwrap());
    static BRACE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{[^{}]*\}").unwrap());
    static DROP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\s*(?:уничтожить|drop)\b").unwrap());
    static END: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(?:из|from|где|where|объединить|union)\b").unwrap());
    static LEAD: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)^(?:различные|distinct|разрешенные|allowed|первые\s+\d+|top\s+\d+)\s+").unwrap());
    static AS: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"(?i)\s(?:как|as)\s+({W}+)\s*$")).unwrap());
    static PLAIN: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"^({W}+(?:\.{W}+)*)$")).unwrap());
    static PK: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(&format!(r"(?i)^({W}+)\.({W}+)(?:\s+(?:как|as)\s+{W}+)?\s*$")).unwrap());
    static PAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"^&({W}+)$")).unwrap());
    static BARE: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"\s({W}+)\s*$")).unwrap());
    static KEYW: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)^(?:конец|end|null|истина|ложь|true|false|неопределено|undefined)$").unwrap());
    static STAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(^|\.)\*$").unwrap());
    static DEEP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.[^.]*\.").unwrap());
    static SRC: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(&format!(r"(?i)(?:^|[^\wА-Яа-яЁё.])({})\.({W}+)\s+(?:как|as)\s+({W}+)", kinds_alt())).unwrap());
    static FROM: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(&format!(r"(?i)(?:^|[^\wА-Яа-яЁё])(?:из|from|соединение|join)\s+({})\.({W}+)", kinds_alt())).unwrap()
    });

    let mut all = COMMENT.replace_all(text, " ").into_owned();
    all = STR.replace_all(&all, "\"\"").into_owned();
    loop {
        let n = BRACE.replace_all(&all, " ").into_owned();
        if n == all {
            break;
        }
        all = n;
    }
    let parts: Vec<&str> = all.split(';').filter(|x| !x.trim().is_empty() && !DROP.is_match(x)).collect();
    let t: &str = parts.iter().rev().find(|x| word(x, "поместить|into").is_none()).copied().unwrap_or(&all);
    let (_, sel_end) = word(t, "выбрать|select")?;
    let mut items: Vec<&str> = Vec::new();
    let mut depth = 0i32;
    let mut start = sel_end;
    let mut i = sel_end;
    let b = t.as_bytes();
    while i < t.len() {
        let c = b[i];
        if c == b'(' {
            depth += 1;
        } else if c == b')' {
            depth -= 1;
        } else if depth == 0 && c == b',' {
            items.push(&t[start..i]);
            start = i + 1;
        } else if depth == 0
            && t.is_char_boundary(i)
            && prev_char(t, i).is_none_or(char::is_whitespace)
            && END.is_match(&t[i..])
        {
            break;
        }
        i += 1;
    }
    items.push(&t[start..i.min(t.len())]);
    let mut q = Query {
        fields: HashSet::new(),
        implicit: HashSet::new(),
        star: false,
        refs: vec![],
        selected: vec![],
        tables: vec![],
        batch: parts.len() > 1,
    };
    let mut picked: Vec<(String, String)> = Vec::new();
    for it in items {
        let mut it = it.trim().to_string();
        while LEAD.is_match(&it) {
            it = LEAD.replace(&it, "").trim().to_string();
        }
        if it.is_empty() {
            continue;
        }
        if let Some(pk) = PK.captures(&it) {
            picked.push((pk[1].to_lowercase(), pk[2].to_lowercase()));
        }
        if let Some(a) = AS.captures(&it) {
            q.fields.insert(a[1].to_lowercase());
            continue;
        }
        if STAR.is_match(&it) {
            if !DEEP.is_match(&it) {
                q.star = true;
            }
            continue;
        }
        if let Some(p) = PAR.captures(&it) {
            q.fields.insert(p[1].to_lowercase());
            continue;
        }
        let m = PLAIN.captures(&it);
        if m.is_none() {
            if let Some(bare) = BARE.captures(&it) {
                if !KEYW.is_match(&bare[1]) {
                    q.fields.insert(bare[1].to_lowercase());
                    continue;
                }
            }
        }
        if let Some(m) = m {
            let s: Vec<&str> = m[1].split('.').collect();
            let n = if s.len() > 1 { s[1..].concat() } else { s[0].to_string() }.to_lowercase();
            q.fields.insert(n.clone());
            q.implicit.insert(n);
            if s.len() > 2 {
                q.fields.insert(s[s.len() - 1].to_lowercase());
            }
        }
    }
    let named = |a: &str| -> usize {
        let re = Regex::new(&format!(r"(?i)\s(?:как|as)\s+{}($|[^\wА-Яа-яЁё])", regex::escape(a))).unwrap();
        // как JS match /g: перекрытие хвостового символа не мешает счёту - имена разделены пробелами.
        re.find_iter(t).count()
    };
    let mut tables_of: HashMap<String, Vec<String>> = HashMap::new();
    for s in SRC.captures_iter(t) {
        let table = format!("{}.{}", kind_of(&s[1]).unwrap(), &s[2]);
        let k = s[3].to_lowercase();
        let v = tables_of.entry(k).or_default();
        if !v.contains(&table) {
            v.push(table.clone());
        }
        if named(&s[3]) != 1 || kind_of(&s[3]).is_some() {
            continue;
        }
        let use_ = Regex::new(&format!(r"(?i)(?:^|[^\wА-Яа-яЁё.]){}\.({W}+)", regex::escape(&s[3]))).unwrap();
        for u in use_.captures_iter(t) {
            q.refs.push((table.clone(), u[1].to_lowercase()));
        }
    }
    for (alias, field) in &picked {
        for table in tables_of.get(alias).into_iter().flatten() {
            q.selected.push((table.clone(), field.clone()));
        }
    }
    for s in FROM.captures_iter(t) {
        let end = s.get(0).unwrap().end();
        if t[end..].chars().next().is_some_and(|c| is_w(c) || c == '.') {
            continue;
        }
        let tb = format!("{}.{}", kind_of(&s[1]).unwrap(), &s[2]);
        if !q.tables.contains(&tb) {
            q.tables.push(tb);
        }
    }
    Some(q)
}

pub struct ListInfo {
    pub name: String,
    pub query: Option<String>,
    pub main_table: Option<String>,
    pub custom: bool,
    pub fields: Vec<String>,
    pub calculated: Vec<String>,
}

struct Judged {
    q: Option<Query>,
    main: Option<Table>,
    custom: bool,
    broken: bool,
    main_table: String,
    real: bool,
    dataset: HashSet<String>,
    calculated: HashSet<String>,
}

pub struct PathMarker {
    judged: HashMap<String, Judged>,
}

impl PathMarker {
    pub fn new(src: &Path, lists: &[ListInfo]) -> PathMarker {
        let common = common_attributes(src);
        let mut cache: HashMap<String, Option<Table>> = HashMap::new();
        let mut judged = HashMap::new();
        for l in lists {
            let q = if l.custom { l.query.as_deref().and_then(query_fields) } else { None };
            if l.custom && q.is_none() {
                continue;
            }
            let main = l.main_table.as_deref().filter(|m| !m.is_empty()).and_then(|m| table_fields(src, m, &common));
            if !l.custom && main.is_none() {
                continue;
            }
            let broken = q.as_ref().is_some_and(|q| {
                q.refs.iter().any(|(table, field)| {
                    let m = cache.entry(table.clone()).or_insert_with(|| table_fields(src, table, &common));
                    m.as_ref().is_some_and(|m| {
                        !m.has(field) && !m.tabular.contains(field) && !m.hidden.contains(field) && !QUERY_ONLY.contains(&field.as_str())
                    })
                }) || q.tables.iter().any(|tb| folder(tb.split('.').next().unwrap_or("")).is_some() && cache.entry(tb.clone()).or_insert_with(|| table_fields(src, tb, &common)).is_none())
            });
            let mt = l.main_table.clone().unwrap_or_default();
            judged.insert(
                l.name.to_lowercase(),
                Judged {
                    q,
                    main,
                    custom: l.custom,
                    broken,
                    real: !mt.is_empty() && mt.split('.').count() == 2,
                    main_table: mt,
                    dataset: l.fields.iter().map(|x| x.to_lowercase()).collect(),
                    calculated: l.calculated.iter().map(|x| x.to_lowercase()).collect(),
                },
            );
        }
        PathMarker { judged }
    }

    pub fn tabular(&self, list: &str, f: &str) -> bool {
        self.judged
            .get(&list.to_lowercase())
            .and_then(|j| j.main.as_ref())
            .is_some_and(|m| m.tabular.contains(&f.to_lowercase()))
    }

    pub fn mark(&self, raw: &str) -> String {
        let mut ch = raw.chars();
        ch.next();
        if raw.is_empty() || ch.as_str().contains('~') {
            return raw.to_string();
        }
        let p = raw.strip_prefix('~').unwrap_or(raw);
        let segs: Vec<&str> = p.split('.').collect();
        if segs.len() < 2 {
            return raw.to_string();
        }
        let Some(j) = self.judged.get(&segs[0].to_lowercase()) else { return raw.to_string() };
        let f = segs[1].to_lowercase();
        let fb = f.split('[').next().unwrap_or("");
        let main_has = |x: &str| j.main.as_ref().is_some_and(|m| m.has(x));
        let mut ok = if LIST_PROPS.contains(&fb) {
            true
        } else if j.broken {
            LIST_ALL.contains(&f.as_str()) && main_has(&f)
        } else if j.custom {
            let q = j.q.as_ref().unwrap();
            let has = |x: &str| q.fields.contains(x) || j.calculated.contains(x);
            let other = other_name(&f);
            let service = j.real
                && (SERVICE.contains(&f.as_str()) || (j.dataset.contains(&f) && !q.batch))
                && j.main.as_ref().is_some_and(|m| m.std.contains(&f) && m.has(&f))
                && !q.selected.iter().any(|(t, x)| *t == j.main_table && (*x == f || Some(x) == other.as_ref()));
            has(&f)
                || service
                || j.main.as_ref().is_some_and(|m| (LIST_ALL.contains(&f.as_str()) && m.has(&f)) || m.keys.contains(&f))
                || other.as_ref().is_some_and(|o| q.implicit.contains(o) && !j.dataset.contains(o))
                || (q.star && j.main.as_ref().is_none_or(|m| m.has(&f)))
        } else {
            main_has(&f)
                || j.main.as_ref().is_some_and(|m| m.tabular.contains(&f))
                || j.dataset.contains(&f)
                || j.calculated.contains(&f)
                || ((f == "pointintime" || f == "моментвремени") && j.main_table.starts_with("Document."))
        };
        if ok && segs.len() > 2 && (f == "ref" || f == "ссылка") && j.real {
            if let Some(m) = &j.main {
                let x = segs[2].to_lowercase();
                let x = x.split('[').next().unwrap_or("");
                if !m.has(x) && !m.tabular.contains(x) && !m.hidden.contains(x) && !QUERY_ONLY.contains(&x) {
                    ok = false;
                }
            }
        }
        if ok { p.to_string() } else { format!("~{p}") }
    }
}
