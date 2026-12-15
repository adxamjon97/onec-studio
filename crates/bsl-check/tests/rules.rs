use bsl_check::parse_errors;

fn codes(src: &str) -> Vec<&'static str> {
    parse_errors(src).into_iter().map(|d| d.code).collect()
}

#[test]
fn clean_module() {
    assert!(codes("Процедура П()\n\tА = 1;\nКонецПроцедуры\n").is_empty());
}

#[test]
fn parse_error() {
    assert_eq!(codes("Процедура П()\n\tЕсли А Тогда\nКонецПроцедуры\n"), ["ParseError"]);
}
