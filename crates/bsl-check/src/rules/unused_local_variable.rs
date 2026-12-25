//! UnusedLocalVariable: a variable (module `Перем`, local `Перем`, or one created by assignment)
//! that is only ever assigned.
use super::Rule;
use crate::module::{ancestors, is_definition, kids, var_refs};
use crate::{Diagnostic, Module};
use std::collections::HashSet;
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "UnusedLocalVariable", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };

/// Properties of a managed form that its module sets by name (`Заголовок = "..."`).
const FORM_PROPERTIES: &[&str] = &[
    "Заголовок", "Title", "АвтоЗаголовок", "AutoTitle", "ТолькоПросмотр", "ReadOnly", "ТекущийЭлемент", "CurrentItem",
    "Модифицированность", "Modified", "КлючУникальности", "UniqueKey", "ВладелецФормы", "FormOwner",
    "ЗакрыватьПриВыборе", "CloseOnChoice", "ЗакрыватьПриЗакрытииВладельца", "CloseOnOwnerClose",
    "РежимОткрытияОкна", "WindowOpeningMode", "РежимВыбора", "ChoiceMode", "МножественныйВыбор", "MultipleChoice",
    "ПоложениеКоманднойПанели", "CommandBarLocation", "Ширина", "Width", "Высота", "Height",
    "ОтображениеСостояния", "StatusPresentation", "ПоложениеЗаголовка", "TitleLocation", "Подсказка", "ToolTip",
    "Доступность", "Enabled", "Видимость", "Visible", "ЦветФона", "BackColor", "ЦветТекста", "TextColor", "Шрифт", "Font",
    "АвтоматическоеСохранениеДанныхВНастройках", "AutoSaveDataInSettings", "СохраняемыеДанныеВНастройках",
    "ВариантМасштаба", "ScalingMode", "Масштаб", "Scale", "ИспользоватьДляВыбора", "ПутьКДаннымЗаголовка",
    "ПредупреждениеПриЗакрытии", "ПроверкаЗаполненияВыполнена", "ЦелевойЭлементЗаполнения",
];

fn in_method(n: Node) -> Option<Node> {
    ancestors(n).find(|a| matches!(a.kind(), "procedure_definition" | "function_definition"))
}

/// The variable of `Для Имя = 1 По ...` (assigned by the loop).
fn loop_var(n: Node) -> bool {
    n.kind() == "identifier" && n.parent().is_some_and(|p| p.kind() == "for_statement" && {
        let mut c = p.walk();
        let first = p.named_children(&mut c).find(|k| k.kind() == "identifier");
        first == Some(n)
    })
}

fn used(m: &Module, scope: Node, name: &str) -> bool {
    var_refs(m, scope, name).iter().any(|r| !is_definition(*r) && !loop_var(*r))
}

/// A method where `name` is its own (a parameter or a local `Перем`), so a module variable is hidden there.
fn own_name(m: &Module, f: Node, name: &str) -> bool {
    let low = name.to_lowercase();
    let mut c = f.walk();
    let params = f.child_by_field_name("parameters").map(|p| p.named_children(&mut c).filter_map(|x| x.child_by_field_name("name")).any(|n| m.src(n).to_lowercase() == low)).unwrap_or(false);
    params || m.of_kind(&["var_statement"]).into_iter().filter(|v| v.start_byte() >= f.start_byte() && v.end_byte() <= f.end_byte()).any(|v| {
        let mut c = v.walk();
        let found = v.children_by_field_name("var_name", &mut c).any(|n| m.src(n).to_lowercase() == low);
        found
    })
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let root = m.tree.root_node();
    let mut out = Vec::new();
    let msg = |n: &str| format!("Удалите неиспользуемую переменную {n}");
    // Module variables.
    let mut module_vars: HashSet<String> = HashSet::new();
    for d in m.of_kind(&["var_definition"]) {
        if in_method(d).is_some() {
            continue;
        }
        for spec in kids(d).into_iter().filter(|k| k.kind() == "variable_spec") {
            let Some(name) = spec.child_by_field_name("name") else { continue };
            let export = spec.child_by_field_name("export").is_some()
                || spec.next_sibling().is_some_and(|s| s.kind() == "EXPORT_KEYWORD");
            let key = m.src(name).to_lowercase();
            if !module_vars.insert(key) || export {
                continue;
            }
            let n = m.src(name);
            let seen = var_refs(m, root, n).into_iter().any(|r| {
                !is_definition(r) && !loop_var(r) && in_method(r).map_or(true, |f| !own_name(m, f, n))
            });
            if !seen {
                out.push(r.node(m, name, msg(m.src(name))));
            }
        }
    }
    // A form's attributes are assigned in its module like variables (BSL LS knows them from the form).
    let mut form: HashSet<String> = HashSet::new();
    if super::module_type(&m.path) == super::ModuleType::Form {
        form.extend(crate::config::form_attributes(&m.path).iter().cloned());
        form.extend(FORM_PROPERTIES.iter().map(|p| p.to_lowercase()));
    }
    // Local variables of methods, declared or created by assignment.
    for f in m.methods() {
        let mut known: HashSet<String> = module_vars.clone();
        known.extend(form.iter().cloned());
        for p in f.params() {
            if let Some(n) = p.child_by_field_name("name") {
                known.insert(m.src(n).to_lowercase());
            }
        }
        let mut cands: Vec<Node> = Vec::new();
        let mut stack = vec![f.0];
        let mut nodes = Vec::new();
        while let Some(x) = stack.pop() {
            nodes.push(x);
            let mut c = x.walk();
            let ks: Vec<Node> = x.named_children(&mut c).collect();
            stack.extend(ks.into_iter().rev());
        }
        for x in nodes {
            let name = if x.kind() == "var_statement" {
                let mut c = x.walk();
                let names: Vec<Node> = x.children_by_field_name("var_name", &mut c).collect();
                for n in names {
                    if known.insert(m.src(n).to_lowercase()) {
                        cands.push(n);
                    }
                }
                continue;
            } else if x.kind() == "identifier" && (is_definition(x) || loop_var(x)) {
                x
            } else {
                continue;
            };
            if known.insert(m.src(name).to_lowercase()) {
                cands.push(name);
            }
        }
        for n in cands {
            if !used(m, f.0, m.src(n)) {
                out.push(r.node(m, n, msg(m.src(n))));
            }
        }
    }
    // Variables created by assignment in the module body.
    let mut known = module_vars;
    let mut body: Vec<Node> = Vec::new();
    let mut stack = vec![root];
    while let Some(x) = stack.pop() {
        if matches!(x.kind(), "procedure_definition" | "function_definition") {
            continue;
        }
        if x.kind() == "identifier" && is_definition(x) {
            body.push(x);
        }
        let mut c = x.walk();
        let ks: Vec<Node> = x.named_children(&mut c).collect();
        stack.extend(ks.into_iter().rev());
    }
    for n in body {
        if known.insert(m.src(n).to_lowercase()) && !used(m, root, m.src(n)) {
            out.push(r.node(m, n, msg(m.src(n))));
        }
    }
    out.sort_by_key(|d| d.range);
    out
}
