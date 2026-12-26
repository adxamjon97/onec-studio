//! «Yuklab olish» (1C_Loader): sign in to releases.1c.ru, the catalog of products, versions with what is local,
//! files of a version, download (resumed from `.part`, cancellable), libraries, installing a configuration into
//! the 1C templates folder. The catalog comes from the cache of 1C_Loader; the site is asked only on a click.
//! Everything that touches the site or the disk runs in a background task.

use onec_reader_ui::i18n::{tr, trf};
use crate::app::Studio;
use crate::task::{Report, Task, repainter};
use crate::widgets::{self, Pick, Row, id};
use eframe::egui::{self, Rect, pos2, vec2};
use onec_releases::App as Loader;
use onec_releases::library::LibraryInfo;
use onec_releases::model::{FileEntry, Kind, Product, ReleaseStatus};
use onec_reader_ui::theme::{CTRL, GAP, T_META, T_SMALL, T_TITLE, TOP};
use onec_reader_ui::{icons, kit};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Catalog,
    Libraries,
}

/// The login form (the password lives only here until the sign-in task takes it).
#[derive(Default)]
pub struct Login {
    pub user: String,
    pub password: String,
    pub remember: bool,
    pub error: Option<String>,
}

pub struct Releases {
    loader: Option<Arc<Mutex<Loader>>>,
    pub open_error: Option<String>,
    pub tab: Tab,
    pub login_name: String,
    pub products: Vec<Product>,
    pub updated: String,
    pub query: String,
    pub product: Option<String>,
    /// studio: the unfolded groups of the tree of the catalog.
    pub tree_open: std::collections::HashSet<String>,
    /// The rows of the open tree with their tops, and the key they were made for (`TreeKey`): made again
    /// only when the catalog, the search, the open groups or the versions of the open product change.
    tree: Option<(u64, TreeLayout)>,
    /// Bumped when the list of products is replaced (a part of `TreeKey`).
    catalog_gen: u64,
    /// The selected product the tree was last scrolled to: another one (the command line, «Установить
    /// платформу» in «Базы») scrolls the tree to it once.
    tree_seen: Option<String>,
    statuses: Vec<ReleaseStatus>,
    version: Option<String>,
    files: Vec<FileEntry>,
    chosen: Vec<bool>,
    libraries: Vec<LibraryInfo>,
    new_library: (String, String),
    pub login: Option<Login>,
    status_task: Option<Task<(Product, Vec<ReleaseStatus>)>>,
    files_task: Option<Task<Vec<FileEntry>>>,
    products_task: Option<Task<Vec<Product>>>,
    /// Download, install or sign in: one at a time.
    work: Option<Task<String>>,
    libs_task: Option<Task<Vec<LibraryInfo>>>,
    error: Option<String>,
    /// Whether a password is saved: asking the keyring takes ~10 ms, so not on every frame.
    pub pw_saved: std::cell::Cell<Option<(std::time::Instant, bool)>>,
}

/// How long the answer of the keyring is trusted.
pub const PW_TTL: std::time::Duration = std::time::Duration::from_secs(3);

/// A cached answer while it is fresh.
pub fn fresh(c: Option<(std::time::Instant, bool)>, now: std::time::Instant) -> Option<bool> {
    c.filter(|(t, _)| now.duration_since(*t) < PW_TTL).map(|(_, v)| v)
}

impl Releases {
    pub fn new(product: Option<String>) -> Releases {
        let (loader, open_error) = match Loader::open_default() {
            Ok(a) => (Some(a), None),
            Err(e) => (None, Some(trf("папка данных 1C_Loader не открылась: {}", &[&e]))),
        };
        let (products, updated, login_name) = loader
            .as_ref()
            .map(|a| {
                let c = a.store.catalog();
                (c.products, c.updated, a.settings.login.clone())
            })
            .unwrap_or_default();
        let mut r = Releases {
            loader: loader.map(|a| Arc::new(Mutex::new(a))),
            open_error,
            tab: Tab::Catalog,
            login_name,
            products,
            updated,
            query: String::new(),
            product: None,
            tree_open: Default::default(),
            tree: None,
            catalog_gen: 0,
            tree_seen: None,
            statuses: vec![],
            version: None,
            files: vec![],
            chosen: vec![],
            libraries: vec![],
            new_library: Default::default(),
            login: None,
            status_task: None,
            files_task: None,
            products_task: None,
            work: None,
            libs_task: None,
            error: None,
            pw_saved: Default::default(),
        };
        if let Some(n) = &product {
            r.tree_open.extend(tree_path(&r.products, n));
        }
        r.product = product;
        r
    }

    pub fn busy(&self) -> bool {
        self.work.is_some() || self.status_task.is_some() || self.files_task.is_some() || self.products_task.is_some()
    }

    /// The download folder of 1C_Loader (for the settings page).
    pub fn download_dir(&self) -> String {
        self.loader.as_ref().and_then(|l| l.try_lock().ok().map(|a| a.settings.download_dir.clone())).unwrap_or_default()
    }

    pub fn set_download_dir(&mut self, dir: &str) -> Result<(), String> {
        let l = self.loader.as_ref().ok_or(tr("нет папки данных"))?;
        l.lock().map_err(|_| tr("занято"))?.set_download_dir(dir)
    }

