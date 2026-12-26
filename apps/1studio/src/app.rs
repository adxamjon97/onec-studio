//! The window: the menu of sections on the left (with «Mavzu» under it), the open section on the right.
//! The look and the kit are the Reader's (`onec_reader_ui`), driven by the theme of the UI catalog.

use crate::config::{self, Config, Section};
use crate::{sec_bases, sec_check, sec_convert, sec_editor, sec_guide, sec_releases, sec_settings};
use eframe::egui::{self, Id, Rect, Sense, UiBuilder, pos2, vec2};
use onec_reader_ui::theme::{GAP, T_META, T_SMALL};
use onec_reader_ui::i18n::{tr, trf};
use onec_reader_ui::{icons, kit};
use std::path::PathBuf;
use std::sync::Arc;
use ui_kit::Theme;

/// Height of the strip of our own window frame (drag, minimize, maximize, close).
const TITLE_H: f32 = 34.0;

const ICON: &[u8] = include_bytes!("../../../assets/icon-256.png");
pub const NAV_W: f32 = 214.0;
/// The menu folded to its icons.
pub const NAV_FOLDED: f32 = 60.0;

/// What the command line of the window asks for (it wins over the saved settings for this run).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Args {
    pub section: Option<Section>,
    pub theme: Option<String>,
    /// A .1CD file: open it in «Чтение базы».
    pub file: Option<PathBuf>,
    pub table: Option<String>,
    pub record: Option<u64>,
    /// Select this base in «Bazalar» (for scripted screenshots).
    pub base: Option<String>,
    /// Check this path in «Kod tekshiruv» right away.
    pub check: Option<PathBuf>,
    /// Open this product in «Yuklab olish» (from the cache; nothing is fetched).
    pub product: Option<String>,
    /// Open this module (.bsl) in «Redaktor» (for scripted checks).
    pub open: Option<PathBuf>,
    pub size: Option<(f32, f32)>,
}

impl Args {
    /// Arguments after the program name; unknown words are errors.
    pub fn parse(args: &[String]) -> Result<Args, String> {
        let mut a = Args::default();
        let mut it = args.iter();
        let need = |it: &mut std::slice::Iter<String>, flag: &str| {
            it.next().cloned().ok_or_else(|| format!("{flag}: нужно значение"))
        };
        while let Some(x) = it.next() {
            match x.as_str() {
                "--section" => {
                    let v = need(&mut it, x)?;
                    a.section = Some(Section::by_id(&v).ok_or_else(|| format!("нет раздела {v:?}"))?);
                }
                "--theme" => a.theme = Some(need(&mut it, x)?),
                "--table" => a.table = Some(need(&mut it, x)?),
                "--record" => a.record = Some(need(&mut it, x)?.parse().map_err(|_| tr("--record: нужно число"))?),
                "--base" => a.base = Some(need(&mut it, x)?),
                "--check" => a.check = Some(PathBuf::from(need(&mut it, x)?)),
                "--product" => a.product = Some(need(&mut it, x)?),
                "--open" => a.open = Some(PathBuf::from(need(&mut it, x)?)),
                "--size" => {
                    let v = need(&mut it, x)?;
                    let (w, h) = v.split_once('x').ok_or(tr("--size: ШИРИНАxВЫСОТА"))?;
                    a.size = Some((w.parse().map_err(|_| "--size")?, h.parse().map_err(|_| "--size")?));
                }
                s if s.starts_with("--") => return Err(format!("неизвестный параметр {s}")),
                file => a.file = Some(PathBuf::from(file)),
            }
        }
        if a.file.is_some() && a.section.is_none() {
            a.section = Some(Section::Reader);
        }
        if a.open.is_some() && a.section.is_none() {
            a.section = Some(Section::Editor);
        }
        Ok(a)
    }
}

pub struct Studio {
    pub cfg: Config,
    saved: Config,
    pub dir: PathBuf,
    pub theme: Theme,
    /// The Reader: the section «Чтение базы», and the owner of the look, the GL effects and the notifications.
    pub reader: onec_reader_ui::App,
    pub bases: sec_bases::Bases,
    pub releases: sec_releases::Releases,
    pub convert: sec_convert::Convert,
    pub check: sec_check::Check,
    /// «Редактор»: the workspace and its projects.
    pub editor: sec_editor::Editor,
    pub settings: sec_settings::SettingsPage,
    pub guide: sec_guide::Guide,
    /// Whether the window has the system's frame now (follows `cfg.system_frame`).
    frame_shown: bool,
}

