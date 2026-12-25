//! BadWords and ReservedParameterNames with their settings (own process: the settings are global).
use bsl_check::settings::{set, Settings};
use bsl_check::Module;

#[test]
fn bad_words_and_reserved_parameter_names() {
    set(Settings::from_json(r#"{"diagnostics":{"parameters":{"BadWords":{"badWords":"лотус|шмотус","findInComments":false},"ReservedParameterNames":{"reservedWords":"ВидГруппыФормы|Параметр"}}}}"#).unwrap());
    let text = "// лотус в комментарии\nПроцедура А(ВидГруппыФормы, П, параметр)\n\tX = \"Лотус\"; // шмотус\nКонецПроцедуры\n";
    let m = Module::parse("m.bsl", text);
    let d = bsl_check::check(&m, &["BadWords".to_string(), "ReservedParameterNames".to_string()]);
    let bad: Vec<_> = d.iter().filter(|d| d.code == "BadWords").map(|d| d.range).collect();
    assert_eq!(bad, vec![((2, 6), (2, 11)), ((2, 17), (2, 23))], "{d:?}");
    let res: Vec<_> = d.iter().filter(|d| d.code == "ReservedParameterNames").map(|d| d.message.clone()).collect();
    assert_eq!(res.len(), 2, "{res:?}");
}
