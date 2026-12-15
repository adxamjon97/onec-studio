//! ExternalAppStarting: starting an external program (`КомандаСистемы`, `ЗапуститьПриложение`...).
use super::{find_method::mark_calls, Rule};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "ExternalAppStarting", kind: "SECURITY_HOTSPOT", severity: "MAJOR", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let names = [
        "КомандаСистемы", "System", "ЗапуститьСистему", "RunSystem", "ЗапуститьПриложение", "RunApp",
        "НачатьЗапускПриложения", "BeginRunningApplication", "ЗапуститьПриложениеАсинх", "RunAppAsync",
        "ЗапуститьПрограмму", "ОткрытьПроводник", "ОткрытьФайл",
    ];
    mark_calls(m, r, &names, true, true, "Проверьте запуск внешнего приложения")
}
