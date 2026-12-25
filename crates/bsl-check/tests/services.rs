//! WrongHttpServiceHandler / WrongWebServiceHandler on the service modules of the BSL LS test metadata
//! (tests/bslls-meta/designer, see NOTICE.md): the same findings as the BSL LS tests.
use bsl_check::Module;

/// (line, column) of a range end.
type Pos = (usize, usize);

fn run(rel: &str, key: &str) -> Vec<(String, (Pos, Pos))> {
    let path = format!("{}/tests/bslls-meta/designer/{rel}", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap();
    let m = Module::parse(path, &text);
    let mut v: Vec<_> = bsl_check::check(&m, &[key.to_string()]).into_iter().filter(|d| d.code == key).map(|d| (d.message, d.range)).collect();
    v.sort();
    v
}

#[test]
fn http_service() {
    let got = run("HTTPServices/HTTPСервис1/Ext/Module.bsl", "WrongHttpServiceHandler");
    let s = "HTTPService.HTTPСервис1.URLTemplate";
    let mut want = vec![
        (format!("Создайте функцию-обработчик \"URLTemplate1GET\" или исправьте некорректный обработчик http-сервиса \"{s}.URLTemplate1.Method.GET\""), ((0, 0), (0, 1))),
        (format!("Задайте обработчик http-сервиса \"{s}.URLTemplate_НеверныеОбработчики.Method.GET\""), ((0, 0), (0, 1))),
        (
            format!("Задайте всего один параметр у обработчика \"URLTemplate_НеверныеОбработчики_POST\" для http-сервиса \"{s}.URLTemplate_НеверныеОбработчики.Method.POST\""),
            ((16, 8), (16, 44)),
        ),
    ];
    want.sort();
    assert_eq!(got, want);
}

#[test]
fn web_service() {
    let got = run("WebServices/WebСервис1/Ext/Module.bsl", "WrongWebServiceHandler");
    let mut want = vec![
        ("Создайте функцию-обработчик \"НесуществующийОбработчик1\" или исправьте некорректный обработчик операции \"ОперацияСНесуществующимОбработчиком\" web-сервиса \"WebСервис1\"".to_string(), ((0, 0), (0, 1))),
        ("Задайте обработчик операции \"ОперацияБезОбработчика\" web-сервиса \"WebСервис1\"".to_string(), ((0, 0), (0, 1))),
    ];
    want.sort();
    assert_eq!(got, want);
}
