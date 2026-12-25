//! CodeAfterAsyncCall: code that runs right after `ПоказатьВопрос(...)`, `НачатьПомещениеФайла(...)` and
//! other asynchronous calls, before the user answers: it does not see the result.
use super::Rule;
use crate::module::{ancestors, is_name, is_statement};
use crate::{Diagnostic, Module};
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "CodeAfterAsyncCall", kind: "CODE_SMELL", severity: "MAJOR", default_on: false, check };

const ASYNC: &[&str] = &[
    "ПоказатьВопрос", "ShowQueryBox", "ПоказатьЗначение", "ShowValue", "ПоказатьПредупреждение", "ShowMessageBox",
    "ПоказатьВводДаты", "ShowInputDate", "ПоказатьВводЗначения", "ShowInputValue", "ПоказатьВводСтроки", "ShowInputString",
    "ПоказатьВводЧисла", "ShowInputNumber", "НачатьУстановкуВнешнейКомпоненты", "BeginInstallAddIn",
    "НачатьУстановкуРасширенияРаботыСФайлами", "BeginInstallFileSystemExtension",
    "НачатьУстановкуРасширенияРаботыСКриптографией", "BeginInstallCryptoExtension",
    "НачатьПодключениеРасширенияРаботыСКриптографией", "BeginAttachingCryptoExtension",
    "НачатьПодключениеРасширенияРаботыСФайлами", "BeginAttachingFileSystemExtension", "НачатьПомещениеФайла", "BeginPutFile",
    "НачатьКопированиеФайла", "BeginCopyingFile", "НачатьПеремещениеФайла", "BeginMovingFile", "НачатьПоискФайлов",
    "BeginFindingFiles", "НачатьУдалениеФайлов", "BeginDeletingFiles", "НачатьСозданиеКаталога", "BeginCreatingDirectory",
    "НачатьПолучениеКаталогаВременныхФайлов", "BeginGettingTempFilesDir", "НачатьПолучениеКаталогаДокументов",
    "BeginGettingDocumentsDir", "НачатьПолучениеРабочегоКаталогаДанныхПользователя", "BeginGettingUserDataWorkDir",
    "НачатьПолучениеФайлов", "BeginGettingFiles", "НачатьПомещениеФайлов", "BeginPuttingFiles",
    "НачатьЗапросРазрешенияПользователя", "BeginRequestingUserPermission", "НачатьЗапускПриложения", "BeginRunningApplication",
];

fn is_method(n: Node) -> bool {
    matches!(n.kind(), "procedure_definition" | "function_definition")
}

/// The statements of the same block after `stmt`, on later lines.
fn following(stmt: Node) -> Vec<Node> {
    let line = stmt.end_position().row;
    let mut out = Vec::new();
    let mut s = stmt.next_sibling();
    while let Some(x) = s {
        if is_statement(x.kind()) {
            if x.start_position().row > line {
                out.push(x);
            }
        } else if !(x.is_extra() || x.kind() == ";") {
            break;
        }
        s = x.next_sibling();
    }
    out
}

/// Does code run after this statement (in its block, or after the statement around it)?
fn code_after(stmt: Node) -> bool {
    let next = following(stmt);
    match next.first().map(|n| n.kind()) {
        Some("return_statement") => return false,
        Some("break_statement") => {}
        Some(_) => return true,
        None => {}
    }
    match ancestors(stmt).find(|a| is_statement(a.kind()) || is_method(*a)) {
        Some(p) if !is_method(p) => code_after(p),
        _ => false,
    }
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for c in m.of_kind(&["method_call"]) {
        if c.prev_sibling().is_some_and(|p| p.kind() == ".") || !ancestors(c).any(is_method) {
            continue;
        }
        let Some(name) = c.child_by_field_name("name").map(|x| m.src(x)) else { continue };
        if !is_name(name, ASYNC) {
            continue;
        }
        if let Some(stmt) = ancestors(c).find(|a| is_statement(a.kind())) {
            if code_after(stmt) {
                out.push(r.node(m, c, &format!("Проверьте корректность выполнения кода после асинхронного метода <{name}>")));
            }
        }
    }
    out
}
