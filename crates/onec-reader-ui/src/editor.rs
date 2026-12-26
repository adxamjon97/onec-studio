//! The editor of code: colours of the text by the settings, the window of its settings, and checking a module
//! with the BSL Language Server (a separate program: run once per check, its report read back).
use crate::i18n::tr;
use crate::kit;
use crate::settings::{Settings, DESIGNER_COLORS};
use crate::theme::{self, alpha, hex, Look, S2, S3};
use crate::{icons, App};
use eframe::egui::{self, text::LayoutJob, vec2, Color32, FontId, Id, Rect, Sense, TextFormat};

/// Colours of code.
#[derive(Clone, Copy, Hash, PartialEq)]
pub struct Palette {
    pub keyword: Color32,
    pub string: Color32,
    pub comment: Color32,
    pub number: Color32,
    pub directive: Color32,
    pub name: Color32,
    pub punct: Color32,
    /// Colours of brackets by depth; empty: brackets are punctuation.
    pub brackets: Option<[Color32; 3]>,
}

/// The colours of Rainbow Brackets in VS Code: on a dark page and on a light one.
const RAINBOW_DARK: [u32; 3] = [0xFFD700, 0xDA70D6, 0x179FFF];
const RAINBOW_LIGHT: [u32; 3] = [0x0431FA, 0x319331, 0x7B3814];

pub const SCHEMES: &[(&str, &str)] = &[
    ("reader", "Читатель"),
    ("designer", "Конфигуратор"),
    ("vivid", "Яркая"),
    ("custom", "Своя"),
];

/// Names of the colours that can be set, in the order of `Settings::code_colors`.
pub const COLOR_NAMES: [&str; 6] = [
    "Ключевые слова",
    "Строки",
    "Комментарии",
    "Числа",
    "Препроцессор и директивы",
    "Имена",
];

impl Palette {
    pub fn of(s: &Settings, l: &Look) -> Palette {
        let light = s.light;
        let brackets = if !s.code_rainbow {
            None
        } else if light {
            Some(RAINBOW_LIGHT.map(hex))
        } else {
            Some(RAINBOW_DARK.map(hex))
        };
        let base = Palette {
            keyword: l.accent,
            string: theme::mix(l.ok, l.text, 0.25),
            comment: l.text3,
            number: theme::mix(l.ok, l.text, 0.25),
            directive: theme::mix(l.warn, l.text, 0.2),
            name: l.text,
            punct: l.text2,
            brackets,
        };
        let six = |c: [u32; 6]| Palette {
            keyword: hex(c[0]),
            string: hex(c[1]),
            comment: hex(c[2]),
            number: hex(c[3]),
            directive: hex(c[4]),
            name: hex(c[5]),
            punct: l.text2,
            brackets,
        };
        let six = |c| Palette { brackets, ..six(c) };
        match s.code_scheme.as_str() {
            // the Designer: red words, blue names, green comments; on a dark page the same hues made lighter
            "designer" if light => six(DESIGNER_COLORS),
            "designer" => six([0xFF6B6B, 0xE6E6E6, 0x6BCB77, 0xE6E6E6, 0xE0A060, 0x8AB4FF]),
            "vivid" if light => six([0x7C3AED, 0x15803D, 0x94A3B8, 0xC2410C, 0xB45309, 0x0F172A]),
            "vivid" => six([0xC792EA, 0xC3E88D, 0x697098, 0xF78C6C, 0xFFCB6B, 0xEEFFFF]),
            "custom" => six(s.code_colors),
            _ => base,
        }
    }
}

/// Faint marks of blanks on a laid-out text: a dot for a space, an arrow for a tab.
pub fn whitespace(p: &egui::Painter, g: &egui::Galley, at: egui::Pos2, color: egui::Color32) {
    let clip = p.clip_rect();
    for row in &g.rows {
        let y = at.y + row.rect().center().y;
        if y < clip.top() - 20.0 || y > clip.bottom() + 20.0 {
            continue;
        }
        for gl in &row.glyphs {
            let x = at.x + gl.pos.x;
            match gl.chr {
                ' ' => {
                    p.circle_filled(egui::pos2(x + gl.advance_width / 2.0, y), 1.1, color);
                }
                '\t' => {
                    let w = gl.advance_width.max(6.0);
                    let (a, b) = (x + 2.0, x + w.min(18.0) - 2.0);
                    let s = egui::Stroke::new(1.0, color);
                    p.line_segment([egui::pos2(a, y), egui::pos2(b, y)], s);
                    p.line_segment([egui::pos2(b - 3.0, y - 3.0), egui::pos2(b, y)], s);
                    p.line_segment([egui::pos2(b - 3.0, y + 3.0), egui::pos2(b, y)], s);
                }
                _ => {}
            }
        }
    }
}

/// Colours of indent levels (indent-rainbow), drawn faint under the text.
pub const INDENT_RAINBOW: [egui::Color32; 4] = [
    egui::Color32::from_rgb(0xFF, 0xD7, 0x00),
    egui::Color32::from_rgb(0x4C, 0xC3, 0x8A),
    egui::Color32::from_rgb(0xDA, 0x70, 0xD6),
    egui::Color32::from_rgb(0x17, 0x9F, 0xFF),
];

