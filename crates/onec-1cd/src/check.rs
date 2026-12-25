//! Integrity check: every object readable, pages inside the file and owned by one object,
//! data length a multiple of the record length, and (deep mode) every record's blobs readable.
use crate::db::{Db, Object};
use crate::schema::FieldType;
use crate::table::Table;
use crate::value::Value;
use crate::{Cancelled, Progress};
use anyhow::Result;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone)]
pub struct Issue {
    pub severity: Severity,
    /// Table name, or "" for the file itself.
    pub table: String,
    pub text: String,
}

#[derive(Debug, Default)]
pub struct Report {
    pub issues: Vec<Issue>,
    pub tables: usize,
    pub tables_damaged: usize,
    pub pages_total: u64,
    pub pages_used: u64,
    pub pages_free: u64,
    pub records_checked: u64,
}

impl Report {
    pub fn errors(&self) -> usize {
        self.issues.iter().filter(|i| i.severity == Severity::Error).count()
    }
    fn add(&mut self, severity: Severity, table: &str, text: impl Into<String>) {
        self.issues.push(Issue { severity, table: table.to_string(), text: text.into() });
    }
    pub fn to_text(&self) -> String {
        let mut s = format!(
            "Таблиц: {}, повреждено: {}. Страниц: {} (занято {}, свободно {}). Проверено записей: {}.\nОшибок: {}, предупреждений: {}.\n",
            self.tables,
            self.tables_damaged,
            self.pages_total,
            self.pages_used,
            self.pages_free,
            self.records_checked,
            self.errors(),
            self.issues.iter().filter(|i| i.severity == Severity::Warning).count()
        );
        for i in &self.issues {
            let sev = match i.severity {
                Severity::Error => "ОШИБКА",
                Severity::Warning => "внимание",
                Severity::Info => "инфо",
            };
            let t = if i.table.is_empty() { "файл".to_string() } else { i.table.clone() };
            s += &format!("[{sev}] {t}: {}\n", i.text);
        }
        s
    }
}

/// Page owners: 0 = nobody, otherwise index+1 of the owner in `owners_names`.
struct Pages {
    owner: Vec<u32>,
    names: Vec<String>,
}

impl Pages {
    fn claim(&mut self, page: u32, who: u32) -> Option<String> {
        let p = page as usize;
        if p >= self.owner.len() {
            return Some(format!("страница {page} за концом файла"));
        }
        let prev = self.owner[p];
        if prev != 0 && prev != who {
            return Some(format!("страница {page} уже занята объектом «{}»", self.names[prev as usize - 1]));
        }
        self.owner[p] = who;
        None
    }
}