    pub fn templates_dir(&self) -> String {
        self.loader
            .as_ref()
            .and_then(|l| l.try_lock().ok().map(|a| onec_releases::install::templates_dir(&a.settings).display().to_string()))
            .unwrap_or_default()
    }

    pub fn data_dir(&self) -> String {
        self.loader.as_ref().and_then(|l| l.try_lock().ok().map(|a| a.store.dir().display().to_string())).unwrap_or_default()
    }

    pub fn logout(&mut self) -> Result<(), String> {
        let l = self.loader.as_ref().ok_or(tr("нет папки данных"))?;
        let mut a = l.lock().map_err(|_| tr("занято"))?;
        a.logout()?;
        self.pw_saved.set(None);
        Ok(())
    }

    /// studio: the newest 1C:EDT (`1cedt`), with the folders of 1C_Loader's settings.
    pub fn edt_binary(&self) -> Option<PathBuf> {
        self.loader.as_ref().and_then(|l| l.try_lock().ok().and_then(|a| onec_releases::workspace::edt_binary(&a.settings)))
    }

    /// studio: the EDT workspaces known (EDT's recent ones and those added in 1C_Loader).
    pub fn edt_workspaces(&self) -> Vec<String> {
        self.loader
            .as_ref()
            .and_then(|l| l.try_lock().ok().map(|a| onec_releases::workspace::edt_workspaces(&a.settings).into_iter().map(|w| w.path).collect()))
            .unwrap_or_default()
    }

    pub fn has_saved_password(&self) -> bool {
        let now = std::time::Instant::now();
        if let Some(v) = fresh(self.pw_saved.get(), now) {
            return v;
        }
        let Some(v) = self.loader.as_ref().and_then(|l| l.try_lock().ok().map(|a| a.saved_password().is_some())) else {
            return false;
        };
        self.pw_saved.set(Some((now, v)));
        v
    }

    fn product_kind(&self, nick: &str) -> Kind {
        self.products.iter().find(|p| p.nick == nick).map(|p| p.kind).unwrap_or_else(|| Kind::guess(nick, ""))
    }
}

/// Products whose nick or name has every word of `query`.
pub fn filter_products<'a>(products: &'a [Product], query: &str) -> Vec<&'a Product> {
    let words: Vec<String> = query.to_lowercase().split_whitespace().map(str::to_string).collect();
    products
        .iter()
        .filter(|p| {
            let hay = format!("{} {}", p.nick, p.name).to_lowercase();
            words.iter().all(|w| hay.contains(w))
        })
        .collect()
}

/// studio: the family of a product, for the tree of the catalog: its first two words without «1С:» and what
/// follows a comma («Бухгалтерия предприятия, редакция 3.0» → «Бухгалтерия предприятия»).
pub fn family(name: &str) -> String {
    let n = name.trim();
    let n = n.strip_prefix("1С:").or_else(|| n.strip_prefix("1C:")).unwrap_or(n).trim();
    let cut = [",", " (", " - ", " — ", ". "].iter().filter_map(|c| n.find(c)).min().unwrap_or(n.len());
    let words: Vec<&str> = n[..cut].split_whitespace().take(2).collect();
    words.join(" ")
}

/// A row of the tree of the catalog: a group, a family or a product (its versions are put under it by the
/// window, from the site or the cache).
#[derive(Clone, Debug, PartialEq)]
pub enum CatalogRow {
    /// A kind of products or a family: its key (for folding), title, number of products, unfolded.
    Group { key: String, title: String, count: usize, open: bool, depth: u8 },
    Product { nick: String, depth: u8 },
}

/// The tree of the catalog: kinds (platform and EDT, configurations, other), in them families of two
/// products or more, then the products. While searching everything is unfolded.
pub fn catalog_tree(products: &[&Product], open: &std::collections::HashSet<String>, searching: bool) -> Vec<CatalogRow> {
    use std::collections::BTreeMap;
    let mut out = Vec::new();
    let kinds: [(&str, &[Kind]); 3] = [("platform", &[Kind::Platform, Kind::Edt]), ("config", &[Kind::Config]), ("other", &[Kind::Other])];
    for (key, ks) in kinds {
        let of_kind: Vec<&&Product> = products.iter().filter(|p| ks.contains(&p.kind)).collect();
        if of_kind.is_empty() {
            continue;
        }
        let k_open = searching || open.contains(key);
        let title = match key {
            "platform" => tr("Платформа и EDT"),
            "config" => tr("Конфигурации"),
            _ => tr("Другое"),
        };
        out.push(CatalogRow::Group { key: key.into(), title: title.into(), count: of_kind.len(), open: k_open, depth: 0 });
        if !k_open {
            continue;
        }
        let mut fams: BTreeMap<String, Vec<&Product>> = BTreeMap::new();
        for p in &of_kind {
            fams.entry(family(if p.name.is_empty() { &p.nick } else { &p.name }).to_lowercase()).or_default().push(p);
        }
        // families and single products together, by title
        let mut items: Vec<(String, Vec<&Product>)> = fams.into_values().map(|v| (family(if v[0].name.is_empty() { &v[0].nick } else { &v[0].name }), v)).collect();
        items.sort_by_key(|(t, _)| t.to_lowercase());
        for (title, v) in items {
            if v.len() == 1 {
                out.push(CatalogRow::Product { nick: v[0].nick.clone(), depth: 1 });
                continue;
            }
            let fkey = format!("{key}/{}", title.to_lowercase());
            let f_open = searching || open.contains(&fkey);
            out.push(CatalogRow::Group { key: fkey, title, count: v.len(), open: f_open, depth: 1 });
            if f_open {
                let mut v = v;
                v.sort_by(|a, b| a.name.cmp(&b.name));
                out.extend(v.into_iter().map(|p| CatalogRow::Product { nick: p.nick.clone(), depth: 2 }));
            }
        }
    }
    out
}

