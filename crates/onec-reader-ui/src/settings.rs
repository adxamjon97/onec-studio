//! What the window remembers between runs: look, layout, recent files. A small text file in the user's config folder.
use std::path::PathBuf;

const RECENT_MAX: usize = 6;

static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// studio: keep the settings in this folder (once, before the first load).
pub fn set_dir(dir: PathBuf) {
    let _ = DIR.set(dir);
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// Id of a style of the UI catalog (`ui_kit::styles::by_id`).
    pub style: String,
    pub light: bool,
    /// The minimal pass of the catalog over the style: flat, calm, no motion.
    pub minimal: bool,
    /// Slow motion of the background.
    pub motion: bool,
    pub sidebar: f32,
    /// Names from the configuration (Справочник.Номенклатура) instead of names of tables in the file.
    pub names: bool,
    pub hide_empty: bool,
    /// The frame of the operating system instead of our own; takes effect on the next start.
    pub system_frame: bool,
    pub recent: Vec<PathBuf>,
    /// The editor of code: size of its font, spaces in a tab, colours.
    pub code_font: f32,
    pub code_tab: u8,
    /// «reader», «designer» (as in the Designer of 1C), «vivid» or «custom».
    pub code_scheme: String,
    /// Own colours (scheme «custom»): keyword, string, comment, number, preprocessor, name.
    pub code_colors: [u32; 6],
    /// The BSL Language Server to check code with; empty: looked for where VS Code keeps it.
    pub bsl_ls: String,
    /// Check a module with it as soon as it is opened.
    pub bsl_auto: bool,
    /// Spaces as faint dots and tabs as arrows, as EDT shows them.
    pub code_ws: bool,
    /// Pairs of brackets in colours by depth, as Rainbow Brackets does in VS Code.
    pub code_rainbow: bool,
    /// Indent levels in faint colours (indent-rainbow).
    pub code_indent_rainbow: bool,
    /// Rules of «Выровнять»: spaces instead of tabs (as wide as `code_tab`), no empty lines at the edges of
    /// blocks, queries as `Текст = "` / `|ВЫБРАТЬ` / `|";`, a space after a comma.
    pub fmt_spaces: bool,
    pub fmt_blocks: bool,
    pub fmt_queries: bool,
    pub fmt_comma: bool,
    /// The longest line: a rule in the text and the limit of the check.
    pub code_max_line: u16,
}

/// Own colours to start from: those of the Designer.
pub const DESIGNER_COLORS: [u32; 6] = [0xFF0000, 0x000000, 0x008000, 0x000000, 0x963200, 0x0000FF];

impl Default for Settings {
    fn default() -> Self {
        Settings {
            style: "liquid_glass".into(),
            light: false,
            minimal: true,
            motion: true,
            sidebar: 288.0,
            names: true,
            hide_empty: false,
            system_frame: false,
            recent: Vec::new(),
            code_font: 12.0,
            code_tab: 4,
            code_scheme: "reader".into(),
            code_colors: DESIGNER_COLORS,
            bsl_ls: String::new(),
            bsl_auto: false,
            code_ws: true,
            code_rainbow: true,
            code_indent_rainbow: true,
            fmt_spaces: true,
            fmt_blocks: true,
            fmt_queries: true,
            fmt_comma: true,
            code_max_line: 120,
        }
    }
}

impl Settings {
    /// The rules of «Выровнять».
    pub fn fmt_rules(&self) -> onec_1cd::format::Rules {
        onec_1cd::format::Rules {
            spaces: if self.fmt_spaces {
                self.code_tab.max(1) as usize
            } else {
                0
            },
            trim_blocks: self.fmt_blocks,
            queries: self.fmt_queries,
            comma_space: self.fmt_comma,
        }
    }

