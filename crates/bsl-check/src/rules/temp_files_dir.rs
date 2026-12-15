//! TempFilesDir: `КаталогВременныхФайлов()` (use `ПолучитьИмяВременногоФайла`).
use super::{find_method::mark_calls, Rule};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "TempFilesDir", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    mark_calls(m, r, &["КаталогВременныхФайлов", "TempFilesDir"], true, false, "Не рекомендуемый вызов функции КаталогВременныхФайлов()")
}