/// The keys to unfold so a product is seen in the tree (its kind, its family, its versions).
pub fn tree_path(products: &[Product], nick: &str) -> Vec<String> {
    let Some(p) = products.iter().find(|p| p.nick == nick) else { return vec![] };
    let key = match p.kind {
        Kind::Platform | Kind::Edt => "platform",
        Kind::Config => "config",
        Kind::Other => "other",
    };
    let fam = family(if p.name.is_empty() { &p.nick } else { &p.name }).to_lowercase();
    vec![key.to_string(), format!("{key}/{fam}"), format!("p:{nick}")]
}

/// A drawn row of the open tree: the rows of `catalog_tree` and, under the open product, its versions.
#[derive(Clone, Debug, PartialEq)]
pub enum TreeRow {
    Group { key: String, title: String, count: usize, open: bool, depth: u8 },
    /// A product: its index in the list of products.
    Product { at: usize, depth: u8 },
    /// «Версии…» while the versions of the open product are read.
    Loading { depth: u8 },
    /// A version of the open product: its index in the statuses.
    Version { at: usize, depth: u8 },
    /// The button «Версии с сайта».
    Refresh { depth: u8 },
}

impl TreeRow {
    /// The height of the row (without the gap between rows).
    pub fn height(&self) -> f32 {
        match self {
            TreeRow::Group { .. } | TreeRow::Refresh { .. } => 28.0,
            TreeRow::Product { .. } => 44.0,
            TreeRow::Version { .. } => 32.0,
            TreeRow::Loading { .. } => 20.0,
        }
    }
}

/// The rows of the open tree with their tops: `tops[i]` is the top of row `i`, the last one is past the end.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TreeLayout {
    pub rows: Vec<TreeRow>,
    pub tops: Vec<f32>,
}

impl TreeLayout {
    pub fn new(rows: Vec<TreeRow>, gap: f32) -> TreeLayout {
        let tops = row_tops(&rows, gap);
        TreeLayout { rows, tops }
    }

    /// The height of all the rows.
    pub fn height(&self, gap: f32) -> f32 {
        if self.rows.is_empty() { 0.0 } else { self.tops[self.rows.len()] - gap }
    }

    /// The row of a product.
    pub fn product_row(&self, at: usize) -> Option<usize> {
        self.rows.iter().position(|r| matches!(r, TreeRow::Product { at: a, .. } if *a == at))
    }
}

/// The open tree as a flat list of rows: the catalog filtered by `query` (`catalog_tree`), under the product
/// `unfolded` its `versions` (with «Версии…» first while `loading`, and the button «Версии с сайта» last when not).
pub fn tree_rows(
    products: &[Product],
    query: &str,
    open: &std::collections::HashSet<String>,
    unfolded: Option<&str>,
    versions: usize,
    loading: bool,
) -> Vec<TreeRow> {
    let found = filter_products(products, query);
    let searching = !query.trim().is_empty();
    let at: std::collections::HashMap<&str, usize> = products.iter().enumerate().map(|(i, p)| (p.nick.as_str(), i)).collect();
    let mut out = Vec::new();
    for row in catalog_tree(&found, open, searching) {
        match row {
            CatalogRow::Group { key, title, count, open, depth } => out.push(TreeRow::Group { key, title, count, open, depth }),
            CatalogRow::Product { nick, depth } => {
                let Some(&i) = at.get(nick.as_str()) else { continue };
                out.push(TreeRow::Product { at: i, depth });
                if unfolded != Some(nick.as_str()) {
                    continue;
                }
                let d = depth + 1;
                if loading {
                    out.push(TreeRow::Loading { depth: d });
                }
                out.extend((0..versions).map(|v| TreeRow::Version { at: v, depth: d }));
                if !loading {
                    out.push(TreeRow::Refresh { depth: d });
                }
            }
        }
    }
    out
}

/// The tops of the rows one under another with `gap` between them; one more value — past the last row.
pub fn row_tops(rows: &[TreeRow], gap: f32) -> Vec<f32> {
    let mut tops = Vec::with_capacity(rows.len() + 1);
    let mut y = 0.0;
    tops.push(y);
    for r in rows {
        y += r.height() + gap;
        tops.push(y);
    }
    tops
}

/// The rows seen between `top` and `bottom` (binary search over the tops of `row_tops`).
pub fn visible_rows(tops: &[f32], gap: f32, top: f32, bottom: f32) -> std::ops::Range<usize> {
    let n = tops.len().saturating_sub(1);
    if n == 0 || bottom <= top {
        return 0..0;
    }
    // the first row whose bottom is below `top`, the first row whose top is at `bottom` or lower
    let start = tops[1..].partition_point(|&t| t - gap <= top);
    let end = tops[..n].partition_point(|&t| t < bottom);
    start..end.max(start)
}