    /// `READER_CONFIG` (a folder) overrides the place; tests and screenshots use it to leave the real settings alone.
    /// studio: the host sets its own folder with [`set_dir`]; the settings of 1C_Reader are read from there once.
    fn file() -> Option<PathBuf> {
        if let Some(d) = DIR.get() {
            return Some(d.join("settings.txt"));
        }
        Self::reader_file()
    }

    /// Where 1C_Reader itself keeps them.
    fn reader_file() -> Option<PathBuf> {
        let dir = if let Some(d) = std::env::var_os("READER_CONFIG") {
            PathBuf::from(d)
        } else if cfg!(windows) {
            PathBuf::from(std::env::var_os("APPDATA")?).join("1C_Reader")
        } else if let Some(d) = std::env::var_os("XDG_CONFIG_HOME").filter(|d| !d.is_empty()) {
            PathBuf::from(d).join("1C_Reader")
        } else {
            PathBuf::from(std::env::var_os("HOME")?)
                .join(".config")
                .join("1C_Reader")
        };
        Some(dir.join("settings.txt"))
    }

    pub fn load() -> Settings {
        Self::file()
            .and_then(|f| std::fs::read_to_string(f).ok())
            // studio: first start: what 1C_Reader remembered (only read, its file is left as it is)
            .or_else(|| DIR.get().and(Self::reader_file()).and_then(|f| std::fs::read_to_string(f).ok()))
            .map(|s| Self::parse(&s))
            .unwrap_or_default()
    }

    /// Failing to save is not worth a message: the window just starts with defaults next time.
    pub fn save(&self) {
        if let Some(f) = Self::file() {
            if let Some(dir) = f.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(f, self.to_text());
        }
    }

