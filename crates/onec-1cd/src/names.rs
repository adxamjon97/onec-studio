//! 1C names of tables and fields.
//!
//! `PARAMS/DBNames` maps (kind, number) → metadata UUID: `{uuid,"Reference",59}` is `_Reference59`,
//! `{uuid,"Fld",123}` is `_Fld123`. The configuration in CONFIG names every UUID:
//! object and attribute definitions look like `{N,N,uuid},"Name"`.
use crate::brace::{self, Node};
use crate::config;
use crate::db::Db;
use crate::{Cancelled, Progress};
use anyhow::{anyhow, Result};
use regex::Regex;
use std::collections::HashMap;

#[derive(Default)]
pub struct NameMap {
    /// (lowercased kind, number) → uuid
    pub db_names: HashMap<(String, u32), String>,
    /// uuid → metadata name
    pub names: HashMap<String, String>,
    /// uuid → synonym («Единица измерения» for ЕдиницаИзмерения), Russian when there is one
    pub synonyms: HashMap<String, String>,
}

/// `{N,N,uuid},"Имя"` of an object description, and the synonym that follows it: `,{1,"ru","Синоним"}`.
pub fn names_re() -> Regex {
    Regex::new(r#"\{\d+,\d+,([0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12})\},"((?:[^"]|"")*)"(?:,\s*\{\d+((?:,"[^"]*","(?:[^"]|"")*")*)\})?"#)
        .unwrap()
}

/// Human names of standard fields, as 1C shows them.
fn std_caption(name: &str) -> Option<&'static str> {
    Some(match name {
        "_version" => "Версия данных",
        "_marked" => "Пометка удаления",
        "_parentidrref" => "Родитель",
        "_folder" => "Это элемент",
        "_owneridrref" | "_ownerid_rrref" => "Владелец",
        "_ownerid_rtref" => "Владелец (тип)",
        "_ownerid_type" => "Владелец (вид значения)",
        "_numberprefix" => "Префикс номера",
        "_recordertref" => "Регистратор (тип)",
        "_lineno" => "Номер строки",
        "_keyfield" => "Ключ строки",
        "_recordkind" => "Вид движения",
        "_nodetref" => "Узел (тип)",
        "_messageno" => "Номер сообщения",
        _ => return None,
    })
}

/// Kind prefixes of DBNames in Russian (metadata class).
fn kind_ru(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "reference" => "Справочник",
        "document" => "Документ",
        "enum" => "Перечисление",
        "const" => "Константа",
        "inforg" => "РегистрСведений",
        "accumrg" => "РегистрНакопления",
        "accumrgt" => "РегистрНакопления.Итоги",
        "accumrgtn" => "РегистрНакопления.ИтогиОборотов",
        "accrg" => "РегистрБухгалтерии",
        "acc" => "ПланСчетов",
        "chrc" => "ПланВидовХарактеристик",
        "ckinds" => "ПланВидовРасчета",
        "crg" => "РегистрРасчета",
        "node" => "ПланОбмена",
        "bpr" => "БизнесПроцесс",
        "bprpoints" => "БизнесПроцесс.Точки",
        "task" => "Задача",
        "documentjournal" => "ЖурналДокументов",
        "vt" => "ТабличнаяЧасть",
        "seq" => "Последовательность",
        _ => return None,
    })
}

/// Standard fields of 1C tables.
fn std_field(name: &str) -> Option<&'static str> {
    Some(match name {
        "_idrref" => "Ссылка",
        "_version" => "ВерсияДанных",
        "_marked" => "ПометкаУдаления",
        "_predefinedid" => "Предопределенный",
        "_parentidrref" => "Родитель",
        "_folder" => "ЭтоЭлемент",
        "_description" => "Наименование",
        "_code" => "Код",
        "_owneridrref" => "Владелец",
        "_ownerid_rrref" => "Владелец",
        "_ownerid_rtref" => "Владелец_Тип",
        "_ownerid_type" => "Владелец_ВидЗначения",
        "_date_time" => "Дата",
        "_number" => "Номер",
        "_numberprefix" => "ПрефиксНомера",
        "_posted" => "Проведен",
        "_period" => "Период",
        "_recorderrref" => "Регистратор",
        "_recordertref" => "Регистратор_Тип",
        "_lineno" => "НомерСтроки",
        "_active" => "Активность",
        "_keyfield" => "КлючСтроки",
        "_enumorder" => "Порядок",
        "_recordkind" => "ВидДвижения",
        "_nodetref" => "Узел_Тип",
        "_noderref" => "Узел",
        "_messageno" => "НомерСообщения",
        "_value" => "Значение",
        "_splitter" => "Разделитель",
        "_type" => "Тип",
        _ => return None,
    })
}