/// The levels of the leading blanks of a line: (first column, columns), a tab or `tab` spaces making one level.
pub fn indent_levels(line: &str, tab: usize) -> Vec<(usize, usize)> {
    let tab = tab.max(1);
    let mut out = Vec::new();
    let mut col = 0;
    let mut spaces = 0;
    for c in line.chars() {
        match c {
            '\t' => {
                if spaces > 0 {
                    out.push((col - spaces, spaces));
                    spaces = 0;
                }
                out.push((col, tab));
                col += tab;
            }
            ' ' => {
                spaces += 1;
                col += 1;
                if spaces == tab {
                    out.push((col - tab, tab));
                    spaces = 0;
                }
            }
            _ => break,
        }
    }
    if spaces > 0 {
        out.push((col - spaces, spaces));
    }
    // a line of blanks only shows nothing
    if line.trim().is_empty() {
        out.clear();
    }
    out
}

/// Indent-rainbow over a galley the editor laid out: the leading blanks of each line in level colours.
pub fn indent_rainbow(
    p: &egui::Painter,
    g: &egui::Galley,
    at: egui::Pos2,
    tab: usize,
    strength: f32,
) {
    let clip = p.clip_rect();
    let mut new_line = true;
    for row in &g.rows {
        let starts = new_line;
        new_line = row.ends_with_newline;
        if !starts {
            continue;
        }
        let r = row.rect().translate(at.to_vec2());
        if r.bottom() < clip.top() || r.top() > clip.bottom() {
            continue;
        }
        let line: String = row.glyphs.iter().map(|gl| gl.chr).collect();
        let xs: Vec<f32> = row.glyphs.iter().map(|gl| at.x + gl.pos.x).collect();
        let end_x = |k: usize| {
            xs.get(k).copied().unwrap_or_else(|| {
                row.glyphs
                    .last()
                    .map_or(at.x, |gl| at.x + gl.pos.x + gl.advance_width)
            })
        };
        // columns to glyph indices: a tab is one glyph
        let mut idx = Vec::new();
        for (k, c) in line.chars().enumerate() {
            let w = if c == '\t' { tab.max(1) } else { 1 };
            for _ in 0..w {
                idx.push(k);
            }
        }
        for (n, (c0, w)) in indent_levels(&line, tab).into_iter().enumerate() {
            let (Some(&a), Some(&b)) = (idx.get(c0), idx.get(c0 + w - 1)) else {
                continue;
            };
            let rect = egui::Rect::from_x_y_ranges(xs[a]..=end_x(b + 1), r.y_range());
            p.rect_filled(rect, 0.0, INDENT_RAINBOW[n % 4].gamma_multiply(strength));
        }
    }
}

/// One line of code in colours, its brackets from `depth` on.
pub fn highlight_at(line: &str, p: &Palette, font: &FontId, depth: usize) -> LayoutJob {
    let mut job = LayoutJob::default();
    append_at(&mut job, line, p, font, &mut depth.clone());
    job
}

