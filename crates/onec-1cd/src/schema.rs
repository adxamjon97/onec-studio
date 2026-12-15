//! Table descriptions: `{"NAME",0,{"Fields",{...}},{"Indexes",...},{"Recordlock","0"},{"Files",d,b,i}}`
//! and the record layout computed from them.
use crate::brace::{self, Node};
use anyhow::{anyhow, bail, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldType {
    /// B: fixed binary (references, `_IDRREF`).
    Binary,
    /// L: boolean, 1 byte.
    Bool,
    /// N: decimal, BCD with a sign nibble.
    Numeric,
    /// NC: fixed UTF-16 string.
    FixStr,
    /// NVC: UTF-16 string with a u16 length.
    VarStr,
    /// RV: row version, 4×u32.
    Version,
    /// Hidden VERSION of a table with Recordlock=1 and no RV field: 2×u32.
    Version8,
    /// NT: unlimited text (UTF-16LE) in the blob storage.
    Text,
    /// I: binary data in the blob storage.
    Image,
    /// DT: date and time, 7 BCD bytes YYYYMMDDhhmmss.
    DateTime,
}

impl FieldType {
    pub fn parse(s: &str) -> Option<FieldType> {
        Some(match s {
            "B" => FieldType::Binary,
            "L" => FieldType::Bool,
            "N" => FieldType::Numeric,
            "NC" => FieldType::FixStr,
            "NVC" => FieldType::VarStr,
            "RV" => FieldType::Version,
            "NT" => FieldType::Text,
            "I" => FieldType::Image,
            "DT" | "D" => FieldType::DateTime,
            _ => return None,
        })
    }
    pub fn code(self) -> &'static str {
        match self {
            FieldType::Binary => "B",
            FieldType::Bool => "L",
            FieldType::Numeric => "N",
            FieldType::FixStr => "NC",
            FieldType::VarStr => "NVC",
            FieldType::Version => "RV",
            FieldType::Version8 => "V8",
            FieldType::Text => "NT",
            FieldType::Image => "I",
            FieldType::DateTime => "DT",
        }
    }
    /// Human name of the type, in Russian.
    pub fn title(self) -> &'static str {
        match self {
            FieldType::Binary => "двоичные",
            FieldType::Bool => "булево",
            FieldType::Numeric => "число",
            FieldType::FixStr => "строка фикс.",
            FieldType::VarStr => "строка",
            FieldType::Version | FieldType::Version8 => "версия",
            FieldType::Text => "текст",
            FieldType::Image => "двоичные данные",
            FieldType::DateTime => "дата",
        }
    }
    fn size(self, len: u32) -> u32 {
        match self {
            FieldType::Binary => len,
            FieldType::Bool => 1,
            FieldType::Numeric => (len + 2) / 2,
            FieldType::FixStr => len * 2,
            FieldType::VarStr => len * 2 + 2,
            FieldType::Version => 16,
            FieldType::Version8 => 8,
            FieldType::Text | FieldType::Image => 8,
            FieldType::DateTime => 7,
        }
    }
    /// Stored in the blob storage.
    pub fn is_blob(self) -> bool {
        matches!(self, FieldType::Text | FieldType::Image)
    }
}

#[derive(Debug, Clone)]
pub struct FieldDesc {
    pub name: String,
    pub ftype: FieldType,
    pub nullable: bool,
    pub length: u32,
    pub precision: u32,
    pub case_sensitive: bool,
    /// Offset of the field in a record (of the null byte, if nullable).
    pub offset: u32,
    /// Bytes taken in a record, null byte included.
    pub size: u32,
    /// Added by the reader (hidden VERSION), not in the description.
    pub hidden: bool,
}