    pub fn parse(text: &str) -> Settings {
        let mut s = Settings::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim();
            match key.trim() {
                "style" if !value.is_empty() => s.style = value.to_string(),
                "light" => s.light = value == "1",
                "minimal" => s.minimal = value == "1",
                "motion" => s.motion = value == "1",
                "sidebar" => {
                    s.sidebar = value
                        .parse()
                        .ok()
                        .filter(|w: &f32| w.is_finite())
                        .unwrap_or(s.sidebar)
                }
                "names" => s.names = value == "1",
                "hide_empty" => s.hide_empty = value == "1",
                "system_frame" => s.system_frame = value == "1",
                "code_font" => {
                    s.code_font = value
                        .parse()
                        .ok()
                        .filter(|v: &f32| (8.0..=28.0).contains(v))
                        .unwrap_or(s.code_font)
                }
                "code_tab" => {
                    s.code_tab = value
                        .parse()
                        .ok()
                        .filter(|v: &u8| (1..=8).contains(v))
                        .unwrap_or(s.code_tab)
                }
                "code_scheme" if !value.is_empty() => s.code_scheme = value.to_string(),
                "code_colors" => {
                    let v: Vec<u32> = value
                        .split(',')
                        .filter_map(|x| {
                            u32::from_str_radix(x.trim().trim_start_matches('#'), 16).ok()
                        })
                        .collect();
                    if let Ok(a) = <[u32; 6]>::try_from(v) {
                        s.code_colors = a;
                    }
                }
                "bsl_ls" => s.bsl_ls = value.to_string(),
                "bsl_auto" => s.bsl_auto = value == "1",
                "code_ws" => s.code_ws = value == "1",
                "code_rainbow" => s.code_rainbow = value == "1",
                "code_indent_rainbow" => s.code_indent_rainbow = value == "1",
                "fmt_spaces" => s.fmt_spaces = value == "1",
                "fmt_blocks" => s.fmt_blocks = value == "1",
                "fmt_queries" => s.fmt_queries = value == "1",
                "fmt_comma" => s.fmt_comma = value == "1",
                "code_max_line" => {
                    if let Ok(v) = value.parse::<u16>() {
                        s.code_max_line = v.clamp(60, 400);
                    }
                }
                "recent" if !value.is_empty() && s.recent.len() < RECENT_MAX => {
                    s.recent.push(PathBuf::from(value))
                }
                _ => {}
            }
        }
        s
    }

    pub fn to_text(&self) -> String {
        let b = |v: bool| if v { 1 } else { 0 };
        let mut out = format!(
            "style={}\nlight={}\nminimal={}\nmotion={}\nsidebar={:.0}\nnames={}\nhide_empty={}\nsystem_frame={}\n",
            self.style,
            b(self.light),
            b(self.minimal),
            b(self.motion),
            self.sidebar,
            b(self.names),
            b(self.hide_empty),
            b(self.system_frame)
        );
        out += &format!(
            "code_font={}\ncode_tab={}\ncode_scheme={}\ncode_colors={}\nbsl_auto={}\ncode_ws={}\ncode_rainbow={}\ncode_indent_rainbow={}\nfmt_spaces={}\nfmt_blocks={}\nfmt_queries={}\nfmt_comma={}\ncode_max_line={}\n",
            self.code_font,
            self.code_tab,
            self.code_scheme,
            self.code_colors
                .iter()
                .map(|c| format!("{c:06x}"))
                .collect::<Vec<_>>()
                .join(","),
            b(self.bsl_auto),
            b(self.code_ws),
            b(self.code_rainbow),
            b(self.code_indent_rainbow),
            b(self.fmt_spaces),
            b(self.fmt_blocks),
            b(self.fmt_queries),
            b(self.fmt_comma),
            self.code_max_line
        );
        if !self.bsl_ls.contains('\n') {
            out += &format!("bsl_ls={}\n", self.bsl_ls);
        }
        for p in &self.recent {
            // a path with a line break cannot be kept in a line-based file
            let p = p.to_string_lossy();
            if !p.contains('\n') {
                out += &format!("recent={p}\n");
            }
        }
        out
    }

    /// Moves the file to the top of the recent list.
    pub fn opened(&mut self, path: &std::path::Path) {
        self.recent.retain(|p| p != path);
        self.recent.insert(0, path.to_path_buf());
        self.recent.truncate(RECENT_MAX);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let mut s = Settings {
            style: "neon_cyber".into(),
            light: true,
            minimal: true,
            motion: false,
            sidebar: 300.0,
            names: false,
            hide_empty: true,
            system_frame: true,
            recent: vec![],
            code_font: 14.0,
            code_tab: 2,
            code_scheme: "custom".into(),
            code_colors: [0x112233, 0, 0xffffff, 1, 2, 3],
            bsl_ls: "/opt/bsl/bin/bsl-language-server".into(),
            bsl_auto: true,
            code_ws: false,
            code_rainbow: false,
            code_indent_rainbow: false,
            fmt_spaces: false,
            fmt_blocks: false,
            fmt_queries: true,
            fmt_comma: false,
            code_max_line: 100,
        };
        s.opened(std::path::Path::new("/базы/торговля/1Cv8.1CD"));
        s.opened(std::path::Path::new("C:\\bases\\a=b\\1Cv8.1CD"));
        assert_eq!(Settings::parse(&s.to_text()), s);
    }

    #[test]
    fn recent_is_short_and_fresh_first() {
        let mut s = Settings::default();
        for i in 0..10 {
            s.opened(std::path::Path::new(&format!("/b/{i}.1CD")));
        }
        s.opened(std::path::Path::new("/b/5.1CD"));
        assert_eq!(s.recent.len(), RECENT_MAX);
        assert_eq!(s.recent[0], PathBuf::from("/b/5.1CD"));
        assert_eq!(s.recent.iter().filter(|p| p.ends_with("5.1CD")).count(), 1);
    }

    #[test]
    fn junk_gives_defaults() {
        assert_eq!(
            Settings::parse("что-то\nsidebar=abc\nstyle\nstyle=\n=\n"),
            Settings::default()
        );
        assert_eq!(
            Settings::parse("sidebar=NaN").sidebar,
            Settings::default().sidebar
        );
    }
}