/// The depth of brackets at the start of each line, strings and comments left out.
pub fn bracket_depths(lines: &[String]) -> Vec<usize> {
    let mut out = Vec::with_capacity(lines.len());
    let mut depth = 0usize;
    for line in lines {
        out.push(depth);
        if line.trim_start().starts_with(['|', '#', '&']) {
            continue;
        }
        let mut in_str = false;
        let mut chars = line.chars().peekable();
        while let Some(c) = chars.next() {
            if in_str {
                if c == '"' {
                    in_str = false;
                }
                continue;
            }
            match c {
                '"' => in_str = true,
                '/' if chars.peek() == Some(&'/') => break,
                '(' | '[' => depth += 1,
                ')' | ']' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
    }
    out
}

/// A whole text of code in colours, lines one under the other, not wrapped.
pub fn colored(text: &str, p: &Palette, font: &FontId) -> LayoutJob {
    let mut job = LayoutJob::default();
    let mut depth = 0;
    for (k, line) in text.split('\n').enumerate() {
        if k > 0 {
            job.append("\n", 0.0, TextFormat { font_id: font.clone(), ..Default::default() });
        }
        append_at(&mut job, line, p, font, &mut depth);
    }
    job.wrap.max_width = f32::INFINITY;
    job
}

/// [`colored`], kept while the text, the colours and the font stay the same: an editor lays its text out in every
/// frame, and colouring a module of thousands of lines took ~10 ms each time (ST-24). The laying out itself is
/// kept by egui (by the hash of the job).
#[derive(Default)]
pub struct ColoredCache {
    key: u64,
    job: Option<std::sync::Arc<LayoutJob>>,
}

impl ColoredCache {
    pub fn get(&mut self, text: &str, p: &Palette, font: &FontId) -> std::sync::Arc<LayoutJob> {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (text, p, font).hash(&mut h);
        let key = h.finish();
        match &self.job {
            Some(j) if self.key == key => j.clone(),
            _ => {
                let j = std::sync::Arc::new(colored(text, p, font));
                self.key = key;
                self.job = Some(j.clone());
                j
            }
        }
    }
}

/// One line of code in colours.
#[cfg(test)]
fn highlight(line: &str, p: &Palette, font: &FontId) -> LayoutJob {
    highlight_at(line, p, font, 0)
}

/// One line of code in colours, its brackets coloured from `depth` on; `depth` is left as the line leaves it.
pub fn append_at(job: &mut LayoutJob, line: &str, p: &Palette, font: &FontId, depth: &mut usize) {
    let fmt = |c: Color32| TextFormat {
        font_id: font.clone(),
        color: c,
        ..Default::default()
    };
    let t = line.trim_start();
    if t.starts_with('#') || t.starts_with('&') {
        job.append(line, 0.0, fmt(p.directive));
        return;
    }
    let mut word = String::new();
    let flush = |job: &mut LayoutJob, word: &mut String| {
        if word.is_empty() {
            return;
        }
        let low = word.to_lowercase();
        let c = if crate::code::KEYWORDS.contains(&low.as_str()) {
            p.keyword
        } else if word.chars().all(|c| c.is_ascii_digit() || c == '.') {
            p.number
        } else {
            p.name
        };
        job.append(word, 0.0, fmt(c));
        word.clear();
    };
    let mut chars = line.char_indices().peekable();
    let mut in_str = false;
    let mut start = 0;
    while let Some((i, c)) = chars.next() {
        if in_str {
            if c == '"' {
                if chars.peek().is_some_and(|&(_, n)| n == '"') {
                    // a doubled quote stays inside the string
                    chars.next();
                    continue;
                }
                string_part(job, &line[start..i + 1], p, font);
                in_str = false;
            }
            continue;
        }
        if c == '/' && chars.peek().is_some_and(|&(_, n)| n == '/') {
            flush(job, &mut word);
            job.append(&line[i..], 0.0, fmt(p.comment));
            return;
        }
        if c == '"' || (c == '|' && line[..i].trim().is_empty()) {
            flush(job, &mut word);
            if c == '|' {
                // a continued multi-line string
                string_part(job, &line[i..], p, font);
                return;
            }
            in_str = true;
            start = i;
            continue;
        }
        if c.is_alphanumeric() || c == '_' {
            word.push(c);
        } else {
            flush(job, &mut word);
            let col = match c {
                '(' | '[' if p.brackets.is_some() => {
                    let col = p.brackets.unwrap()[*depth % 3];
                    *depth += 1;
                    col
                }
                ')' | ']' if p.brackets.is_some() => {
                    *depth = depth.saturating_sub(1);
                    p.brackets.unwrap()[*depth % 3]
                }
                _ => p.punct,
            };
            job.append(&c.to_string(), 0.0, fmt(col));
        }
    }
    flush(job, &mut word);
    if in_str {
        string_part(job, &line[start..], p, font);
    }
}

/// Words of the query language; in a string they count only written in capitals, as queries are written.
const QUERY_WORDS: &[&str] = &[
    "ВЫБРАТЬ",
    "РАЗРЕШЕННЫЕ",
    "РАЗЛИЧНЫЕ",
    "ПЕРВЫЕ",
    "КАК",
    "ИЗ",
    "ГДЕ",
    "И",
    "ИЛИ",
    "НЕ",
    "В",
    "ИЕРАРХИИ",
    "ЕСТЬ",
    "NULL",
    "ПОМЕСТИТЬ",
    "ИНДЕКСИРОВАТЬ",
    "ПО",
    "СГРУППИРОВАТЬ",
    "УПОРЯДОЧИТЬ",
    "ИМЕЮЩИЕ",
    "ОБЪЕДИНИТЬ",
    "ВСЕ",
    "ЛЕВОЕ",
    "ПРАВОЕ",
    "ПОЛНОЕ",
    "ВНУТРЕННЕЕ",
    "СОЕДИНЕНИЕ",
    "ВЫБОР",
    "КОГДА",
    "ТОГДА",
    "ИНАЧЕ",
    "КОНЕЦ",
    "МЕЖДУ",
    "ПОДОБНО",
    "СПЕЦСИМВОЛ",
    "УБЫВ",
    "ВОЗР",
    "ИТОГИ",
    "ОБЩИЕ",
    "ДЛЯ",
    "ИЗМЕНЕНИЯ",
    "УНИЧТОЖИТЬ",
    "ИСТИНА",
    "ЛОЖЬ",
    "НЕОПРЕДЕЛЕНО",
    "ЗНАЧЕНИЕ",
    "ТИП",
    "ССЫЛКА",
    "ВЫРАЗИТЬ",
    "ЕСТЬNULL",
    "СУММА",
    "КОЛИЧЕСТВО",
    "МАКСИМУМ",
    "МИНИМУМ",
    "СРЕДНЕЕ",
    "ПОДСТРОКА",
    "ДАТАВРЕМЯ",
    "НАЧАЛОПЕРИОДА",
    "КОНЕЦПЕРИОДА",
    "ДОБАВИТЬКДАТЕ",
    "РАЗНОСТЬДАТ",
    "ГОД",
    "КВАРТАЛ",
    "МЕСЯЦ",
    "ДЕНЬ",
    "ПРЕДСТАВЛЕНИЕ",
    "ПРЕДСТАВЛЕНИЕССЫЛКИ",
    "АВТОНОМЕРЗАПИСИ",
    "ЧИСЛО",
    "СТРОКА",
    "ДАТА",
    "БУЛЕВО",
    "ПУСТАЯТАБЛИЦА",
    "ЕСТЬNULL",
    "SELECT",
    "ALLOWED",
    "DISTINCT",
    "TOP",
    "AS",
    "FROM",
    "WHERE",
    "AND",
    "OR",
    "NOT",
    "IN",
    "HIERARCHY",
    "IS",
    "INTO",
    "INDEX",
    "BY",
    "GROUP",
    "ORDER",
    "HAVING",
    "UNION",
    "ALL",
    "LEFT",
    "RIGHT",
    "FULL",
    "INNER",
    "JOIN",
    "ON",
    "CASE",
    "WHEN",
    "THEN",
    "ELSE",
    "END",
    "BETWEEN",
    "LIKE",
    "DESC",
    "ASC",
    "TOTALS",
    "FOR",
    "UPDATE",
    "DROP",
    "TRUE",
    "FALSE",
    "UNDEFINED",
    "VALUE",
    "TYPE",
    "REFS",
    "CAST",
    "ISNULL",
    "SUM",
    "COUNT",
    "MAX",
    "MIN",
    "AVG",
    "SUBSTRING",
    "DATETIME",
];

/// A piece of a string: plain text in the colour of strings, a query in the colours of its words.
fn string_part(job: &mut LayoutJob, text: &str, p: &Palette, font: &FontId) {
    let fmt = |c: Color32| TextFormat {
        font_id: font.clone(),
        color: c,
        ..Default::default()
    };
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    // a query: a word of the query language in capitals, or a parameter `&Имя`
    let cs: Vec<char> = text.chars().collect();
    // a line of a string that goes on (`|…`) with a field `Таблица.Поле`: also a query
    let field = text.trim_start().starts_with('|')
        && cs
            .windows(3)
            .any(|w| is_word(w[0]) && w[1] == '.' && w[2].is_alphabetic());
    let query = field
        || text
            .split(|c: char| !is_word(c) && c != '&')
            .any(|w| QUERY_WORDS.contains(&w) || (w.starts_with('&') && w.len() > 1));
    if !query {
        job.append(text, 0.0, fmt(p.string));
        return;
    }
    let mut word = String::new();
    let mut param = false;
    let flush = |job: &mut LayoutJob, word: &mut String, param: &mut bool| {
        if word.is_empty() {
            return;
        }
        let c = if *param {
            p.directive
        } else if QUERY_WORDS.contains(&word.as_str()) {
            p.keyword
        } else if word.chars().all(|c| c.is_ascii_digit()) {
            p.number
        } else {
            p.name
        };
        job.append(word, 0.0, fmt(c));
        word.clear();
        *param = false;
    };
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if c == '/' && chars.peek().is_some_and(|&(_, n)| n == '/') {
            flush(job, &mut word, &mut param);
            job.append(&text[i..], 0.0, fmt(p.comment));
            return;
        }
        if is_word(c) {
            word.push(c);
        } else if c == '&' {
            flush(job, &mut word, &mut param);
            word.push(c);
            param = true;
        } else {
            flush(job, &mut word, &mut param);
            let col = if c == '"' || c == '|' {
                p.string
            } else {
                p.punct
            };
            job.append(&c.to_string(), 0.0, fmt(col));
        }
    }
    flush(job, &mut word, &mut param);
}

/// How bad a remark of the check is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    Warning,
    Info,
    Hint,
}