/// What the rows of the tree depend on: the search, the list of products (its generation and length), the open
/// groups, the selected product, the number of its versions, whether they are being read, the gap between rows.
pub struct TreeKey<'a> {
    pub query: &'a str,
    pub catalog_gen: u64,
    pub products: usize,
    pub open: &'a std::collections::HashSet<String>,
    pub product: Option<&'a str>,
    pub versions: usize,
    pub loading: bool,
    pub gap: f32,
}

impl TreeKey<'_> {
    /// All of it as one number (the open set in any order gives the same).
    pub fn hash(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let one = |v: &dyn Fn(&mut std::collections::hash_map::DefaultHasher)| {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            v(&mut h);
            h.finish()
        };
        // the set in any order: a sum of the hashes of its keys
        let set = self.open.iter().fold(0u64, |a, k| a.wrapping_add(one(&|h| k.hash(h))));
        one(&|h| {
            (self.query, self.catalog_gen, self.products, set, self.open.len(), self.product, self.versions, self.loading, self.gap.to_bits()).hash(h);
        })
    }
}

fn kind_label(k: Kind) -> &'static str {
    match k {
        Kind::Platform => tr("платформа"),
        Kind::Edt => "EDT",
        Kind::Config => tr("конфигурация"),
        Kind::Other => tr("другое"),
    }
}

