//! Decoding field values from record bytes.
use crate::schema::{FieldDesc, FieldType};

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    /// Decimal as text ("-12.50"), exact.
    Num(String),
    Str(String),
    Bin(Vec<u8>),
    /// Year, month, day, hour, minute, second.
    Date([u16; 6]),
    Version(Vec<u32>),
    /// A blob reference: first block and length in bytes; `text` for NT fields.
    Blob { idx: u32, len: u32, text: bool },
}

impl Value {
    /// Decodes field `f` from a whole record.
    pub fn decode(f: &FieldDesc, rec: &[u8]) -> Value {
        let mut o = f.offset as usize;
        let end = (f.offset + f.size) as usize;
        if end > rec.len() {
            return Value::Null;
        }
        if f.nullable {
            if rec[o] == 0 {
                return Value::Null;
            }
            o += 1;
        }
        let b = &rec[o..end];
        match f.ftype {
            FieldType::Binary => Value::Bin(b.to_vec()),
            FieldType::Bool => Value::Bool(b[0] != 0),
            FieldType::Numeric => Value::Num(bcd_number(b, f.length, f.precision)),
            FieldType::FixStr => Value::Str(utf16(b).trim_end().to_string()),
            FieldType::VarStr => {
                let n = (u16::from_le_bytes([b[0], b[1]]) as usize).min(f.length as usize);
                Value::Str(utf16(&b[2..2 + n * 2]))
            }
            FieldType::Version | FieldType::Version8 => {
                Value::Version(b.as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect())
            }
            FieldType::Text | FieldType::Image => Value::Blob {
                idx: u32::from_le_bytes(b[0..4].try_into().unwrap()),
                len: u32::from_le_bytes(b[4..8].try_into().unwrap()),
                text: f.ftype == FieldType::Text,
            },
            FieldType::DateTime => {
                let d: Vec<u16> = b.iter().flat_map(|x| [(x >> 4) as u16, (x & 15) as u16]).collect();
                let n = |a: usize, k: usize| d[a..a + k].iter().fold(0u16, |s, &x| s * 10 + x);
                Value::Date([n(0, 4), n(4, 2), n(6, 2), n(8, 2), n(10, 2), n(12, 2)])
            }
        }
    }

    /// Text shown in a cell or written to CSV (blobs are shown by the caller, see `Table::cell_text`).
    pub fn display(&self) -> String {
        match self {
            Value::Null => String::new(),
            Value::Bool(b) => if *b { "Да" } else { "Нет" }.into(),
            Value::Num(s) | Value::Str(s) => s.clone(),
            Value::Bin(b) => hex(b),
            Value::Date(d) => format_date(d),
            Value::Version(v) => v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(":"),
            Value::Blob { len, text, .. } => {
                if *len == 0 {
                    String::new()
                } else if *text {
                    format!("[текст, {len} байт]")
                } else {
                    format!("[двоичные данные, {len} байт]")
                }
            }
        }
    }
}

pub fn format_date(d: &[u16; 6]) -> String {
    if d[0] <= 1 && d[1] <= 1 && d[2] <= 1 && d[3..].iter().all(|&x| x == 0) {
        return String::new(); // empty date 0001-01-01
    }
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", d[0], d[1], d[2], d[3], d[4], d[5])
}

pub fn hex(b: &[u8]) -> String {
    const H: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(b.len() * 2);
    for &x in b {
        s.push(H[(x >> 4) as usize] as char);
        s.push(H[(x & 15) as usize] as char);
    }
    s
}

/// The 16 stored bytes of a reference from its 1C UUID (`ref_uuid` reversed) or from 32 hex digits as stored.
pub fn parse_ref(s: &str) -> Option<[u8; 16]> {
    let h: String = s.chars().filter(|c| *c != '-').collect();
    if h.len() != 32 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let b: Vec<u8> = (0..16).map(|i| u8::from_str_radix(&h[i * 2..i * 2 + 2], 16).unwrap()).collect();
    if !s.contains('-') {
        return b.try_into().ok();
    }
    // UUID order: 12-15, 10-11, 8-9, 0-1, 2-7
    let mut r = [0u8; 16];
    r[12..16].copy_from_slice(&b[0..4]);
    r[10..12].copy_from_slice(&b[4..6]);
    r[8..10].copy_from_slice(&b[6..8]);
    r[0..2].copy_from_slice(&b[8..10]);
    r[2..8].copy_from_slice(&b[10..16]);
    Some(r)
}

/// 16-byte reference as the 1C UUID (`ЗначениеВСтрокуВнутр` order): bytes 12-15, 10-11, 8-9, 0-1, 2-7.
pub fn ref_uuid(b: &[u8]) -> Option<String> {
    if b.len() != 16 {
        return None;
    }
    Some(format!(
        "{}-{}-{}-{}-{}",
        hex(&b[12..16]),
        hex(&b[10..12]),
        hex(&b[8..10]),
        hex(&b[0..2]),
        hex(&b[2..8])
    ))
}

pub fn utf16(b: &[u8]) -> String {
    let u: Vec<u16> = b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    String::from_utf16_lossy(&u)
}

/// BCD: the first nibble is the sign (non-zero = positive), then `length` digits;
/// the last `precision` digits are the fraction. Digits are stored as-is (no complement).
pub fn bcd_number(b: &[u8], length: u32, precision: u32) -> String {
    let nib = |i: usize| -> u8 {
        let x = b.get(i / 2).copied().unwrap_or(0);
        if i.is_multiple_of(2) {
            x >> 4
        } else {
            x & 15
        }
    };
    let neg = nib(0) == 0;
    let l = length as usize;
    let p = (precision as usize).min(l);
    let digits: String = (1..=l).map(|i| char::from(b'0' + nib(i).min(9))).collect();
    let (int, frac) = digits.split_at(l - p);
    let int = int.trim_start_matches('0');
    let int = if int.is_empty() { "0" } else { int };
    let frac = frac.trim_end_matches('0');
    let mut s = String::new();
    let zero = int == "0" && frac.is_empty();
    if neg && !zero {
        s.push('-');
    }
    s.push_str(int);
    if !frac.is_empty() {
        s.push('.');
        s.push_str(frac);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numbers() {
        // N(10,2): 6 bytes, sign + 10 digits + pad. 1234.50 positive.
        assert_eq!(bcd_number(&[0x10, 0x00, 0x01, 0x23, 0x45, 0x00], 10, 2), "1234.5");
        assert_eq!(bcd_number(&[0x00, 0x00, 0x01, 0x23, 0x45, 0x00], 10, 2), "-1234.5");
        assert_eq!(bcd_number(&[0x10, 0, 0, 0, 0, 0], 10, 0), "0");
        assert_eq!(bcd_number(&[0x00, 0, 0, 0, 0, 0], 10, 0), "0");
        assert_eq!(bcd_number(&[0x10, 0x00, 0x00, 0x00, 0x00, 0x70], 10, 3), "0.007");
    }
    #[test]
    fn dates_and_refs() {
        assert_eq!(format_date(&[2026, 12, 10, 8, 5, 0]), "2026-12-10 08:05:00");
        assert_eq!(format_date(&[1, 1, 1, 0, 0, 0]), "");
        let b: Vec<u8> = (0u8..16).collect();
        assert_eq!(ref_uuid(&b).unwrap(), "0c0d0e0f-0a0b-0809-0001-020304050607");
    }
}