impl Severity {
    pub fn word(self) -> &'static str {
        match self {
            Severity::Error => "ошибка",
            Severity::Warning => "предупреждение",
            Severity::Info => "замечание",
            Severity::Hint => "совет",
        }
    }
    pub fn color(self, l: &Look) -> Color32 {
        match self {
            Severity::Error => l.bad,
            Severity::Warning => l.warn,
            Severity::Info => l.accent,
            Severity::Hint => l.text3,
        }
    }
}

/// A remark of the check on a place of the text (lines and characters from 0).
#[derive(Debug, Clone, PartialEq)]
pub struct Diag {
    pub line: usize,
    pub col: usize,
    pub end_line: usize,
    pub end_col: usize,
    pub severity: Severity,
    pub code: String,
    pub message: String,
}

/// Remarks the Reader can fix by itself: the change is one and the same whatever the code around.
pub const FIXABLE: &[&str] = &[
    "CanonicalSpellingKeywords",
    "SpaceAtStartComment",
    "SemicolonPresence",
    "MissingSpace",
    "ConsecutiveEmptyLines",
    "EmptyStatement",
];

/// Keywords as the Designer writes them.
const CANONICAL: &[&str] = &[
    "Процедура",
    "Функция",
    "КонецПроцедуры",
    "КонецФункции",
    "Если",
    "Тогда",
    "Иначе",
    "ИначеЕсли",
    "КонецЕсли",
    "Для",
    "Каждого",
    "Из",
    "По",
    "Цикл",
    "КонецЦикла",
    "Пока",
    "Возврат",
    "Экспорт",
    "Знач",
    "Перем",
    "Новый",
    "Попытка",
    "Исключение",
    "КонецПопытки",
    "ВызватьИсключение",
    "И",
    "Или",
    "Не",
    "Истина",
    "Ложь",
    "Неопределено",
    "Продолжить",
    "Прервать",
    "Выполнить",
    "Перейти",
    "Асинх",
    "Ждать",
    "ДобавитьОбработчик",
    "УдалитьОбработчик",
    "Область",
    "КонецОбласти",
    "NULL",
    "Procedure",
    "Function",
    "EndProcedure",
    "EndFunction",
    "If",
    "Then",
    "Else",
    "ElsIf",
    "EndIf",
    "For",
    "Each",
    "In",
    "To",
    "Do",
    "EndDo",
    "While",
    "Return",
    "Export",
    "Val",
    "Var",
    "New",
    "Try",
    "Except",
    "EndTry",
    "Raise",
    "And",
    "Or",
    "Not",
    "True",
    "False",
    "Undefined",
    "Continue",
    "Break",
    "Execute",
];

/// Chars of a line from `a` to `b` (char positions).
fn slice(line: &str, a: usize, b: usize) -> String {
    line.chars().skip(a).take(b.saturating_sub(a)).collect()
}

/// The line with chars `a..b` replaced by `with`.
fn splice(line: &str, a: usize, b: usize, with: &str) -> String {
    let head: String = line.chars().take(a).collect();
    let tail: String = line.chars().skip(b).collect();
    format!("{head}{with}{tail}")
}