/// The synonym from `,"ru","Текст","en","Text"`: Russian first, else the first one.
fn synonym(langs: &str) -> Option<String> {
    let re = Regex::new(r#","([^"]*)","((?:[^"]|"")*)""#).ok()?;
    let mut first = None;
    for c in re.captures_iter(langs) {
        let text = c[2].replace("\"\"", "\"");
        if text.is_empty() {
            continue;
        }
        if &c[1] == "ru" {
            return Some(text);
        }
        first.get_or_insert(text);
    }
    first
}

/// Splits "Reference59" into ("reference", 59).
fn kind_num(seg: &str) -> Option<(String, u32)> {
    let p = seg.find(|c: char| c.is_ascii_digit())?;
    let (k, n) = seg.split_at(p);
    let digits: String = n.chars().take_while(|c| c.is_ascii_digit()).collect();
    if k.is_empty() {
        return None;
    }
    Some((k.to_lowercase(), digits.parse().ok()?))
}

impl NameMap {
    /// Reads DBNames and the names from the configuration (CONFIG). Takes a few seconds on
    /// big configurations: run it in a worker thread.
    pub fn build(db: &Db, p: &dyn Progress) -> Result<NameMap> {
        let mut m = NameMap::default();
        let dbn = config::read_file(db, "PARAMS", "DBNames")?
            .ok_or_else(|| anyhow!("в PARAMS нет файла DBNames"))?;
        m.read_db_names(&brace::utf8_text(&dbn.inflated()))?;
        m.read_config_names(db, p)?;
        Ok(m)
    }

    pub fn read_db_names(&mut self, text: &str) -> Result<()> {
        let n = brace::parse(text)?;
        fn walk(n: &Node, out: &mut HashMap<(String, u32), String>) {
            let l = n.list();
            if l.len() == 3 {
                if let (Node::Atom(u), Node::Str(k), Node::Atom(num)) = (&l[0], &l[1], &l[2]) {
                    if u.len() == 36 {
                        if let Ok(num) = num.parse() {
                            out.insert((k.to_lowercase(), num), u.clone());
                            return;
                        }
                    }
                }
            }
            for c in l {
                walk(c, out);
            }
        }
        walk(&n, &mut self.db_names);
        Ok(())
    }

    fn read_config_names(&mut self, db: &Db, p: &dyn Progress) -> Result<()> {
        // Object descriptions are the files named by a bare UUID (".0", ".1" are modules, forms...).
        let is_obj = |n: &str| n.len() == 36 && !n.contains('.');
        let Some(table) = config::main_table(db) else {
            return Ok(());
        };
        let files = config::read_files_filtered(db, table, is_obj, p)?;
        let re = names_re();
        let total = files.len() as u64;
        for (i, f) in files.iter().enumerate() {
            if i % 512 == 0 && !p.step(i as u64, total) {
                return Err(Cancelled.into());
            }
            if f.data.is_empty() {
                continue;
            }
            let text = brace::utf8_text(&f.inflated());
            self.add_names(&f.name, &text, &re);
        }
        Ok(())
    }

    /// Takes `{N,N,uuid},"Name"` pairs from one object description. The object's own UUID wins.
    pub fn add_names(&mut self, file: &str, text: &str, re: &Regex) {
        for c in re.captures_iter(text) {
            let u = c[1].to_string();
            let name = c[2].replace("\"\"", "\"");
            if name.is_empty() {
                continue;
            }
            if let Some(langs) = c.get(3) {
                if let Some(syn) = synonym(langs.as_str()) {
                    if syn != name && (u == file || !self.synonyms.contains_key(&u)) {
                        self.synonyms.insert(u.clone(), syn);
                    }
                }
            }
            if u == file {
                self.names.insert(u, name);
            } else {
                self.names.entry(u).or_insert(name);
            }
        }
    }

    /// The heading of a field for people: the synonym of the attribute («Единица измерения»), standard fields
    /// in words («Пометка удаления»), else the same as `field_title`.
    pub fn field_caption(&self, raw: &str) -> Option<String> {
        let low = raw.to_lowercase();
        if let Some(s) = std_caption(&low) {
            return Some(s.to_string());
        }
        let title = self.field_title(raw)?;
        let body = low.trim_start_matches('_');
        if let Some((k, n)) = kind_num(body) {
            let rest = &body[k.len() + n.to_string().len()..];
            let syn = self
                .db_names
                .get(&(k.clone(), n))
                .and_then(|u| self.synonyms.get(u));
            if let Some(syn) = syn {
                return Some(match rest {
                    "" | "rref" => syn.clone(),
                    "_type" => format!("{syn} (вид значения)"),
                    "_rtref" => format!("{syn} (тип)"),
                    r => format!("{syn} ({})", r.trim_start_matches('_').to_uppercase()),
                });
            }
        }
        Some(title)
    }

    fn name_of(&self, kind: &str, num: u32) -> Option<&str> {
        let u = self.db_names.get(&(kind.to_string(), num))?;
        self.names.get(u).map(String::as_str)
    }

    /// `_Reference59_VT123` → `Справочник.Номенклатура.Товары`.
    pub fn table_title(&self, raw: &str) -> Option<String> {
        let segs: Vec<&str> = raw.trim_start_matches('_').split('_').collect();
        let mut out: Vec<String> = Vec::new();
        for (i, s) in segs.iter().enumerate() {
            let (k, n) = kind_num(s)?;
            let name = self.name_of(&k, n);
            if i == 0 {
                // _ReferenceChngR5142 → Справочник.Номенклатура.Изменения
                if let (Some(base), Some(nm)) = (k.strip_suffix("chngr"), name) {
                    if let Some(kr) = kind_ru(base) {
                        out.extend([kr.to_string(), nm.to_string(), "Изменения".into()]);
                        continue;
                    }
                }
            }
            let kr = kind_ru(&k);
            match (i, name, kr) {
                (0, Some(nm), Some(kr)) => {
                    out.push(kr.to_string());
                    out.push(nm.to_string());
                }
                (0, Some(nm), None) => {
                    out.push(format!("{}({nm})", &s[..s.len() - n.to_string().len()]))
                }
                (0, None, _) => {
                    // ChngR / Opt / AggDict tables: number is the owner's in DBNames under its own kind
                    return None;
                }
                (_, Some(nm), _) => out.push(nm.to_string()),
                (_, None, _) => out.push(s.to_string()),
            }
        }
        Some(out.join("."))
    }

    /// `_FLD123RREF` → `Контрагент`, `_FLD123_TYPE` → `Контрагент_TYPE`, `_IDRREF` → `Ссылка`.
    pub fn field_title(&self, raw: &str) -> Option<String> {
        let low = raw.to_lowercase();
        if let Some(s) = std_field(&low) {
            return Some(s.to_string());
        }
        let body = low.trim_start_matches('_');
        let (k, n) = kind_num(body)?;
        let rest = &body[k.len() + n.to_string().len()..];
        if k == "lineno" {
            return Some("НомерСтроки".into());
        }
        if rest == "_idrref" {
            return Some("Ссылка".into()); // owner reference in a tabular section
        }
        let nm = self.name_of(&k, n)?;
        let suffix = match rest {
            "" | "rref" => String::new(),
            r => format!("_{}", r.trim_start_matches('_').to_uppercase()),
        };
        Some(format!("{nm}{suffix}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn titles() {
        let mut m = NameMap::default();
        m.read_db_names(
            "{3,{2,{11111111-1111-1111-1111-111111111111,\"Reference\",59},\
             {22222222-2222-2222-2222-222222222222,\"Fld\",123},\
             {33333333-3333-3333-3333-333333333333,\"VT\",60}}}",
        )
        .unwrap();
        let re = names_re();
        m.add_names(
            "11111111-1111-1111-1111-111111111111",
            "{1,{1,0,11111111-1111-1111-1111-111111111111},\"Номенклатура\",{0,0,22222222-2222-2222-2222-222222222222},\"Артикул\",\n{1,\"ru\",\"Артикул товара\"},\"\",{0,0,33333333-3333-3333-3333-333333333333},\"Товары\"}",
            &re,
        );
        assert_eq!(
            m.table_title("_Reference59").unwrap(),
            "Справочник.Номенклатура"
        );
        assert_eq!(
            m.table_title("_Reference59_VT60").unwrap(),
            "Справочник.Номенклатура.Товары"
        );
        assert_eq!(m.field_title("_FLD123").unwrap(), "Артикул");
        assert_eq!(m.field_caption("_FLD123RREF").unwrap(), "Артикул товара");
        assert_eq!(
            m.field_caption("_FLD123_TYPE").unwrap(),
            "Артикул товара (вид значения)"
        );
        assert_eq!(m.field_caption("_MARKED").unwrap(), "Пометка удаления");
        assert_eq!(m.field_title("_FLD123RREF").unwrap(), "Артикул");
        assert_eq!(m.field_title("_FLD123_TYPE").unwrap(), "Артикул_TYPE");
        assert_eq!(m.field_title("_IDRREF").unwrap(), "Ссылка");
        assert_eq!(m.field_title("_REFERENCE59_IDRREF").unwrap(), "Ссылка");
        assert!(m.table_title("CONFIG").is_none());
    }
}