impl Studio {
    pub fn new(ctx: &egui::Context, args: Args) -> Studio {
        let dir = config::dir();
        onec_reader_ui::settings::set_dir(dir.join("reader"));
        let saved = Config::load_from(&dir);
        let mut cfg = saved.clone();
        onec_reader_ui::i18n::set(onec_reader_ui::i18n::Lang::by_code(&cfg.lang));
        if let Some(s) = args.section {
            cfg.section = s;
        }
        let theme = args
            .theme
            .as_deref()
            .and_then(Theme::parse)
            .or_else(|| Theme::parse(&cfg.theme))
            .unwrap_or_default();
        let mut s = Studio {
            bases: sec_bases::Bases::new(&cfg),
            releases: sec_releases::Releases::new(args.product.clone()),
            convert: sec_convert::Convert::new(&cfg),
            check: sec_check::Check::new(&cfg),
            editor: sec_editor::Editor::new(&cfg.editor_workspace),
            settings: sec_settings::SettingsPage::default(),
            guide: sec_guide::Guide::default(),
            reader: onec_reader_ui::App::embedded(),
            frame_shown: cfg.system_frame,
            cfg,
            saved,
            dir,
            theme,
        };
        if let Some(name) = &args.base {
            s.bases.select_name(name);
        }
        if let Some(f) = args.file {
            s.reader.open_at(ctx, f, args.table, args.record);
        }
        if let Some(p) = args.open
            && let Err(e) = s.editor.open_file(&p) {
                s.toast_bad(ctx, tr("Модуль не открылся"), e);
            }
        if let Some(p) = args.check {
            s.check.path = p.display().to_string();
            s.check.start(ctx);
        }
        s
    }

    /// The Reader paints with the theme chosen in «Mavzu».
    fn sync_theme(&mut self, ctx: &egui::Context) {
        let r = &mut self.reader.settings;
        r.style = self.theme.id.clone();
        r.light = !self.theme.mode.is_dark();
        r.minimal = self.theme.minimal;
        r.motion = self.theme.motion;
        self.reader.update_look(ctx);
        let t = self.theme.to_string();
        if self.cfg.theme != t {
            self.cfg.theme = t;
        }
    }

    /// The settings are written when they changed and nothing has changed for a second.
    fn save(&mut self, ctx: &egui::Context) {
        if self.cfg == self.saved {
            return;
        }
        let id = Id::NULL.with("studio-cfg-changed");
        let now = ctx.input(|i| i.time);
        let since: f64 = ctx.data_mut(|d| *d.get_temp_mut_or(id, now));
        if now - since > 1.0 {
            if let Err(e) = self.cfg.save_to(&self.dir) {
                self.toast_bad(ctx, tr("Настройки не сохранились"), e.to_string());
            }
            self.saved = self.cfg.clone();
            ctx.data_mut(|d| d.remove::<f64>(id));
        } else {
            ctx.request_repaint_after_secs(1.05);
        }
    }

    pub fn toast_ok(&mut self, ctx: &egui::Context, title: &str, text: impl Into<String>) {
        self.reader.toasts.push(ctx, kit::Tone::Ok, title, text);
    }

    pub fn toast_info(&mut self, ctx: &egui::Context, title: &str, text: impl Into<String>) {
        self.reader.toasts.push(ctx, kit::Tone::Info, title, text);
    }

    pub fn toast_bad(&mut self, ctx: &egui::Context, title: &str, text: impl Into<String>) {
        self.reader.toasts.push(ctx, kit::Tone::Bad, title, text);
    }

    /// Opens a .1CD file in «Чтение базы» and shows that section.
    pub fn read_file(&mut self, ctx: &egui::Context, path: PathBuf) {
        self.reader.open(ctx, path);
        self.cfg.section = Section::Reader;
    }

    /// A section that has work running in the background (a dot in the menu).
    fn busy(&mut self, s: Section) -> bool {
        match s {
            Section::Bases => self.bases.busy(),
            Section::Releases => self.releases.busy(),
            Section::Convert => self.convert.busy(),
            Section::Check => self.check.busy(),
            Section::Editor => self.editor.busy(),
            Section::Reader => self.reader.task.is_some(),
            Section::Settings | Section::Guide => false,
        }
    }

    /// The width of the menu: folded to its icons or open (animated).
    fn nav_width(&self, ctx: &egui::Context) -> f32 {
        let t = onec_reader_ui::theme::tween_bool(ctx, Id::NULL.with("nav-open"), !self.cfg.nav_folded, 0.18);
        NAV_FOLDED + (NAV_W - NAV_FOLDED) * t
    }

