//! Frame times of the window (STUDIO_FRAMES=1): the log it prints, the verdict of `scripts/frames/summary.sh`,
//! and the check of the window itself in a container (`scripts/frames-test.sh`, ignored: it needs podman and
//! its images; `cargo test -p onestudio --test frames -- --ignored`).

use std::path::{Path, PathBuf};
use std::process::Command;

/// The limit of one frame of the UI code after the start, ms (as `FRAMES_MAX_MS` of the script).
const MAX_MS: f64 = 50.0;

/// What the log of one run of the window says.
#[derive(Debug, Default, PartialEq)]
struct Frames {
    first_ms: Option<f64>,
    /// Slow frames (over 8 ms): their time, the step of the scenario (`start` before the first mark) and the
    /// limit of that step when it has its own (`== step: magic limit=150`).
    slow: Vec<(f64, String, Option<f64>)>,
    /// Checks of a module in the editor, ms.
    checks: Vec<f64>,
}

impl Frames {
    fn parse(log: &str) -> Frames {
        let mut f = Frames::default();
        let (mut step, mut limit) = ("start".to_string(), None);
        let num = |s: &str| s.split_whitespace().next().and_then(|x| x.parse::<f64>().ok());
        for line in log.lines() {
            if let Some(r) = line.strip_prefix("== step: ") {
                let mut w = r.split_whitespace();
                step = w.next().unwrap_or_default().to_string();
                limit = w.next().and_then(|x| x.strip_prefix("limit=")).and_then(|x| x.parse().ok());
            } else if let Some(r) = line.strip_prefix("slow frame: ") {
                if let Some(ms) = num(r) {
                    f.slow.push((ms, step.clone(), limit));
                }
            } else if let Some(r) = line.strip_prefix("first frame: ") {
                f.first_ms = num(r);
            } else if let Some(r) = line.strip_prefix("module check: ") {
                f.checks.extend(num(r));
            }
        }
        f
    }

    /// Frames over the limit of their step (`max` unless the step has its own) after the start: what the test
    /// fails on (start-up and the closing are not counted).
    fn over(&self, max: f64) -> Vec<(f64, &str)> {
        self.slow
            .iter()
            .filter(|(ms, st, lim)| *ms > lim.unwrap_or(max) && st != "start" && st != "end")
            .map(|(ms, st, _)| (*ms, st.as_str()))
            .collect()
    }
}

const SAMPLE: &str = "first frame: 412 ms after start
slow frame: 180.2 ms in bases
slow frame: 9.5 ms in bases
== step: warm
slow frame: 12.0 ms in bases
== step: scroll
slow frame: 61.3 ms in bases
== step: magic limit=150
slow frame: 99.0 ms in bases
module check: 230.4 ms, 6803 lines, 120 findings
== step: end
slow frame: 99.0 ms in bases
VmRSS: 151234 kB
";

