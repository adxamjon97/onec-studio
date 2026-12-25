//! A Russian spelling dictionary for the Typo rule: the word forms of the morfologik speller dictionary of
//! LanguageTool (LGPL, from aot.ru; the same that BSL LS uses), lowercase, ё as е, in cp1251, sorted, front-coded
//! with a full word every 64 words, deflated: data/spell/ru-words.fc.z. Read on first use (~15 MB in memory).
use std::io::Read;
use std::sync::OnceLock;

struct Dict {
    data: Vec<u8>,
    /// The offset of every 64th word (written in full).
    blocks: Vec<u32>,
}

fn dict() -> &'static Dict {
    static D: OnceLock<Dict> = OnceLock::new();
    D.get_or_init(|| {
        let mut data = Vec::new();
        let _ = flate2::read::ZlibDecoder::new(&include_bytes!("../data/spell/ru-words.fc.z")[..]).read_to_end(&mut data);
        let mut blocks = Vec::new();
        let (mut i, mut n) = (0usize, 0usize);
        while i < data.len() {
            if n % 64 == 0 {
                blocks.push(i as u32);
            }
            match data[i + 1..].iter().position(|b| *b == b'\n') {
                Some(e) => i = i + 1 + e + 1,
                None => break,
            }
            n += 1;
        }
        Dict { data, blocks }
    })
}

/// A word in cp1251 (Cyrillic lowercase letters and `-`); None for other letters.
fn cp1251(word: &str) -> Option<Vec<u8>> {
    word.chars()
        .map(|c| match c {
            'а'..='я' => Some((c as u32 - 'а' as u32 + 0xE0) as u8),
            'ё' => Some(0xE5),
            '-' => Some(b'-'),
            _ => None,
        })
        .collect()
}

/// Is a lowercase Russian word (ё as е) in the dictionary?
pub fn known(word: &str) -> bool {
    let Some(w) = cp1251(word) else { return false };
    let d = dict();
    let full = |at: usize| -> &[u8] {
        let s = at + 1;
        let e = d.data[s..].iter().position(|b| *b == b'\n').map_or(d.data.len(), |p| s + p);
        &d.data[s..e]
    };
    // the last block whose first word is not after `w`
    let b = d.blocks.partition_point(|at| full(*at as usize) <= &w[..]);
    if b == 0 {
        return false;
    }
    let mut i = d.blocks[b - 1] as usize;
    let end = d.blocks.get(b).map_or(d.data.len(), |x| *x as usize);
    let mut cur: Vec<u8> = Vec::new();
    while i < end {
        let p = d.data[i] as usize;
        let s = i + 1;
        let e = d.data[s..].iter().position(|b| *b == b'\n').map_or(d.data.len(), |x| s + x);
        cur.truncate(p);
        cur.extend_from_slice(&d.data[s..e]);
        match cur.as_slice().cmp(&w[..]) {
            std::cmp::Ordering::Equal => return true,
            std::cmp::Ordering::Greater => return false,
            _ => {}
        }
        i = e + 1;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words() {
        for w in ["отмена", "варианты", "оплаты", "быть", "транзакции", "день", "недели", "а", "яблоко"] {
            assert!(known(w), "{w}");
        }
        for w in ["атмена", "варинаты", "ыть", "abc"] {
            assert!(!known(w), "{w}");
        }
    }
}