    fn nav_item(&mut self, ui: &mut egui::Ui, s: Section, open: bool) {
        let l = self.reader.look.clone();
        let ctx = ui.ctx().clone();
        let on = self.cfg.section == s;
        let busy = self.busy(s);
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
        let hover = onec_reader_ui::theme::tween_bool(&ctx, crate::widgets::id(("nav", s.id())), resp.hovered(), 0.14);
        let p = ui.painter();
        if on {
            p.rect_filled(r, l.r_ctrl(38.0).min(10.0), l.selected());
            p.rect_filled(Rect::from_min_size(pos2(r.left(), r.top() + 10.0), vec2(3.0, 18.0)), 2.0, l.accent);
        } else if hover > 0.0 {
            p.rect_filled(r, l.r_ctrl(38.0).min(10.0), onec_reader_ui::theme::alpha(l.text, 0.06 * hover));
        }
        let glyph = match s {
            Section::Bases => icons::DATABASE,
            Section::Releases => icons::DOWNLOAD,
            Section::Convert => icons::REFRESH_CW,
            Section::Reader => icons::BOOK_OPEN,
            Section::Editor => icons::BRACES,
            Section::Check => icons::SHIELD_CHECK,
            Section::Guide => icons::LIFE_BUOY,
            Section::Settings => icons::SETTINGS_2,
        };
        kit::icon(p, pos2(r.left() + 20.0, r.center().y), glyph, 16.0, if on { l.accent } else { l.text2 });
        if open && r.width() > 90.0 {
            kit::line(p, r.left() + 38.0, r.center().y, s.label(), kit::sans(T_SMALL), if on { l.text } else { l.text2 }, r.width() - 60.0);
        }
        if busy {
            let at = if open { pos2(r.right() - 14.0, r.center().y) } else { pos2(r.left() + 30.0, r.top() + 10.0) };
            p.circle_filled(at, 3.5, l.accent);
        }
        let tip = if open { s.about().to_string() } else { format!("{} — {}", s.label(), s.about()) };
        let resp = kit::tip(resp.on_hover_cursor(egui::CursorIcon::PointingHand), &tip);
        if resp.clicked() {
            self.cfg.section = s;
        }
        ui.add_space(2.0);
    }