/// Fixes one remark in the text; false when this one is not fixed here or the text has changed under it.
pub fn fix(lines: &mut Vec<String>, d: &Diag) -> bool {
    let Some(line) = lines.get(d.line).cloned() else {
        return false;
    };
    let n = line.chars().count();
    let end = if d.end_line == d.line {
        d.end_col.min(n)
    } else {
        n
    };
    let col = d.col.min(n);
    let new = match d.code.as_str() {
        "CanonicalSpellingKeywords" => {
            let w = slice(&line, col, end);
            match CANONICAL
                .iter()
                .find(|c| c.to_lowercase() == w.to_lowercase())
            {
                Some(c) if *c != w => splice(&line, col, end, c),
                _ => return false,
            }
        }
        "SpaceAtStartComment" => {
            // `//текст` → `// текст`
            let at = line.find("//").map(|b| line[..b].chars().count());
            match at {
                Some(a) if a >= col.saturating_sub(1) => {
                    let after = slice(&line, a + 2, n);
                    if after.starts_with([' ', '/']) || after.is_empty() {
                        return false;
                    }
                    splice(&line, a + 2, a + 2, " ")
                }
                _ => return false,
            }
        }
        "SemicolonPresence" => {
            let code = line.split("//").next().unwrap_or("").trim_end().to_string();
            if code.ends_with(';') {
                return false;
            }
            let rest = &line[code.len()..];
            format!("{code};{rest}")
        }
        "MissingSpace" => {
            // spaces around the sign the remark points at
            let chars: Vec<char> = line.chars().collect();
            let mut out = String::new();
            for (k, c) in chars.iter().enumerate() {
                if k == col && k > 0 && !chars[k - 1].is_whitespace() && *c != ',' && *c != ';' {
                    out.push(' ');
                }
                out.push(*c);
                if k + 1 == end && chars.get(k + 1).is_some_and(|x| !x.is_whitespace()) {
                    out.push(' ');
                }
            }
            if out == line {
                return false;
            }
            out
        }
        "EmptyStatement" => {
            let t = slice(&line, col, end);
            if t.trim() != ";" {
                return false;
            }
            splice(&line, col, end, "")
        }
        "ConsecutiveEmptyLines" => {
            // keep one empty line of the run
            let mut k = d.line;
            let mut gone = 0;
            while k + 1 < lines.len()
                && lines[k].trim().is_empty()
                && lines[k + 1].trim().is_empty()
            {
                lines.remove(k + 1);
                gone += 1;
            }
            if gone == 0
                && d.line > 0
                && lines[d.line - 1].trim().is_empty()
                && line.trim().is_empty()
            {
                lines.remove(d.line);
                k = 1;
            }
            return gone > 0 || k == 1;
        }
        _ => return false,
    };
    lines[d.line] = new;
    true
}

/// studio: a path of a module as in a dump to XML, made from its place in the configuration, so the rules
/// that are only for some kinds of modules (form, command, common…) know what this one is.
pub fn module_path(class: &str, object: &str, kind: &str) -> String {
    let folder = match class {
        "ОбщиеМодули" => "CommonModules",
        "ОбщиеФормы" => "CommonForms",
        "ОбщиеКоманды" => "CommonCommands",
        "HTTPСервисы" => "HTTPServices",
        "WebСервисы" => "WebServices",
        "Справочники" => "Catalogs",
        "Документы" => "Documents",
        "ЖурналыДокументов" => "DocumentJournals",
        "Отчеты" => "Reports",
        "Обработки" => "DataProcessors",
        "Перечисления" => "Enums",
        "Константы" => "Constants",
        "ПланыВидовХарактеристик" => "ChartsOfCharacteristicTypes",
        "ПланыСчетов" => "ChartsOfAccounts",
        "ПланыВидовРасчета" => "ChartsOfCalculationTypes",
        "РегистрыСведений" => "InformationRegisters",
        "РегистрыНакопления" => "AccumulationRegisters",
        "РегистрыБухгалтерии" => "AccountingRegisters",
        "РегистрыРасчета" => "CalculationRegisters",
        "БизнесПроцессы" => "BusinessProcesses",
        "Задачи" => "Tasks",
        "ПланыОбмена" => "ExchangePlans",
        "ХранилищаНастроек" => "SettingsStorages",
        _ => "",
    };
    if folder.is_empty() {
        // the configuration's own modules
        let file = match kind {
            k if k.contains("управляемого приложения") => "ManagedApplicationModule",
            k if k.contains("обычного приложения") => "OrdinaryApplicationModule",
            k if k.contains("сеанса") => "SessionModule",
            k if k.contains("внешнего соединения") => "ExternalConnectionModule",
            _ => return String::new(),
        };
        return format!("Ext/{file}.bsl");
    }
    let base = format!("{folder}/{object}");
    if folder == "CommonForms" {
        return format!("{base}/Ext/Form/Module.bsl");
    }
    if let Some(form) = kind.strip_prefix("Форма ") {
        return format!("{base}/Forms/{form}/Ext/Form/Module.bsl");
    }
    if let Some(cmd) = kind.strip_prefix("Команда ") {
        return format!("{base}/Commands/{cmd}/Ext/CommandModule.bsl");
    }
    let file = match kind {
        "Модуль объекта" => "ObjectModule",
        "Модуль менеджера" => "ManagerModule",
        "Модуль набора записей" => "RecordSetModule",
        "Модуль команды" => "CommandModule",
        "Модуль менеджера значения" => "ValueManagerModule",
        _ => "Module",
    };
    format!("{base}/Ext/{file}.bsl")
}

