//! UsingModalWindows: modal calls (`Вопрос`, `Предупреждение`...) where the configuration forbids modality.
use super::Rule;
use crate::{config, Diagnostic, Module};

pub static RULE: Rule = Rule { key: "UsingModalWindows", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };

/// The modal method (lower case) and what to call instead.
const PAIRS: &[(&str, &str)] = &[
    ("вопрос", "ПоказатьВопрос"),
    ("doquerybox", "ShowQueryBox"),
    ("открытьформумодально", "ОткрытьФорму"),
    ("openformmodal", "OpenForm"),
    ("открытьзначение", "ПоказатьЗначение"),
    ("openvalue", "ShowValue"),
    ("предупреждение", "ПоказатьПредупреждение"),
    ("domessagebox", "ShowMessageBox"),
    ("ввестидату", "ПоказатьВводДаты"),
    ("inputdate", "ShowInputDate"),
    ("ввестизначение", "ПоказатьВводЗначения"),
    ("inputvalue", "ShowInputValue"),
    ("ввестистроку", "ПоказатьВводСтроки"),
    ("inputstring", "ShowInputString"),
    ("ввестичисло", "ПоказатьВводЧисла"),
    ("inputnumber", "ShowInputNumber"),
    ("установитьвнешнююкомпоненту", "НачатьУстановкуВнешнейКомпоненты"),
    ("installaddin", "BeginInstallAddIn"),
    ("установитьрасширениеработысфайлами", "НачатьУстановкуРасширенияРаботыСФайлами"),
    ("installfilesystemextension", "BeginInstallFileSystemExtension"),
    ("установитьрасширениеработыскриптографией", "НачатьУстановкуРасширенияРаботыСКриптографией"),
    ("installcryptoextension", "BeginInstallCryptoExtension"),
    ("поместитьфайл", "НачатьПомещениеФайла"),
    ("putfile", "BeginPutFile"),
];

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    if config::property(&m.path, "ModalityUseMode").is_some_and(|v| v.eq_ignore_ascii_case("Use")) {
        return vec![];
    }
    let mut out = Vec::new();
    for n in m.of_kind(&["method_call"]) {
        if n.prev_sibling().is_some_and(|p| p.kind() == ".") {
            continue;
        }
        let Some(name) = n.child_by_field_name("name") else { continue };
        let name = m.src(name);
        if let Some((_, instead)) = PAIRS.iter().find(|(k, _)| *k == name.to_lowercase()) {
            out.push(r.node(m, n, format!("Вместо модального метода `{name}` необходимо использовать `{instead}`")));
        }
    }
    out
}