    fn nav(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let l = self.reader.look.clone();
        let fx = self.reader.fx.clone();
        kit::panel(ui.painter(), &fx, rect);
        let open = rect.width() > NAV_FOLDED + 40.0;
        let inner = rect.shrink(10.0);
        let mut ui = ui.new_child(UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
        // the mark (folds and opens the menu) and the name
        let (head, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
        let mark = Rect::from_center_size(pos2(head.left() + 20.0, head.center().y), vec2(30.0, 30.0));
        let ctx = ui.ctx().clone();
        ui.painter().add(egui::Shape::Vec(l.kit.accent_fill(&ctx, mark, l.r_ctrl(30.0).min(9.0), l.mode, 0.0, l.t)));
        paint_mark(ui.painter(), mark.shrink(6.0), l.on_accent);
        if open {
            let w = head.right() - mark.right() - 40.0;
            kit::line(ui.painter(), mark.right() + 10.0, head.center().y - 7.0, "1Studio", kit::medium(15.0), l.text, w);
            let v = trf("версия {}", &[&env!("CARGO_PKG_VERSION")]);
            kit::line(ui.painter(), mark.right() + 10.0, head.center().y + 10.0, &v, kit::sans(T_META), l.text3, w);
            kit::icon(ui.painter(), pos2(head.right() - 12.0, head.center().y), icons::CHEVRON_LEFT, 14.0, l.text3);
        }
        let tip = if open { tr("Свернуть меню до значков") } else { tr("Развернуть меню") };
        if kit::tip(resp.on_hover_cursor(egui::CursorIcon::PointingHand), tip).clicked() {
            self.cfg.nav_folded = !self.cfg.nav_folded;
        }
        ui.add_space(14.0);
        for s in Section::ALL.into_iter().filter(|s| *s != Section::Settings) {
            self.nav_item(&mut ui, s, open);
        }
        // at the bottom: Settings, then «Mavzu»
        let bottom = Rect::from_min_max(pos2(inner.left(), inner.bottom() - 92.0), inner.max);
        let mut b = ui.new_child(UiBuilder::new().max_rect(bottom).layout(egui::Layout::top_down(egui::Align::Min)));
        let sep = b.cursor().top();
        b.painter().hline(bottom.x_range(), sep, egui::Stroke::new(1.0, l.line));
        b.add_space(6.0);
        self.nav_item(&mut b, Section::Settings, open);
        b.add_space(2.0);
        b.horizontal(|b| {
            let label = if open { tr("Тема") } else { "◐" };
            ui_kit::theme::picker_labeled(b, &mut self.theme, label);
            if open {
                b.add_space(6.0);
                b.add(egui::Label::new(egui::RichText::new(self.theme_name()).font(kit::sans(T_META)).color(l.text3)).truncate());
            }
        });
    }

    fn theme_name(&self) -> String {
        let name = ui_kit::styles::by_id(&self.theme.id).map(|k| k.name.to_string()).unwrap_or_default();
        let mode = if self.theme.mode.is_dark() { tr("тёмная") } else { tr("светлая") };
        format!("{name}, {mode}")
    }
}

static STARTED: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

/// The moment the program started (STUDIO_FRAMES=1 prints the time to the first frame).
pub fn started() {
    let _ = STARTED.set(std::time::Instant::now());
}

/// Reports the frame when it is dropped, if it was slow.
struct SlowFrame(std::time::Instant, &'static str);

impl Drop for SlowFrame {
    fn drop(&mut self) {
        let ms = self.0.elapsed().as_secs_f64() * 1000.0;
        if ms > 8.0 {
            eprintln!("slow frame: {ms:.1} ms in {}", self.1);
        }
    }
}

impl eframe::App for Studio {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // STUDIO_FRAMES=1: frames whose UI code took longer than 8 ms, to stderr (for performance checks)
        let _slow = std::env::var_os("STUDIO_FRAMES").map(|_| SlowFrame(std::time::Instant::now(), self.cfg.section.id()));
        if _slow.is_some() && ui.ctx().cumulative_frame_nr() == 0
            && let Some(t) = STARTED.get() {
                eprintln!("first frame: {:.0} ms after start", t.elapsed().as_secs_f64() * 1000.0);
            }
        let ctx = ui.ctx().clone();
        self.sync_theme(&ctx);
        let l = self.reader.look.clone();
        let full = ctx.content_rect();
        let bg = ctx.layer_painter(egui::LayerId::background());
        bg.add(egui::Shape::Vec(l.kit.backdrop(&ctx, full, l.mode, l.t)));

        // work of the sections goes on in the background whichever is shown
        self.poll_all(&ctx);

        // our own frame: a strip at the top moves the window and holds its buttons
        if self.frame_shown != self.cfg.system_frame {
            self.frame_shown = self.cfg.system_frame;
            ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(self.frame_shown));
        }
        let own_frame = !self.cfg.system_frame;
        let window = full;
        let full = if own_frame {
            let strip = Rect::from_min_max(full.min, pos2(full.right(), full.top() + TITLE_H));
            onec_reader_ui::frame::drag_area(ui, strip, Id::unique("studio-drag"));
            let mut b = ui.new_child(
                UiBuilder::new()
                    .max_rect(strip.shrink2(vec2(GAP, 2.0)))
                    .layout(egui::Layout::right_to_left(egui::Align::Center)),
            );
            onec_reader_ui::frame::buttons(&mut b);
            Rect::from_min_max(pos2(full.left(), strip.bottom() - GAP), full.max)
        } else {
            full
        };
        let nav_w = self.nav_width(&ctx);
        let nav = Rect::from_min_max(full.min + vec2(GAP, GAP), pos2(full.left() + GAP + nav_w, full.bottom() - GAP));
        self.nav(ui, nav);
        let area = Rect::from_min_max(pos2(nav.right(), full.top()), full.max);
        match self.cfg.section {
            Section::Reader => self.reader.show(ui, area),
            s => {
                let content = Rect::from_min_max(pos2(nav.right() + GAP, full.top()), full.max - vec2(GAP, 0.0));
                match s {
                    Section::Bases => self.show_bases(ui, content),
                    Section::Releases => self.show_releases(ui, content),
                    Section::Convert => self.show_convert(ui, content),
                    Section::Check => self.show_check(ui, content),
                    Section::Editor => self.show_editor(ui, content),
                    Section::Settings => self.show_settings(ui, content),
                    Section::Guide => self.show_guide(ui, content),
                    Section::Reader => {}
                }
            }
        }
        if let Some(f) = self.reader.want_project.take() {
            self.import_project(&ctx, f);
        }
        if std::mem::take(&mut self.reader.want_settings) {
            self.cfg.section = Section::Settings;
        }
        let fx = self.reader.fx.clone();
        self.reader.toasts.show(&ctx, &fx);
        if own_frame {
            onec_reader_ui::frame::resize_edges(ui, window);
            onec_reader_ui::frame::round_corners(&ctx, &l);
        }
        self.save(&ctx);
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        egui::Rgba::from(self.reader.look.bg).to_array()
    }

    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        let _ = self.cfg.save_to(&self.dir);
        self.reader.exit(gl);
    }
}