/// studio: checks the text of one module with our own rules (`edtconv check`, bsl-check: no Java, no
/// BSL Language Server); LineLength by the limit of the settings instead of 120.
pub fn analyze(path: &str, text: &str, max_line: usize) -> Vec<Diag> {
    let mut out: Vec<Diag> = onec_convert::api::check_module(path, text)
        .into_iter()
        .filter(|f| f.key != "LineLength")
        .map(|f| Diag {
            line: f.line,
            col: f.col,
            end_line: f.end_line,
            end_col: f.end_col,
            severity: match f.severity {
                "Error" => Severity::Error,
                "Warning" => Severity::Warning,
                "Information" => Severity::Info,
                _ => Severity::Hint,
            },
            code: f.key.to_string(),
            message: f.message,
        })
        .collect();
    if max_line > 0 {
        for (i, line) in text.split('\n').enumerate() {
            let n = line.trim_end().chars().count();
            if n > max_line {
                out.push(Diag {
                    line: i,
                    col: 0,
                    end_line: i,
                    end_col: n,
                    severity: Severity::Info,
                    code: "LineLength".into(),
                    message: format!("Длина строки {n} больше {max_line} символов"),
                });
            }
        }
    }
    out.sort_by_key(|d| (d.line, d.col, d.severity));
    out
}

const SAMPLE: &str = "#Область ПрограммныйИнтерфейс\n\n// Сумма строк документа\n&НаСервере\nФункция Сумма(Документ) Экспорт\n\tИтог = 0;\n\tДля Каждого Строка Из Документ.Товары Цикл\n\t\tИтог = Итог + Строка.Сумма * 1.12;\n\tКонецЦикла;\n\tСообщить(\"Итого: \" + Итог);\n\tВозврат Итог;\nКонецФункции\n\n#КонецОбласти";

impl App {
    /// studio: the settings of the editor of code without their window: 1Studio shows them on its page of
    /// settings.
    pub fn editor_settings_body(&mut self, ui: &mut egui::Ui, w: f32) {
        let l = self.look.clone();
        let s = &mut self.settings;
        let row = |ui: &mut egui::Ui, title: &str, add: &mut dyn FnMut(&mut egui::Ui)| {
            ui.horizontal(|ui| {
                let (t, _) = ui.allocate_exact_size(vec2(170.0, 28.0), Sense::hover());
                kit::line(
                    ui.painter(),
                    t.left(),
                    t.center().y,
                    title,
                    kit::sans(theme::T_SMALL),
                    l.text2,
                    164.0,
                );
                add(ui);
            });
        };
        row(ui, tr("Размер шрифта"), &mut |ui| {
            // the kit's slider (filled up to the knob, as the theme draws it); egui's own had no fill and,
            // squeezed by the row, kept its knob at the left edge (ST-23)
            let mut f = ((s.code_font - 10.0) / 10.0).clamp(0.0, 1.0);
            if kit::skin(&l).slider(ui, &mut f, 220.0).changed() {
                s.code_font = (10.0 + f * 10.0).round();
            }
            ui.label(egui::RichText::new(format!("{:.0} pt", s.code_font)).color(l.text2));
        });
        row(ui, tr("Ширина табуляции"), &mut |ui| {
            kit::segmented(
                ui,
                Id::NULL.with("tab-width"),
                &mut s.code_tab,
                &[(2, "2"), (4, "4"), (8, "8")],
            );
        });
        row(ui, tr("Пробелы"), &mut |ui| {
            ui.checkbox(&mut s.code_ws, tr("Показывать пробелы точками и табуляцию стрелками"));
        });
        row(ui, tr("Длина строки"), &mut |ui| {
            kit::segmented(
                ui,
                Id::NULL.with("max-line"),
                &mut s.code_max_line,
                &[(80, "80"), (100, "100"), (120, "120"), (150, "150")],
            );
        });
        row(ui, tr("Выравнивание"), &mut |ui| {
            ui.vertical(|ui| {
                ui.checkbox(&mut s.fmt_spaces, tr("Табуляцию заменять пробелами (по ширине табуляции)"));
                ui.checkbox(&mut s.fmt_blocks, tr("Без пустых строк в начале и в конце блока"));
                ui.checkbox(&mut s.fmt_queries, tr("Запросы: Текст = \" / |ВЫБРАТЬ … / |\";"));
                ui.checkbox(&mut s.fmt_comma, tr("Пробел после запятой"));
            });
        });
        row(ui, tr("Отступы"), &mut |ui| {
            ui.checkbox(&mut s.code_indent_rainbow, tr("Уровни отступа разными цветами (indent-rainbow)"));
        });
        row(ui, tr("Скобки"), &mut |ui| {
            ui.checkbox(&mut s.code_rainbow, tr("Парные скобки разными цветами (Rainbow Brackets)"));
        });
        row(ui, tr("Цвета"), &mut |ui| {
            let mut cur: &str = SCHEMES
                .iter()
                .find(|x| x.0 == s.code_scheme)
                .map_or("reader", |x| x.0);
            let names: Vec<(&str, &str)> = SCHEMES.iter().map(|&(k, n)| (k, tr(n))).collect();
            kit::segmented(ui, Id::NULL.with("code-scheme"), &mut cur, &names);
            if cur != s.code_scheme {
                s.code_scheme = cur.to_string();
            }
        });
        if s.code_scheme == "custom" {
            for (k, name) in COLOR_NAMES.iter().enumerate() {
                row(ui, tr(name), &mut |ui| {
                    let mut c = hex(s.code_colors[k]);
                    if egui::color_picker::color_edit_button_srgba(
                        ui,
                        &mut c,
                        egui::color_picker::Alpha::Opaque,
                    )
                    .changed()
                    {
                        s.code_colors[k] =
                            (c.r() as u32) << 16 | (c.g() as u32) << 8 | c.b() as u32;
                    }
                });
            }
        }
        ui.add_space(S2);
        // how the code looks with these settings
        let p = Palette::of(s, &l);
        let font = kit::mono(s.code_font);
        let tab = " ".repeat(s.code_tab as usize);
        let mut job = LayoutJob::default();
        let mut depth = 0;
        for (k, line) in SAMPLE.lines().enumerate() {
            if k > 0 {
                job.append("\n", 0.0, TextFormat { font_id: font.clone(), ..Default::default() });
            }
            append_at(&mut job, &line.replace('\t', &tab), &p, &font, &mut depth);
        }
        let g = ui.fonts_mut(|f| f.layout_job(job));
        let (rect, _) = ui.allocate_exact_size(vec2(w, g.size().y + 24.0), Sense::hover());
        ui.painter().rect_filled(rect, 8.0, alpha(l.bg, 0.5));
        ui.painter().galley(rect.min + vec2(12.0, 12.0), g, l.text);
        ui.add_space(S3);
        ui.label(
            egui::RichText::new(tr("Проверка кода — свои правила (edtconv check, без Java)"))
                .font(kit::medium(theme::T_SMALL))
                .color(l.text),
        );
        ui.checkbox(&mut s.bsl_auto, tr("Проверять модуль сразу при открытии"));
    }