impl Studio {
    fn loader_task<T: Send + 'static>(
        &mut self,
        ctx: &egui::Context,
        title: &str,
        f: impl FnOnce(&mut Loader, &Report) -> Result<T, String> + Send + 'static,
    ) -> Option<Task<T>> {
        let l = self.releases.loader.clone()?;
        Some(Task::spawn(title, repainter(ctx), move |r| {
            let mut a = l.lock().map_err(|_| tr("данные загрузчика заняты").to_string())?;
            f(&mut a, r)
        }))
    }

    pub(crate) fn open_product(&mut self, ctx: &egui::Context, nick: &str, refresh: bool) {
        self.releases.product = Some(nick.to_string());
        self.releases.version = None;
        self.releases.files.clear();
        self.releases.error = None;
        let n = nick.to_string();
        self.releases.status_task =
            self.loader_task(ctx, tr("версии"), move |a, _| a.status(&n, refresh).map_err(|e| e.to_string()));
    }

    pub(crate) fn open_version(&mut self, ctx: &egui::Context, version: &str, refresh: bool) {
        let Some(nick) = self.releases.product.clone() else { return };
        self.releases.version = Some(version.to_string());
        self.releases.files.clear();
        let v = version.to_string();
        self.releases.files_task =
            self.loader_task(ctx, tr("файлы версии"), move |a, _| a.files(&nick, &v, refresh).map_err(|e| e.to_string()));
    }

    pub fn poll_releases(&mut self, ctx: &egui::Context) {
        // a product asked for on the command line: opened from the cache once the window is up
        if self.releases.statuses.is_empty() && self.releases.status_task.is_none() && self.releases.error.is_none()
            && let Some(p) = self.releases.product.clone()
                && self.releases.version.is_none() {
                    self.open_product(ctx, &p, false);
                }
        let r = &mut self.releases;
        let mut bad: Option<(&str, String)> = None;
        if let Some(res) = r.status_task.as_mut().and_then(Task::poll) {
            r.status_task = None;
            match res {
                Ok((_, st)) => r.statuses = st,
                Err(e) => {
                    if e.starts_with(tr("Нужен вход")) {
                        r.login.get_or_insert_with(|| Login { user: r.login_name.clone(), remember: true, ..Default::default() });
                    }
                    r.error = Some(e);
                }
            }
        }
        if let Some(res) = r.files_task.as_mut().and_then(Task::poll) {
            r.files_task = None;
            match res {
                Ok(f) => {
                    r.chosen = vec![false; f.len()];
                    r.files = f;
                }
                Err(e) => r.error = Some(e),
            }
        }
        if let Some(res) = r.products_task.as_mut().and_then(Task::poll) {
            r.products_task = None;
            match res {
                Ok(p) => {
                    r.products = p;
                    r.catalog_gen += 1;
                }
                Err(e) => r.error = Some(e),
            }
        }
        if let Some(res) = r.libs_task.as_mut().and_then(Task::poll) {
            r.libs_task = None;
            if let Ok(l) = res {
                r.libraries = l;
            }
        }
        if let Some(res) = r.work.as_mut().and_then(Task::poll) {
            let title = r.work.take().map(|t| t.title.clone()).unwrap_or_default();
            match res {
                Ok(msg) => {
                    if title == tr("вход") {
                        r.login = None;
                        r.error = None;
                        if let Some(l) = &r.loader
                            && let Ok(a) = l.lock() {
                                r.login_name = a.settings.login.clone();
                            }
                    }
                    let nick = r.product.clone();
                    self.toast_ok(ctx, tr("Готово"), msg);
                    // what is local has changed: the statuses again, from the cache
                    if let Some(n) = nick {
                        self.open_product(ctx, &n, false);
                    }
                    return;
                }
                Err(e) => {
                    if title == tr("вход")
                        && let Some(l) = r.login.as_mut() {
                            l.error = Some(e.clone());
                        }
                    bad = Some((tr("Не получилось"), e));
                }
            }
        }
        if let Some((t, e)) = bad {
            self.toast_bad(ctx, t, e);
        }
    }

    pub fn show_releases(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let ctx = ui.ctx().clone();
        let l = self.reader.look.clone();
        let fx = self.reader.fx.clone();
        let head = Rect::from_min_size(rect.min, vec2(rect.width(), TOP));
        let who = if self.releases.login_name.is_empty() { tr("вход не выполнен").to_string() } else { trf("вход: {}", &[&self.releases.login_name]) };
        let about = trf("releases.1c.ru · {} · каталог от {}", &[&who, &if self.releases.updated.is_empty() { "—" } else { &self.releases.updated }]);
        let mut right = widgets::header(ui, head, crate::config::Section::Releases.label(), &about, &l);
        if kit::btn(if self.releases.login_name.is_empty() { tr("Войти") } else { tr("Сменить вход") }).icon(icons::KEY_ROUND).ghost().show(&mut right).clicked() {
            let user = self.releases.login_name.clone();
            self.releases.login = Some(Login { user, remember: true, ..Default::default() });
        }
        right.add_space(6.0);
        let mut tab = self.releases.tab;
        if kit::segmented(&mut right, id("rel-tab"), &mut tab, &[(Tab::Catalog, tr("Каталог")), (Tab::Libraries, tr("Библиотеки"))]) && tab == Tab::Libraries {
            self.releases.libs_task = self.loader_task(&ctx, tr("библиотеки"), |a, _| Ok(onec_releases::library::info(&a.settings)));
        }
        self.releases.tab = tab;

        let body = Rect::from_min_max(pos2(rect.left(), head.bottom()), rect.max - vec2(0.0, GAP));
        if let Some(e) = self.releases.open_error.clone() {
            let mut c = widgets::card(ui, &fx, body);
            widgets::empty(&mut c, body, icons::TRIANGLE_ALERT, tr("Загрузчик недоступен"), &e);
            return;
        }
        if self.releases.login.is_some() {
            self.login_card(ui, &ctx, body);
            return;
        }
        match self.releases.tab {
            Tab::Catalog => self.catalog(ui, &ctx, body),
            Tab::Libraries => self.libraries(ui, &ctx, body),
        }
    }

    fn login_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, body: Rect) {
        let l = self.reader.look.clone();
        let fx = self.reader.fx.clone();
        let r = Rect::from_center_size(body.center(), vec2(420.0, 360.0));
        let mut c = widgets::card(ui, &fx, r);
        let busy = self.releases.work.as_ref().is_some_and(|t| t.title == tr("вход"));
        let mut submit = false;
        let mut close = false;
        let form = self.releases.login.as_mut().unwrap();
        c.label(egui::RichText::new(tr("Вход на releases.1c.ru")).font(kit::medium(T_TITLE)).color(l.text));
        widgets::note(&mut c, tr("Логин и пароль портала 1С:ИТС. Пароль хранится в системном хранилище (или зашифрованным файлом), если отмечено «запомнить»."));
        c.add_space(10.0);
        c.label(egui::RichText::new(tr("Логин")).font(kit::sans(T_META)).color(l.text3));
        c.add(egui::TextEdit::singleline(&mut form.user).desired_width(f32::INFINITY));
        c.label(egui::RichText::new(tr("Пароль")).font(kit::sans(T_META)).color(l.text3));
        let pw = c.add(egui::TextEdit::singleline(&mut form.password).password(true).desired_width(f32::INFINITY));
        if pw.lost_focus() && c.input(|i| i.key_pressed(egui::Key::Enter)) {
            submit = true;
        }
        kit::toggle_row(&mut c, tr("Запомнить пароль"), None, &mut form.remember);
        if let Some(e) = &form.error {
            c.label(egui::RichText::new(e).font(kit::sans(T_SMALL)).color(l.bad));
        }
        c.add_space(8.0);
        if busy {
            widgets::progress_line(&mut c, id("login-p"), tr("Вход"), "", None);
        } else {
            c.horizontal(|ui| {
                if kit::btn(tr("Войти")).icon(icons::KEY_ROUND).solid().enabled(!form.user.trim().is_empty() && !form.password.is_empty()).show(ui).clicked() {
                    submit = true;
                }
                if kit::btn(tr("Отмена")).ghost().show(ui).clicked() {
                    close = true;
                }
            });
        }
        if close {
            self.releases.login = None;
            return;
        }
        if submit && !busy {
            let user = form.user.trim().to_string();
            let pass = std::mem::take(&mut form.password);
            let remember = form.remember;
            form.error = None;
            self.releases.pw_saved.set(None);
            self.releases.work = self.loader_task(ctx, tr("вход"), move |a, _| {
                let saved = a.login(&user, &pass, remember).map_err(|e| e.to_string())?;
                Ok(match saved {
                    onec_releases::secret::Saved::Keyring => trf("Вход выполнен: {}; пароль сохранён в системном хранилище", &[&user]),
                    onec_releases::secret::Saved::File(why) => trf("Вход выполнен: {}; пароль — в зашифрованном файле ({})", &[&user, &why]),
                    onec_releases::secret::Saved::Failed(why) => trf("Вход выполнен: {}; пароль не сохранён: {}", &[&user, &why]),
                    onec_releases::secret::Saved::No => trf("Вход выполнен: {}", &[&user]),
                })
            });
        }
    }

    fn catalog(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, body: Rect) {
        let l = self.reader.look.clone();
        let fx = self.reader.fx.clone();
        // studio: one tree instead of the columns of products and versions: kind → family → product → version
        let w1 = (body.width() * 0.48).clamp(380.0, 640.0);
        let a = Rect::from_min_size(body.min, vec2(w1, body.height()));
        let c = Rect::from_min_max(pos2(a.right() + GAP, body.top()), body.max);
        let mut u = widgets::card(ui, &fx, a);
        u.horizontal(|ui| {
            // the field leaves room for the two buttons after it (and the gaps before them), so its «×» never
            // runs under «Свернуть всё дерево»
            let buttons = 2.0 * (CTRL + ui.spacing().item_spacing.x);
            kit::search(ui, id("prod-search"), &mut self.releases.query, tr("Продукт"), (ui.available_width() - buttons).max(120.0));
            if kit::icon_btn(icons::MINIMIZE_2, tr("Свернуть всё дерево")).show(ui).clicked() {
                self.releases.tree_open.clear();
            }
            if kit::icon_btn(icons::REFRESH_CW, tr("Обновить каталог с сайта")).enabled(self.releases.products_task.is_none()).show(ui).clicked() {
                self.releases.products_task = self.loader_task(ctx, tr("каталог"), |a, _| a.products(true).map_err(|e| e.to_string()));
            }
        });
        u.add_space(6.0);
        if self.releases.products_task.is_some() {
            widgets::progress_line(&mut u, id("prod-p"), tr("Каталог с сайта"), "", None);
        }
        if self.releases.products.is_empty() {
            widgets::note(&mut u, tr("Каталог пуст: войдите и обновите его с сайта (кнопка справа от поиска)."));
        }
        if let Some(e) = &self.releases.error {
            u.label(egui::RichText::new(e).font(kit::sans(T_SMALL)).color(l.bad));
        }
        // the rows of the open tree: made again only when what they depend on changes (`TreeKey`)
        let gap = u.spacing().item_spacing.y;
        let r = &self.releases;
        let loading = r.status_task.is_some();
        let key = TreeKey {
            query: &r.query,
            catalog_gen: r.catalog_gen,
            products: r.products.len(),
            open: &r.tree_open,
            product: r.product.as_deref(),
            versions: r.statuses.len(),
            loading,
            gap,
        }
        .hash();
        let tree = match self.releases.tree.take() {
            Some((k, t)) if k == key => t,
            _ => {
                let r = &self.releases;
                let unfolded = r.product.as_deref().filter(|n| r.tree_open.contains(&format!("p:{n}")));
                TreeLayout::new(tree_rows(&r.products, &r.query, &r.tree_open, unfolded, r.statuses.len(), loading), gap)
            }
        };
        let mut area = egui::ScrollArea::vertical().id_salt("catalog-tree").auto_shrink([false, false]);
        // a product selected from elsewhere (the command line, «Базы»): the tree is scrolled to it once
        if self.releases.tree_seen != self.releases.product && !self.releases.products.is_empty() {
            let row = self.releases.product.as_deref().and_then(|n| self.releases.products.iter().position(|p| p.nick == n)).and_then(|at| tree.product_row(at));
            if let Some(i) = row {
                area = area.vertical_scroll_offset((tree.tops[i] - u.available_height() / 3.0).max(0.0));
            }
            self.releases.tree_seen = self.releases.product.clone();
        }
        let mut toggle: Option<String> = None;
        let mut open_p: Option<String> = None;
        let mut pick_v: Option<String> = None;
        let mut refresh_v: Option<String> = None;
        let r = &self.releases;
        let open_nick = r.product.as_deref().unwrap_or_default();
        area.show_viewport(&mut u, |ui, view| {
            // only the rows seen are laid out and drawn; the area knows the height of all of them
            ui.set_height(tree.height(gap));
            let (origin, width) = (ui.max_rect().min, ui.max_rect().width());
            for i in visible_rows(&tree.tops, gap, view.top(), view.bottom()) {
                let row = &tree.rows[i];
                let rect = Rect::from_min_size(origin + vec2(0.0, tree.tops[i]), vec2(width, row.height()));
                ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| match row {
                    TreeRow::Group { key, title, count, open, depth } => {
                        ui.horizontal(|ui| {
                            ui.add_space(*depth as f32 * 16.0);
                            if widgets::folder_row(ui, title, *count, *open).clicked() {
                                toggle = Some(key.clone());
                            }
                        });
                    }
                    TreeRow::Product { at, depth } => {
                        let p = &r.products[*at];
                        let glyph = match p.kind {
                            Kind::Platform => icons::HARD_DRIVE,
                            Kind::Edt => icons::BRACES,
                            Kind::Config => icons::PACKAGE,
                            Kind::Other => icons::FILE,
                        };
                        let title = if p.name.is_empty() { &p.nick } else { &p.name };
                        let sel = r.product.as_deref() == Some(p.nick.as_str());
                        let unfolded = sel && r.tree_open.contains(&format!("p:{}", p.nick));
                        let mark = if unfolded { "▾" } else { "▸" };
                        let right = format!("{} {mark}", p.latest);
                        if (Row { glyph, title, sub: &p.nick, right: &right, right_color: None, selected: sel, dim: false, indent: *depth as f32 * 16.0 })
                            .show(ui, id(("prod", &p.nick)))
                            .clicked()
                        {
                            open_p = Some(p.nick.clone());
                        }
                    }
                    TreeRow::Loading { depth } => {
                        ui.horizontal(|ui| {
                            ui.add_space(*depth as f32 * 16.0 + 10.0);
                            ui.label(egui::RichText::new(tr("Версии…")).font(kit::sans(T_META)).color(l.text3));
                        });
                    }
                    TreeRow::Version { at, depth } => {
                        let Some(st) = r.statuses.get(*at) else { return };
                        let (state, color) = if st.installed {
                            (tr("установлена"), Some(l.ok))
                        } else if st.downloaded {
                            (tr("скачана"), Some(l.accent))
                        } else if st.newer {
                            (tr("новее"), Some(l.warn))
                        } else {
                            ("", None)
                        };
                        let vsel = r.version.as_deref() == Some(st.release.version.as_str());
                        let indent = *depth as f32 * 16.0;
                        if (Row { glyph: icons::TAG, title: &st.release.version, sub: "", right: state, right_color: color, selected: vsel, dim: false, indent })
                            .show(ui, id(("ver", open_nick, &st.release.version)))
                            .clicked()
                        {
                            pick_v = Some(st.release.version.clone());
                        }
                    }
                    TreeRow::Refresh { depth } => {
                        ui.horizontal(|ui| {
                            ui.add_space(*depth as f32 * 16.0 + 8.0);
                            if kit::btn(tr("Версии с сайта")).small().ghost().icon(icons::REFRESH_CW).show(ui).clicked() {
                                refresh_v = Some(open_nick.to_string());
                            }
                        });
                    }
                });
            }
        });
        self.releases.tree = Some((key, tree));
        if let Some(k) = toggle
            && !self.releases.tree_open.remove(&k) {
                self.releases.tree_open.insert(k);
            }
        if let Some(n) = open_p {
            let key = format!("p:{n}");
            if self.releases.product.as_deref() == Some(n.as_str()) {
                if !self.releases.tree_open.remove(&key) {
                    self.releases.tree_open.insert(key);
                }
            } else {
                self.releases.tree_open.retain(|k| !k.starts_with("p:"));
                self.releases.tree_open.insert(key);
                self.open_product(ctx, &n, false);
                // picked in the tree: it is seen already, no scrolling to it
                self.releases.tree_seen = Some(n);
            }
        }
        if let Some(n) = refresh_v {
            self.open_product(ctx, &n, true);
        }
        if let Some(v) = pick_v {
            self.open_version(ctx, &v, false);
        }
        let Some(nick) = self.releases.product.clone() else {
            let mut c3 = widgets::card(ui, &fx, c);
            widgets::empty(&mut c3, c, icons::DOWNLOAD, tr("Выберите продукт и версию"), tr("Здесь — файлы для загрузки"));
            return;
        };

        // files of the version
        let mut u = widgets::card(ui, &fx, c);
        let Some(version) = self.releases.version.clone() else {
            widgets::empty(&mut u, c, icons::DOWNLOAD, tr("Выберите версию"), tr("Файлы версии, загрузка и установка"));
            return;
        };
        u.horizontal(|ui| {
            widgets::title(ui, &format!("{nick} {version}"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if kit::icon_btn(icons::REFRESH_CW, tr("Файлы с сайта")).small().enabled(self.releases.files_task.is_none()).show(ui).clicked() {
                    self.open_version(ctx, &version, true);
                }
            });
        });
        u.add_space(4.0);
        if self.releases.files_task.is_some() {
            widgets::progress_line(&mut u, id("files-p"), tr("Файлы"), "", None);
        }
        let work_running = self.releases.work.is_some();
        if let Some(t) = &self.releases.work
            && t.title != tr("вход") {
                let f = t.fraction();
                if widgets::progress_line(&mut u, id("work-p"), &t.title, &t.note(), (f > 0.0).then_some(f)) {
                    t.cancel();
                }
                u.add_space(6.0);
            }
        let status = self.releases.statuses.iter().find(|s| s.release.version == version).cloned();
        let kind = self.releases.product_kind(&nick);
        let n_chosen = self.releases.chosen.iter().filter(|c| **c).count();
        u.horizontal_wrapped(|ui| {
            if kit::btn(&trf("Скачать ({})", &[&n_chosen])).icon(icons::DOWNLOAD).solid().enabled(n_chosen > 0 && !work_running).tip(tr("Докачивается с места обрыва (.part); «Остановить» — прервать")).show(ui).clicked() {
                let chosen: Vec<FileEntry> = self.releases.files.iter().zip(&self.releases.chosen).filter(|(_, c)| **c).map(|(f, _)| f.clone()).collect();
                let (n, v) = (nick.clone(), version.clone());
                self.releases.work = self.loader_task(ctx, tr("загрузка"), move |a, r| {
                    let mut prog = |i: usize, total: usize, name: &str, done: u64, size: Option<u64>| {
                        r.note(format!("{}/{} {name} · {}", i + 1, total, kit::bytes(done)));
                        r.step(done, size.unwrap_or(0));
                    };
                    let done = a.download(&n, &v, &chosen, None, &mut prog, r.cancel_flag()).map_err(|e| e.to_string())?;
                    Ok(trf("Скачано файлов: {} в {}", &[&done.len(), &done.first().and_then(|p| p.parent()).map(|p| p.display().to_string()).unwrap_or_default()]))
                });
            }
            let can_install = kind == Kind::Config && status.as_ref().is_some_and(|s| s.downloaded) && !work_running;
            if kit::btn(tr("Установить в шаблоны")).icon(icons::PACKAGE).enabled(can_install).tip(tr("Распаковать 1cv8.efd в каталог шаблонов 1С (для создания базы и обновления)")).show(ui).clicked() {
                let (n, v) = (nick.clone(), version.clone());
                self.releases.work = self.loader_task(ctx, tr("установка"), move |a, r| {
                    let mut prog = |done: u64, total: u64, name: &str| {
                        r.note(name.to_string());
                        r.step(done, total);
                    };
                    let i = onec_releases::install::install(&a.store, &a.settings, kind, &n, &v, None, &mut prog, r.cancel_flag())?;
                    Ok(trf("{} ({}) установлена в {}", &[&i.name, &kind_label(kind), &i.templates]))
                });
            }
            if matches!(kind, Kind::Platform | Kind::Edt)
                && let Some(dir) = self.releases.loader.as_ref().and_then(|l| l.try_lock().ok()).and_then(|a| onec_releases::install::release_dir(&a.store, &a.settings, &nick, &version)) {
                    if kit::icon_btn(icons::FOLDER_OPEN, tr("Открыть папку загрузки")).show(ui).clicked() {
                        widgets::open_path(&dir);
                    }
                    let hint = onec_releases::install::hint(kind, &dir);
                    kit::tip(ui.label(egui::RichText::new(tr("как установить?")).font(kit::sans(T_META)).color(l.text3)), &hint);
                }
        });
        u.add_space(6.0);
        let mut section = String::new();
        egui::ScrollArea::vertical().id_salt("files").auto_shrink([false, false]).show(&mut u, |ui| {
            for (i, f) in self.releases.files.iter().enumerate() {
                if f.section != section {
                    section = f.section.clone();
                    if !section.is_empty() {
                        ui.add_space(6.0);
                        kit::section(ui, &section);
                    }
                }
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.releases.chosen[i], "");
                    ui.vertical(|ui| {
                        ui.add(egui::Label::new(egui::RichText::new(&f.title).font(kit::sans(T_SMALL)).color(l.text)).truncate());
                        ui.add(egui::Label::new(egui::RichText::new(&f.name).font(kit::sans(T_META)).color(l.text3)).truncate());
                    });
                });
            }
            if self.releases.files.is_empty() && self.releases.files_task.is_none() {
                widgets::note(ui, tr("Список файлов пуст."));
            }
        });
    }

    fn libraries(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, body: Rect) {
        let l = self.reader.look.clone();
        let fx = self.reader.fx.clone();
        let mut u = widgets::card(ui, &fx, body);
        widgets::note(&mut u, tr("Библиотеки — папки, где лежат скачанные релизы (как библиотеки Steam). Новые загрузки идут в библиотеку по умолчанию."));
        u.add_space(8.0);
        if self.releases.libs_task.is_some() {
            widgets::progress_line(&mut u, id("libs-p"), tr("Подсчёт"), "", None);
        }
        let mut make_default = None;
        egui::ScrollArea::vertical().id_salt("libs").max_height(body.height() - 200.0).auto_shrink([false, true]).show(&mut u, |ui| {
            for lib in &self.releases.libraries {
                ui.horizontal(|ui| {
                    kit::icon(ui.painter(), ui.cursor().min + vec2(8.0, 11.0), icons::HARD_DRIVE, 15.0, l.text2);
                    ui.add_space(22.0);
                    widgets::title(ui, &lib.name);
                    if lib.default {
                        kit::chip(ui, tr("по умолчанию"), l.accent);
                    } else if kit::btn(tr("Сделать основной")).small().ghost().show(ui).clicked() {
                        make_default = Some(lib.name.clone());
                    }
                    if !lib.exists {
                        kit::chip(ui, tr("нет папки"), l.bad);
                    }
                });
                widgets::kv(ui, tr("Папка"), &lib.path, 110.0);
                widgets::kv(ui, tr("Занято"), &trf("{} · релизов {} · свободно {}", &[&kit::bytes(lib.used), &lib.releases.len(), &kit::bytes(lib.free)]), 110.0);
                for r in lib.releases.iter().take(12) {
                    widgets::kv(ui, "", &format!("{} {} · {}", r.nick, r.version, kit::bytes(r.size)), 110.0);
                }
                ui.add_space(10.0);
            }
        });
        if let Some(n) = make_default {
            self.releases.libs_task = self.loader_task(ctx, tr("библиотеки"), move |a, _| {
                a.edit_settings(|s| onec_releases::library::set_default(s, &n))?;
                Ok(onec_releases::library::info(&a.settings))
            });
        }
        u.add_space(8.0);
        kit::section(&mut u, tr("НОВАЯ БИБЛИОТЕКА"));
        u.label(egui::RichText::new(tr("Имя")).font(kit::sans(T_META)).color(l.text3));
        u.add(egui::TextEdit::singleline(&mut self.releases.new_library.0).desired_width(260.0));
        widgets::path_field(&mut u, tr("Папка"), &mut self.releases.new_library.1, Pick::Folder, "/mnt/disk/1C_releases");
        if kit::btn(tr("Добавить библиотеку")).icon(icons::PLUS).show(&mut u).clicked() {
            let (n, p) = self.releases.new_library.clone();
            self.releases.new_library = Default::default();
            self.releases.libs_task = self.loader_task(ctx, tr("библиотеки"), move |a, _| {
                a.edit_settings(|s| onec_releases::library::add(s, &n, &p))?;
                Ok(onec_releases::library::info(&a.settings))
            });
        }
        let _ = PathBuf::new();
    }
}