impl Studio {
    fn poll_all(&mut self, ctx: &egui::Context) {
        if self.cfg.section != Section::Reader {
            self.reader.poll_background(ctx);
        }
        self.poll_bases(ctx);
        self.poll_releases(ctx);
        self.poll_convert(ctx);
        self.poll_check(ctx);
        self.poll_editor(ctx);
    }
}

/// `wgpu`: draw the window through wgpu (Windows: Direct3D 12, also the WARP software adapter) instead of OpenGL.
pub const RENDERER: &str = "ONEC_RENDERER";

/// The window failed for want of OpenGL 2 (egui_glow): worth one more try with wgpu.
pub fn no_opengl(e: &str) -> bool {
    e.contains("opengl") || e.contains("OpenGL") || e.contains("glutin") || e.contains("GL context")
}

/// Opens the window.
pub fn run(args: Args) -> eframe::Result {
    let icon = image::load_from_memory(ICON).ok().map(|i| {
        let i = i.to_rgba8();
        let (w, h) = i.dimensions();
        egui::IconData { rgba: i.into_raw(), width: w, height: h }
    });
    let size = args.size.unwrap_or((1440.0, 900.0));
    let mut vp = egui::ViewportBuilder::default()
        .with_title("1Studio")
        .with_app_id("1studio")
        .with_inner_size([size.0, size.1])
        .with_min_inner_size([900.0, 560.0])
        .with_drag_and_drop(true)
        // our own frame by default; transparent for its round corners
        .with_decorations(Config::load_from(&config::dir()).system_frame)
        .with_transparent(true);
    if let Some(i) = icon {
        vp = vp.with_icon(Arc::new(i));
    }
    #[allow(unused_mut)]
    let mut opts = eframe::NativeOptions { viewport: vp, ..Default::default() };
    #[cfg(windows)]
    if std::env::var(RENDERER).is_ok_and(|r| r == "wgpu") {
        opts.renderer = eframe::Renderer::Wgpu;
    }
    eframe::run_native(
        "1studio",
        opts,
        Box::new(move |cc| {
            kit::install_fonts(&cc.egui_ctx);
            Ok(Box::new(Studio::new(&cc.egui_ctx, args)))
        }),
    )
}

/// The 1Studio mark («1S» of stacked layers, assets/mark.svg) in one colour, fitted into `r`: a 1 and an S of
/// three layers joined by round turns. Drawn on a 256 grid: stroke 40, turn radius 34; the mark spans x 14..256,
/// y 40..216.
pub fn paint_mark(p: &egui::Painter, r: Rect, color: egui::Color32) {
    let s = (r.width() / 242.0).min(r.height() / 176.0);
    let o = r.center() - vec2(135.0 * s, 128.0 * s);
    let at = |x: f32, y: f32| o + vec2(x * s, y * s);
    // the 1: stem with its flag at 45°
    let one = [(34.0, 40.0), (74.0, 40.0), (74.0, 216.0), (34.0, 216.0), (34.0, 104.0), (14.0, 124.0), (14.0, 80.0)];
    p.add(egui::Shape::convex_polygon(one[..3].iter().chain(&one[3..4]).map(|&(x, y)| at(x, y)).collect(), color, egui::Stroke::NONE));
    p.add(egui::Shape::convex_polygon([(34.0, 40.0), (34.0, 104.0), (14.0, 124.0), (14.0, 80.0)].iter().map(|&(x, y)| at(x, y)).collect(), color, egui::Stroke::NONE));
    // the S: top layer, left turn, middle layer, right turn, bottom layer (centre line)
    let arc = |cx: f32, cy: f32, from: f32, to: f32, pts: &mut Vec<egui::Pos2>| {
        for i in 0..=12 {
            let a = from + (to - from) * i as f32 / 12.0;
            pts.push(at(cx + 34.0 * a.cos(), cy + 34.0 * a.sin()));
        }
    };
    use std::f32::consts::{FRAC_PI_2, PI};
    let mut pts = vec![at(222.0, 60.0)];
    arc(142.0, 94.0, -FRAC_PI_2, -FRAC_PI_2 - PI, &mut pts);
    arc(202.0, 162.0, -FRAC_PI_2, FRAC_PI_2, &mut pts);
    pts.push(at(122.0, 196.0));
    p.add(egui::Shape::line(pts, egui::Stroke::new(40.0 * s, color)));
}