#[derive(Debug, Clone)]
pub struct IndexDesc {
    pub name: String,
    pub unique: bool,
    pub fields: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct TableDesc {
    pub name: String,
    pub fields: Vec<FieldDesc>,
    pub indexes: Vec<IndexDesc>,
    pub recordlock: bool,
    /// Pages of the data, blob and index objects (0 = none).
    pub files: [u32; 3],
    pub record_len: u32,
    /// The description as stored.
    pub text: String,
}

impl TableDesc {
    pub fn parse(text: &str) -> Result<TableDesc> {
        let n = brace::parse(text)?;
        let l = n.list();
        let name = l.first().and_then(Node::text).ok_or_else(|| anyhow!("нет имени таблицы"))?.to_string();
        let mut t = TableDesc {
            name,
            fields: Vec::new(),
            indexes: Vec::new(),
            recordlock: false,
            files: [0; 3],
            record_len: 0,
            text: text.to_string(),
        };
        for part in l.iter().skip(1) {
            let p = part.list();
            match p.first().and_then(Node::text) {
                Some("Fields") => {
                    for f in &p[1..] {
                        let f = f.list();
                        let txt = |i: usize| f.get(i).and_then(Node::text).unwrap_or("");
                        let num = |i: usize| txt(i).parse::<u32>().unwrap_or(0);
                        let ftype = FieldType::parse(txt(1))
                            .ok_or_else(|| anyhow!("поле {}: неизвестный тип {}", txt(0), txt(1)))?;
                        t.fields.push(FieldDesc {
                            name: txt(0).to_string(),
                            ftype,
                            nullable: num(2) != 0,
                            length: num(3),
                            precision: num(4),
                            case_sensitive: txt(5) == "CS",
                            offset: 0,
                            size: 0,
                            hidden: false,
                        });
                    }
                }
                Some("Indexes") => {
                    for ix in &p[1..] {
                        let ix = ix.list();
                        t.indexes.push(IndexDesc {
                            name: ix.first().and_then(Node::text).unwrap_or("").to_string(),
                            unique: ix.get(1).and_then(Node::text) == Some("1"),
                            fields: ix[2.min(ix.len())..]
                                .iter()
                                .filter_map(|f| f.list().first().and_then(Node::text).map(String::from))
                                .collect(),
                        });
                    }
                }
                Some("Recordlock") => t.recordlock = p.get(1).and_then(Node::text) == Some("1"),
                Some("Files") => {
                    for (i, v) in p[1..].iter().take(3).enumerate() {
                        t.files[i] = v.text().and_then(|s| s.parse().ok()).unwrap_or(0);
                    }
                }
                _ => {}
            }
        }
        t.layout()?;
        Ok(t)
    }

    /// Record layout: byte 0 is the "deleted" flag; version fields (RV, hidden VERSION) come
    /// first, the others follow in description order; a nullable field has a leading null byte.
    fn layout(&mut self) -> Result<()> {
        let has_rv = self.fields.iter().any(|f| f.ftype == FieldType::Version);
        if self.recordlock && !has_rv {
            self.fields.push(FieldDesc {
                name: "VERSION".into(),
                ftype: FieldType::Version8,
                nullable: false,
                length: 0,
                precision: 0,
                case_sensitive: true,
                offset: 0,
                size: 0,
                hidden: true,
            });
        }
        let mut off = 1u32;
        for pass in 0..2 {
            for f in self.fields.iter_mut() {
                let is_ver = matches!(f.ftype, FieldType::Version | FieldType::Version8);
                if is_ver != (pass == 0) {
                    continue;
                }
                f.offset = off;
                f.size = f.ftype.size(f.length) + f.nullable as u32;
                off = off.checked_add(f.size).ok_or_else(|| anyhow!("слишком длинная запись"))?;
            }
        }
        self.record_len = off.max(5);
        if self.record_len > 1 << 20 {
            bail!("запись {} байт — описание повреждено", self.record_len);
        }
        Ok(())
    }

    pub fn has_blobs(&self) -> bool {
        self.fields.iter().any(|f| f.ftype.is_blob())
    }

    pub fn field_index(&self, name: &str) -> Option<usize> {
        self.fields.iter().position(|f| f.name.eq_ignore_ascii_case(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layout_puts_versions_first() {
        let t = TableDesc::parse(
            "{\"_Reference1\",0,{\"Fields\",{\"_IDRREF\",\"B\",0,16,0,\"CS\"},{\"_VERSION\",\"RV\",0,0,0,\"CS\"},\
             {\"_FLD2\",\"N\",1,10,2,\"CS\"}},{\"Indexes\"},{\"Recordlock\",\"0\"},{\"Files\",5,6,7}}",
        )
        .unwrap();
        assert_eq!(t.fields[1].offset, 1); // RV first
        assert_eq!(t.fields[0].offset, 17);
        assert_eq!(t.fields[2].offset, 33);
        assert_eq!(t.fields[2].size, 1 + 6);
        assert_eq!(t.record_len, 40);
        assert_eq!(t.files, [5, 6, 7]);
    }
    #[test]
    fn hidden_version_for_recordlock() {
        let t = TableDesc::parse(
            "{\"T\",0,{\"Fields\",{\"A\",\"L\",0,0,0,\"CS\"}},{\"Indexes\"},{\"Recordlock\",\"1\"},{\"Files\",1,0,0}}",
        )
        .unwrap();
        assert_eq!(t.fields.len(), 2);
        assert_eq!(t.fields[1].offset, 1);
        assert_eq!(t.fields[0].offset, 9);
        assert_eq!(t.record_len, 10);
    }
}