/// `deep`: also read every record and every blob it references (slow on big bases).
pub fn check(db: &Db, deep: bool, p: &dyn Progress) -> Result<Report> {
    let mut r = Report { tables: db.tables.len(), pages_total: db.pages_in_file(), ..Default::default() };
    let ps = db.page_size as u64;
    if !db.file_len.is_multiple_of(ps) {
        r.add(Severity::Warning, "", format!("длина файла {} не кратна размеру страницы {ps}", db.file_len));
    }
    if db.page_count != db.pages_in_file() {
        r.add(
            Severity::Warning,
            "",
            format!("в заголовке {} страниц, в файле {}", db.page_count, db.pages_in_file()),
        );
    }
    for w in &db.warnings {
        r.add(Severity::Error, "", w.clone());
    }
    let mut pages = Pages { owner: vec![0; db.pages_in_file() as usize], names: Vec::new() };
    for i in 0..3.min(pages.owner.len()) {
        pages.owner[i] = u32::MAX; // header, free list, root
    }
    pages.names.push("служебные страницы".into());
    let claim_obj = |pages: &mut Pages, r: &mut Report, o: &Object, name: &str, table: &str| -> bool {
        pages.names.push(name.to_string());
        let who = pages.names.len() as u32;
        let mut ok = true;
        for &pg in std::iter::once(&o.header_page).chain(&o.alloc_pages).chain(&o.pages) {
            if let Some(e) = pages.claim(pg, who) {
                if pg as usize >= pages.owner.len() || pages.owner[pg as usize] != u32::MAX {
                    r.add(Severity::Error, table, format!("{name}: {e}"));
                    ok = false;
                }
            }
        }
        ok
    };
    // Free-pages object (page 1): 8.3.8 — signature 1C FF and the count at offset 16.
    if db.version == crate::Version::V8_3_8 {
        if let Ok(pg) = db.read_page(1) {
            if pg[0] == 0x1C && pg[1] == 0xFF {
                r.pages_free = u64::from_le_bytes(pg[16..24].try_into().unwrap()).min(r.pages_total);
            } else {
                r.add(Severity::Warning, "", "страница 1: нет подписи списка свободных страниц");
            }
        }
    }
    let total = db.tables.len() as u64;
    for (ti, td) in db.tables.iter().enumerate() {
        if !p.step(ti as u64, total) {
            return Err(Cancelled.into());
        }
        let issues_before = r.errors();
        let t = Table::open(db, ti);
        for e in &t.errors {
            r.add(Severity::Error, &td.name, e.clone());
        }
        let mut blob_ok = true;
        if let Some(d) = &t.data {
            claim_obj(&mut pages, &mut r, d, "данные", &td.name);
            if d.len % td.record_len as u64 != 0 {
                r.add(
                    Severity::Error,
                    &td.name,
                    format!("длина данных {} не кратна длине записи {}", d.len, td.record_len),
                );
            }
        }
        if let Some(b) = &t.blob {
            blob_ok = claim_obj(&mut pages, &mut r, b, "тексты и двоичные данные", &td.name);
            if b.len % 256 != 0 {
                r.add(Severity::Error, &td.name, format!("длина хранилища {} не кратна 256", b.len));
            }
        }
        if td.files[2] != 0 {
            match Object::open(db, td.files[2]) {
                Ok(o) => {
                    claim_obj(&mut pages, &mut r, &o, "индексы", &td.name);
                }
                Err(e) => r.add(Severity::Warning, &td.name, format!("индексы: {e:#} (данные не затронуты)")),
            }
        }
        if deep && t.data.is_some() {
            let blob_fields: Vec<usize> =
                td.fields.iter().enumerate().filter(|(_, f)| f.ftype.is_blob()).map(|(i, _)| i).collect();
            let mut buf = Vec::new();
            let mut bad_rec = 0u64;
            let mut bad_blob = 0u64;
            for s in 1..t.slots() {
                if t.read_slot(db, s, &mut buf).is_err() {
                    bad_rec += 1;
                    continue;
                }
                if Table::is_deleted(&buf) {
                    continue;
                }
                r.records_checked += 1;
                if !blob_ok {
                    continue;
                }
                for &fi in &blob_fields {
                    if let Value::Blob { idx, len, .. } = Value::decode(&td.fields[fi], &buf) {
                        if len == 0 {
                            continue;
                        }
                        match t.read_blob(db, idx) {
                            Ok(b) if b.len() as u64 == len as u64 => {}
                            Ok(b) if td.fields[fi].ftype == FieldType::Image && b.len() as u64 > len as u64 => {}
                            _ => bad_blob += 1,
                        }
                    }
                }
                if s % 65536 == 0 && !p.step(ti as u64, total) {
                    return Err(Cancelled.into());
                }
            }
            if bad_rec > 0 {
                r.add(Severity::Error, &td.name, format!("не читается записей: {bad_rec}"));
            }
            if bad_blob > 0 {
                r.add(Severity::Error, &td.name, format!("повреждено текстов/двоичных значений: {bad_blob}"));
            }
        }
        if r.errors() > issues_before {
            r.tables_damaged += 1;
        }
    }
    r.pages_used = pages.owner.iter().filter(|&&o| o != 0).count() as u64;
    let lost = r.pages_total.saturating_sub(r.pages_used + r.pages_free);
    if lost > 0 {
        r.add(
            Severity::Info,
            "",
            format!("страниц без владельца: {lost} (обычно это свободные страницы или старые версии объектов)"),
        );
    }
    p.step(total, total);
    Ok(r)
}