    /// The window of the settings of the editor of code.
    pub fn editor_settings(&mut self, ctx: &egui::Context) {
        if !self.code.settings_open {
            return;
        }
        // studio: in 1Studio the settings of the editor are on its page of settings
        if self.embedded {
            self.code.settings_open = false;
            self.want_settings = true;
            return;
        }
        let l = self.look.clone();
        let id = Id::NULL.with("editor-settings");
        let last: Option<Rect> = ctx.data(|d| d.get_temp(id.with("rect")));
        let fx = self.fx.clone();
        let screen = ctx.content_rect();
        let w = 620.0f32.min(screen.width() - 60.0);
        let r = egui::Modal::new(id)
            .backdrop_color(alpha(l.bg, 0.6))
            .frame(egui::Frame::NONE.inner_margin(22))
            .show(ctx, |ui| {
                if let Some(rect) = last {
                    kit::float_surface(ui.painter(), &fx, rect, l.r_card(), 1.0);
                }
                ui.set_width(w);
                let mut close = false;
                ui.horizontal(|ui| {
                    let (dot, _) = ui.allocate_exact_size(vec2(22.0, 26.0), Sense::hover());
                    kit::icon(ui.painter(), dot.center(), icons::SETTINGS_2, 18.0, l.accent);
                    ui.label(
                        egui::RichText::new(tr("Редактор кода"))
                            .font(kit::medium(theme::T_TITLE))
                            .color(l.text),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if kit::icon_btn(icons::X, "Закрыть").show(ui).clicked() {
                            close = true;
                        }
                    });
                });
                ui.add_space(S3);
                self.editor_settings_body(ui, w);
                let s = &mut self.settings;
                ui.add_space(S3);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if kit::btn(tr("Готово")).solid().show(ui).clicked() {
                        close = true;
                    }
                    if kit::btn(tr("Сбросить")).show(ui).clicked() {
                        let d = Settings::default();
                        s.code_font = d.code_font;
                        s.code_tab = d.code_tab;
                        s.code_scheme = d.code_scheme;
                        s.code_colors = d.code_colors;
                    }
                });
                close
            });
        if last != Some(r.response.rect) {
            ctx.data_mut(|d| d.insert_temp(id.with("rect"), r.response.rect));
            ctx.request_repaint();
        }
        if r.inner || r.should_close() {
            self.code.settings_open = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colored_text_kept_while_the_same() {
        let c = Color32::GRAY;
        let p = Palette { keyword: Color32::RED, string: c, comment: c, number: c, directive: c, name: c, punct: c, brackets: None };
        let font = FontId::monospace(13.0);
        let mut cache = ColoredCache::default();
        let a = cache.get("Если А Тогда\n\tБ = 1;\nКонецЕсли;", &p, &font);
        assert_eq!(a.text, "Если А Тогда\n\tБ = 1;\nКонецЕсли;");
        assert_eq!(*a, colored(&a.text, &p, &font));
        assert!(std::sync::Arc::ptr_eq(&a, &cache.get(&a.text, &p, &font)), "the same text: from the cache");
        assert!(!std::sync::Arc::ptr_eq(&a, &cache.get("Если А Тогда", &p, &font)), "another text");
        let other = Palette { keyword: Color32::BLUE, ..p };
        let b = cache.get("Если А Тогда", &other, &font);
        assert_eq!(b.sections[0].format.color, Color32::BLUE, "other colours: coloured again");
    }

    #[test]
    fn colours_queries_inside_strings() {
        let p = Palette {
            keyword: Color32::RED,
            string: Color32::GREEN,
            comment: Color32::GRAY,
            number: Color32::YELLOW,
            directive: Color32::BLUE,
            name: Color32::WHITE,
            punct: Color32::BLACK,
            brackets: Some([
                Color32::from_rgb(1, 1, 1),
                Color32::from_rgb(2, 2, 2),
                Color32::from_rgb(3, 3, 3),
            ]),
        };
        let font = FontId::monospace(12.0);
        let colour_of = |line: &str, word: &str| {
            let job = highlight(line, &p, &font);
            let at = job.text.find(word).unwrap();
            job.sections
                .iter()
                .find(|s| s.byte_range.start.0 <= at && at < s.byte_range.end.0)
                .unwrap()
                .format
                .color
        };
        let q = "\t|ГДЕ Т.Поле = &Склад";
        assert_eq!(colour_of(q, "ГДЕ"), Color32::RED);
        assert_eq!(colour_of(q, "Поле"), Color32::WHITE);
        assert_eq!(colour_of(q, "Склад"), Color32::BLUE);
        // a plain message stays one colour
        let m = "Сообщить(\"Где товар?\");";
        assert_eq!(colour_of(m, "Где"), Color32::GREEN);
        assert_eq!(colour_of("Т = \"ВЫБРАТЬ Т.А ИЗ Т\";", "ИЗ"), Color32::RED);
        assert_eq!(
            colour_of("\t|\tВалюты.Наименование", "Валюты"),
            Color32::WHITE
        );
    }

    #[test]
    fn levels_of_indent() {
        assert_eq!(indent_levels("\t\tА", 4), vec![(0, 4), (4, 4)]);
        assert_eq!(indent_levels("      А", 4), vec![(0, 4), (4, 2)]);
        assert_eq!(indent_levels("  \tА", 2), vec![(0, 2), (2, 2)]);
        assert!(indent_levels("    ", 4).is_empty());
    }

    #[test]
    fn fixes_simple_remarks() {
        let d = |code: &str, line, col, end_col| Diag {
            line,
            col,
            end_line: line,
            end_col,
            severity: Severity::Info,
            code: code.into(),
            message: String::new(),
        };
        let mut v: Vec<String> = vec![
            "\tконецесли;".into(),
            "//текст".into(),
            "А = 1".into(),
            "Б=2;;".into(),
            "".into(),
            "".into(),
            "".into(),
            "В = 3;".into(),
        ];
        assert!(fix(&mut v, &d("CanonicalSpellingKeywords", 0, 1, 10)));
        assert_eq!(v[0], "\tКонецЕсли;");
        assert!(fix(&mut v, &d("SpaceAtStartComment", 1, 0, 7)));
        assert_eq!(v[1], "// текст");
        assert!(fix(&mut v, &d("SemicolonPresence", 2, 4, 5)));
        assert_eq!(v[2], "А = 1;");
        assert!(fix(&mut v, &d("MissingSpace", 3, 1, 2)));
        assert_eq!(v[3], "Б = 2;;");
        assert!(fix(&mut v, &d("EmptyStatement", 3, 6, 7)));
        assert_eq!(v[3], "Б = 2;");
        assert!(fix(&mut v, &d("ConsecutiveEmptyLines", 4, 0, 0)));
        assert_eq!(v.len(), 6);
        assert!(!fix(&mut v, &d("LineLength", 0, 0, 1)));
    }

    #[test]
    fn checks_with_our_own_rules() {
        // no BSL Language Server: our rules, in this process
        let text = "Процедура А()\n\tб=1\nконецпроцедуры\n\n\n\nПроцедура Б()\nКонецПроцедуры // ".to_string()
            + &"x".repeat(150);
        let d = analyze("", &text, 120);
        let has = |k: &str, line: usize| d.iter().any(|x| x.code == k && x.line == line);
        assert!(has("MissingSpace", 1), "{d:#?}");
        assert!(has("CanonicalSpellingKeywords", 2), "{d:#?}");
        assert!(has("LineLength", 7));
        // the limit of the settings, not 120
        assert!(!analyze("", &text, 200).iter().any(|x| x.code == "LineLength"));
        // and the fixes of the Reader understand them
        let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
        let c = d.iter().find(|x| x.code == "CanonicalSpellingKeywords").unwrap();
        assert!(fix(&mut lines, c));
        assert_eq!(lines[2], "КонецПроцедуры");
        // the kind of the module decides some rules: no «export methods in a command module» in a common one
        let common = module_path("ОбщиеМодули", "БотКлиент", "Модуль");
        assert_eq!(common, "CommonModules/БотКлиент/Ext/Module.bsl");
        let exp = "Процедура А() Экспорт\nКонецПроцедуры\n";
        assert!(!analyze(&common, exp, 120).iter().any(|x| x.code == "CommandModuleExportMethods"));
        let cmd = module_path("Справочники", "Валюты", "Команда Подбор");
        assert_eq!(cmd, "Catalogs/Валюты/Commands/Подбор/Ext/CommandModule.bsl");
        assert!(analyze(&cmd, exp, 120).iter().any(|x| x.code == "CommandModuleExportMethods"));
        assert_eq!(module_path("Документы", "Заказ", "Форма ФормаДокумента"), "Documents/Заказ/Forms/ФормаДокумента/Ext/Form/Module.bsl");
        assert_eq!(module_path("Конфигурация", "", "Модуль сеанса"), "Ext/SessionModule.bsl");
    }
}

#[cfg(test)]
mod lang_tests {
    use super::*;
    use crate::i18n::{tr_in, Lang};

    #[test]
    fn names_of_schemes_and_colours_are_translated() {
        for n in SCHEMES.iter().map(|x| x.1).chain(COLOR_NAMES) {
            assert_ne!(tr_in(Lang::En, n), n, "no English for {n}");
            assert_ne!(tr_in(Lang::Uz, n), n, "no Uzbek for {n}");
        }
    }
}
