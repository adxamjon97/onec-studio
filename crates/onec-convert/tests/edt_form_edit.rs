//! ED-5b: a form of an EDT project read as Form.xml for the form editor and written back.
use std::path::Path;

#[test]
fn edt_form_comes_back_as_it_was() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tool-edt/src");
    let rel = "ExternalDataProcessors/Tool1C/Forms/Форма/Form.form";
    let orig = std::fs::read(src.join(rel)).unwrap();
    let xml = onec_convert::api::edt_form_xml(&src, rel).unwrap();
    assert!(xml.contains("<Form ") && xml.contains("<ChildItems>"));
    let back = onec_convert::api::edt_form_from_xml(&src, rel, &xml).unwrap();
    let (a, b) = (String::from_utf8_lossy(&orig), String::from_utf8_lossy(&back));
    if a != b {
        let d = a.lines().zip(b.lines()).position(|(x, y)| x != y);
        panic!("Form.form изменился: строка {:?}\n{:?}\n{:?}", d, d.map(|i| a.lines().nth(i)), d.map(|i| b.lines().nth(i)));
    }
}