#[test]
fn frames_log_parsed_by_steps() {
    let f = Frames::parse(SAMPLE);
    assert_eq!(f.first_ms, Some(412.0));
    assert_eq!(f.checks, [230.4]);
    assert_eq!(f.slow.len(), 6);
    assert_eq!(f.slow[0], (180.2, "start".to_string(), None));
    assert_eq!(f.slow[4], (99.0, "magic".to_string(), Some(150.0)));
    // the start-up frame and the closing one are not counted, the slow scroll is; «magic» has its own limit
    assert_eq!(f.over(MAX_MS), [(61.3, "scroll")]);
    assert!(f.over(100.0).is_empty());
    assert_eq!(Frames::parse(&SAMPLE.replace(" limit=150", "")).over(MAX_MS), [(61.3, "scroll"), (99.0, "magic")]);
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn has_bash() -> bool {
    cfg!(unix) && Command::new("bash").arg("-c").arg("command -v awk column >/dev/null").status().is_ok_and(|s| s.success())
}

/// The shell verdict agrees with the parser above: the same sample fails at 50 ms and passes at 100 ms.
#[test]
fn summary_script_fails_on_slow_frame() {
    if !has_bash() {
        eprintln!("пропущено: нет bash, awk или column");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("bases.log"), SAMPLE).unwrap();
    let run = |max: &str, scenarios: &[&str]| {
        Command::new("bash")
            .arg(root().join("scripts/frames/summary.sh"))
            .arg(max)
            .arg(dir.path())
            .args(scenarios)
            .output()
            .unwrap()
    };
    let o = run("50", &["bases"]);
    let text = String::from_utf8_lossy(&o.stdout).to_string();
    assert!(!o.status.success(), "{text}");
    assert!(text.contains("61.3 ms на шаге scroll (предел 50)"), "{text}");
    assert!(!text.contains("на шаге magic"), "{text}");
    assert!(text.contains("первый кадр 412"), "{text}");
    assert!(run("100", &["bases"]).status.success());
    // a scenario without its log is a failure, not a pass
    assert!(!run("100", &["bases", "nope"]).status.success());
    let tsv = std::fs::read_to_string(dir.path().join("summary.tsv")).unwrap();
    assert!(tsv.contains("bases\tscroll\t1\t61.3") && tsv.contains("bases\tmagic\t1\t99.0"), "{tsv}");
}

/// The window in a container on big synthetic data; skipped with a message when podman or its images are missing.
#[test]
#[ignore = "окно в контейнере podman: минуты; cargo test --test frames -- --ignored"]
fn window_frames_in_container() {
    if !has_bash() {
        eprintln!("пропущено: нет bash");
        return;
    }
    let out = std::env::var_os("FRAMES_OUT").map(PathBuf::from).unwrap_or_else(|| root().join("tmp/frames"));
    let st = Command::new("bash")
        .arg(root().join("scripts/frames-test.sh"))
        .arg(&out)
        .env("FRAMES_MAX_MS", MAX_MS.to_string())
        .status()
        .expect("scripts/frames-test.sh");
    if st.code() == Some(77) {
        eprintln!("пропущено: нет podman или образов (см. вывод scripts/frames-test.sh)");
        return;
    }
    for s in ["bases", "releases", "editor"] {
        let log = std::fs::read_to_string(out.join(format!("{s}.log"))).unwrap_or_default();
        let f = Frames::parse(&log);
        assert!(log.contains("== step: end"), "{s}: сценарий не дошёл до конца");
        assert!(f.over(MAX_MS).is_empty(), "{s}: кадры дольше {MAX_MS} мс: {:?}", f.over(MAX_MS));
    }
    assert!(st.success(), "scripts/frames-test.sh: {st}");
}

/// A module like the one of `scripts/frames/gen.sh`: `procs` functions with work for «Magic».
fn big_module(procs: usize) -> String {
    let mut s = String::from("#Область ПрограммныйИнтерфейс\n\n");
    for p in 1..=procs {
        s += &format!(
            "// Расчёт номер {p}\nФункция Расчет{p}(Документ, Коэффициент = 1) Экспорт\nИтог = 0;\n    если Документ = Неопределено тогда\n  Возврат 0;\n    конецесли;\n\tДля Каждого Строка Из Документ.Товары Цикл\n\t\tИтог=Итог+Строка.Сумма*Коэффициент;\n\t  Если Строка.Количество > 10 Тогда\n\tИтог = Итог - 1 ;\n\t  КонецЕсли;\n\tКонецЦикла;\n\tЗапрос = Новый Запрос(\"ВЫБРАТЬ Т.Ссылка ИЗ Справочник.Товары КАК Т ГДЕ Т.Код = &Код\");\n\tЗапрос.УстановитьПараметр(\"Код\",{p});\n\tВозврат Итог;\nКонецФункции\n\n"
        );
    }
    s + "#КонецОбласти\n"
}

/// «Magic» and the check after it on a module of ~6800 lines, without the window: the times go to the report
/// (`-- --ignored --nocapture`). The window shows the same as «module check» lines and the frame of the click.
#[test]
#[ignore = "замер: cargo test --release --test frames -- --ignored --nocapture"]
fn magic_and_recheck_times() {
    let text = big_module(400);
    let lines: Vec<&str> = text.split('\n').collect();
    let rules = onec_reader_ui::settings::Settings::default().fmt_rules();
    let t = std::time::Instant::now();
    let check0 = onec_convert::api::check_module("CommonModules/Big/Ext/Module.bsl", &text);
    let first = t.elapsed();
    let t = std::time::Instant::now();
    let new = onec_1cd::format::format(&lines, &rules).join("\n");
    let magic = t.elapsed();
    let t = std::time::Instant::now();
    let check1 = onec_convert::api::check_module("CommonModules/Big/Ext/Module.bsl", &new);
    let again = t.elapsed();
    eprintln!(
        "{} строк: проверка {:.0} мс ({} замечаний), Magic {:.0} мс, проверка после Magic {:.0} мс ({} замечаний)",
        lines.len(), first.as_secs_f64() * 1e3, check0.len(), magic.as_secs_f64() * 1e3, again.as_secs_f64() * 1e3, check1.len()
    );
    assert_ne!(new, text, "Magic ничего не выровнял");
    assert!(check1.len() < check0.len(), "после Magic замечаний не меньше");
}

/// What one frame of the editor costs on a big module, without the window: colouring the text (before ST-24 in
/// every frame), taking it from the cache (now) and laying it out (egui keeps the result while the text is the same).
#[test]
#[ignore = "замер: cargo test --release --test frames -- --ignored --nocapture"]
fn editor_layout_times() {
    use eframe::egui::{self, Color32, FontId};
    use onec_reader_ui::editor::{ColoredCache, Palette, colored};
    let text = big_module(400);
    let c = Color32::GRAY;
    let pal = Palette { keyword: c, string: c, comment: c, number: c, directive: c, name: c, punct: c, brackets: Some([c; 3]) };
    let font = FontId::monospace(13.0);
    let ms = |t: std::time::Instant| t.elapsed().as_secs_f64() * 1e3;
    let ctx = egui::Context::default();
    let mut cache = ColoredCache::default();
    for i in 0..4 {
        let _ = ctx.run_ui(Default::default(), |ui| {
            let t = std::time::Instant::now();
            let _ = colored(&text, &pal, &font);
            let full = ms(t);
            let t = std::time::Instant::now();
            let job = (*cache.get(&text, &pal, &font)).clone();
            let cached = ms(t);
            let t = std::time::Instant::now();
            let g = ui.fonts_mut(|f| f.layout_job(job));
            eprintln!("кадр {i}: цвета заново {full:.1} мс, из кэша {cached:.1} мс, раскладка {:.1} мс ({} строк)", ms(t), g.rows.len());
        });
    }
    // the cache gives the same text, and a new one when the text changes
    let a = cache.get(&text, &pal, &font);
    assert_eq!(*a, colored(&text, &pal, &font));
    assert!(!std::sync::Arc::ptr_eq(&a, &cache.get("Возврат 1;", &pal, &font)));
}
