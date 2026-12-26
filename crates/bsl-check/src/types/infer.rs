//! The types of expressions and variables through the methods of a `//@strict-types` module, and what
//! 1C:EDT's strict typing reports about them (the checks of 1C:Code style V8 `strict.check` and the type
//! checks of EDT itself). One pass over the module gives the findings of all the `Strict*` rules.
//!
//! The pass goes through each method top to bottom: a variable has the type of its last assignment, a
//! parameter the type of its description, a branch does not undo what it assigned. A type the check does
//! not know (a defined type, an external object) fits everything: no finding is made on a guess. A form module
//! sees its form (`ЭтаФорма`, the attributes, `Элементы`) as its form file describes it.
use super::docs::{self, TypedDoc};
use super::form::{self, Form, Raw};
use super::meta::{self, Meta, Role};
use super::platform;
use super::{canon, meet, Ty, TySet};
use crate::module::{kids, named, Method};
use crate::Module;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::sync::Arc;
use tree_sitter::Node;

/// What a check found: its rule, where (bytes), what.
#[derive(Clone, Debug)]
pub struct Finding {
    pub rule: &'static str,
    pub at: (usize, usize),
    pub msg: String,
}

pub const VARIABLE_VALUE_TYPE: &str = "StrictVariableValueType";
pub const STATEMENT_TYPE_CHANGE: &str = "StrictStatementTypeChange";
pub const FUNCTION_RETURN_VALUE_TYPE: &str = "StrictFunctionReturnValueType";
pub const INVOCATION_PARAMETER_TYPE: &str = "StrictInvocationParameterTypeIntersect";
pub const PARAMETER_COUNT: &str = "StrictInvocationParameterCount";
pub const TYPED_VALUE_TO_UNTYPED_COLLECTION: &str = "StrictTypedValueAddingToUntypedCollection";
pub const STRUCTURE_CONSTRUCTOR_VALUE_TYPE: &str = "StrictStructureConstructorValueType";
pub const STRUCTURE_KEY_MODIFICATION: &str = "StrictStructureKeyModification";
pub const METHOD_NOT_FOUND: &str = "StrictDynamicAccessMethodNotFound";
pub const PROPERTY_NOT_FOUND: &str = "StrictPropertyNotFound";
pub const DOC_FIELD_TYPE: &str = "StrictDocCommentFieldType";
pub const CONSTRUCTOR_RETURN_SECTION: &str = "StrictConstructorFunctionReturnSection";
pub const METADATA_OBJECT_NOT_FOUND: &str = "StrictMetadataObjectNotFound";
pub const UNDEFINED_ACCESS: &str = "StrictUndefinedValueAccess";
pub const PROPERTY_VALUE_TYPE: &str = "StrictPropertyValueType";

/// A method of this module as the calls see it.
#[derive(Clone)]
struct Sig {
    params: Vec<(String, TySet, bool)>,
    returns: TySet,
    function: bool,
    /// The parameters (by position) the method assigns without `Знач`: the variable passed gets a new value.
    outs: Vec<bool>,
}

#[derive(Clone, Default)]
struct Var {
    ty: TySet,
    /// The type the description or a comment gives: assignments must fit it.
    declared: Option<TySet>,
    /// `Перем Х;` in the method: where, and whether a value was ever given.
    decl: Option<(usize, usize)>,
    assigned: bool,
    /// The value came from outside (a parameter, a function): its structure keys are not ours to change.
    external: bool,
    /// Checked against `Неопределено` (in a condition) since its last assignment.
    narrowed: bool,
    is_param: bool,
    /// The function returns this variable: the type of its description.
    returned: Option<TySet>,
    /// An untyped collection was already reported.
    told: bool,
    /// The variables passed to the call that gave the value (`Модуль = МодульПодключения(Подключение)`).
    made_from: Vec<String>,
    /// A string built in this method from literals (`Текст = "ВЫБРАТЬ ..."; Текст = Текст + "..."`): its value,
    /// for a query text given later (`Запрос.Текст = Текст`, `Новый Запрос(Текст)`). Not known after a branch
    /// that changes it, in a loop that changes it, or once it is passed to a method (it may change there).
    text: Option<String>,
}

struct Pass<'a> {
    m: &'a Module,
    meta: Option<Arc<Meta>>,
    /// The module of an object (`Catalogs/X/Ext/ObjectModule.bsl`): its type, for `ЭтотОбъект` and its attributes.
    this: Option<String>,
    /// A form module: `ЭтаФорма` (with the attributes and `Элементы` as its fields), from the form file.
    form: Option<Ty>,
    /// The method being gone through sees the form (not `&НаСервереБезКонтекста`).
    form_on: bool,
    sigs: HashMap<String, Sig>,
    out: Vec<Finding>,
    vars: HashMap<String, Var>,
    /// `X = Истина` / `X <> Ложь` where X is surely Булево: byte ranges (CompareWithBoolean).
    bools: Vec<(usize, usize)>,
    /// `Строка(Х)` where Х is surely a Дата or a Число: (bytes of the call, the type).
    strings: Vec<(usize, usize, String)>,
    /// Uses of platform members: (byte range of the name, owner types; empty for a global method, "Новый" for a
    /// constructor, name) - UnavailableMemberCall.
    uses: Vec<Use>,
    /// The function being gone through: its description of the return value.
    returns: Option<(TySet, bool)>,
    /// The variables of the module (`Перем Х;` outside the methods): any method may change them.
    module_vars: std::collections::HashSet<String>,
}

/// A use of a platform member: (start byte, end byte, owner types, name).
pub type Use = (usize, usize, Vec<String>, String);

/// What one pass over a module gives.
#[derive(Default)]
pub struct Out {
    pub findings: Vec<Finding>,
    pub bools: Vec<(usize, usize)>,
    pub strings: Vec<(usize, usize, String)>,
    pub uses: Vec<Use>,
}

/// The last module analysed on a thread: (address, hash of the text and path, findings).
type Cached = (usize, usize, Rc<Vec<Finding>>);

/// The findings of a module (empty unless it is marked `//@strict-types`); one pass per module, shared by
/// the rules.
pub fn analyze(m: &Module) -> Rc<Vec<Finding>> {
    thread_local! {
        static LAST: RefCell<Option<Cached>> = const { RefCell::new(None) };
    }
    // the same module (the rules ask one after another): its address and a hash of its text and path
    let key = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        m.text.hash(&mut h);
        m.path.hash(&mut h);
        (m as *const Module as usize, h.finish() as usize)
    };
    if let Some(r) = LAST.with(|l| l.borrow().as_ref().filter(|x| (x.0, x.1) == key).map(|x| x.2.clone())) {
        return r;
    }
    let r = Rc::new(if super::is_strict(&m.text) { run(m, meta::for_path(&m.path)) } else { vec![] });
    LAST.with(|l| *l.borrow_mut() = Some((key.0, key.1, r.clone())));
    r
}

/// The findings of a module with this configuration (tests give their own).
pub fn run(m: &Module, cfg: Option<Arc<Meta>>) -> Vec<Finding> {
    pass(m, cfg).findings
}

/// One pass over a module with the configuration it belongs to, shared by the rules of any module.
fn shared(m: &Module) -> Rc<Out> {
    thread_local! {
        static LAST: RefCell<Option<(usize, usize, Rc<Out>)>> = const { RefCell::new(None) };
    }
    let key = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        m.text.hash(&mut h);
        m.path.hash(&mut h);
        (m as *const Module as usize, h.finish() as usize)
    };
    if let Some(r) = LAST.with(|l| l.borrow().as_ref().filter(|x| (x.0, x.1) == key).map(|x| x.2.clone())) {
        return r;
    }
    let r = Rc::new(pass(m, meta::for_path(&m.path)));
    LAST.with(|l| *l.borrow_mut() = Some((key.0, key.1, r.clone())));
    r
}

/// Uses of platform members, global methods and constructors, with the types known for their owners.
pub fn member_uses(m: &Module) -> Vec<Use> {
    shared(m).uses.clone()
}

/// Comparisons of a surely Boolean value with `Истина`/`Ложь` (byte ranges), by the types of descriptions,
/// metadata and assignments - in any module, marked `//@strict-types` or not.
pub fn boolean_comparisons(m: &Module) -> Vec<(usize, usize)> {
    shared(m).bools.clone()
}

/// Members not found on a known type (methods and properties), in any module — marked `//@strict-types` or not.
pub fn unknown_members(m: &Module) -> Vec<Finding> {
    shared(m).findings.iter().filter(|f| f.rule == METHOD_NOT_FOUND || f.rule == PROPERTY_NOT_FOUND).cloned().collect()
}

/// `Строка(Х)` of a value that is surely a Дата or a Число: (bytes of the call, the type).
pub fn strings_of_dates_and_numbers(m: &Module) -> Vec<(usize, usize, String)> {
    shared(m).strings.clone()
}

fn pass(m: &Module, cfg: Option<Arc<Meta>>) -> Out {
    meta::set_current(cfg.clone());
    let this = cfg.as_ref().and_then(|c| this_type(&m.path, c));
    let form = form::for_module(&m.path).map(|f| form_type(&f, cfg.as_deref()));
    let mut p = Pass { m, meta: cfg, this, form, form_on: true, sigs: HashMap::new(), out: vec![], vars: HashMap::new(), bools: vec![], strings: vec![], uses: vec![], returns: None, module_vars: Default::default() };
    for st in named(m.tree.root_node()).into_iter().filter(|s| s.kind() == "var_statement") {
        for n in kids(st).into_iter().filter(|k| k.kind() == "identifier") {
            p.module_vars.insert(lc(m.src(n)));
        }
    }
    let methods = m.methods();
    let docs: Vec<Option<TypedDoc>> = methods.iter().map(|f| docs::typed_doc(m, f)).collect();
    for (f, d) in methods.iter().zip(&docs) {
        let d = d.clone().unwrap_or_default();
        let params = f
            .params()
            .into_iter()
            .map(|pn| {
                let name = pn.child_by_field_name("name").map(|n| m.src(n).to_string()).unwrap_or_default();
                let ty = d.params.iter().find(|x| x.0.to_lowercase() == name.to_lowercase()).map(|x| x.1.clone()).unwrap_or_else(TySet::any);
                (name, ty, pn.child_by_field_name("def").is_some() || kids(pn).iter().any(|k| k.kind() == "="))
            })
            .collect();
        let returns = if d.returns_given { d.returns.clone() } else { TySet::any() };
        let assigned = assigned_names(m, f.0);
        let outs = f.params().into_iter().map(|pn| pn.child_by_field_name("val").is_none() && pn.child_by_field_name("name").is_some_and(|n| assigned.contains(&lc(m.src(n))))).collect();
        p.sigs.insert(m.src(f.name()).to_lowercase(), Sig { params, returns, function: f.is_function(), outs });
    }
    // `см. Метод`: the types of the descriptions it points to
    let keys: Vec<String> = p.sigs.keys().cloned().collect();
    for k in keys {
        let sig = p.sigs[&k].clone();
        let params = sig.params.iter().map(|(n, t, o)| (n.clone(), p.see(t, None, 0), *o)).collect();
        let returns = p.see(&sig.returns, None, 0);
        p.sigs.insert(k, Sig { params, returns, function: sig.function, outs: sig.outs });
    }
    for (f, d) in methods.iter().zip(docs) {
        let mut d = d.unwrap_or_default();
        for x in &mut d.params {
            x.1 = p.see(&x.1, None, 0);
        }
        d.returns = p.see(&d.returns, None, 0);
        p.method(*f, d);
    }
    // the module's own statements (after the methods): only for the uses of platform members
    p.vars.clear();
    p.returns = None;
    p.form_on = true;
    let kept = p.out.len();
    for st in named(m.tree.root_node()) {
        if crate::module::is_statement(st.kind()) {
            p.stmt(st);
        }
    }
    p.out.truncate(kept);
    meta::set_current(None);
    p.out.sort_by_key(|f| f.at);
    p.out.dedup_by(|a, b| a.at == b.at && a.rule == b.rule);
    p.bools.sort();
    p.bools.dedup();
    p.uses.sort_by_key(|u| (u.0, u.1));
    p.uses.dedup_by(|a, b| a.0 == b.0 && a.1 == b.1);
    Out { findings: p.out, bools: p.bools, strings: p.strings, uses: p.uses }
}

/// `Истина` / `Ложь` (in brackets too).
fn bool_literal(n: Node) -> bool {
    let mut n = n;
    while matches!(n.kind(), "expression" | "parenthesized_expression") {
        match n.named_children(&mut n.walk()).find(|k| k.kind() != "line_comment") {
            Some(k) => n = k,
            None => return false,
        }
    }
    n.kind() == "const_expression" && n.named_child(0).is_some_and(|c| c.kind() == "boolean")
}

fn lc(s: &str) -> String {
    s.to_lowercase()
}

impl<'a> Pass<'a> {
    /// Replaces `см. Метод` / `см. Модуль.Метод` with what that method's description says it returns.
    /// `module`: the common module the description was written in (`None` — this module).
    fn see(&self, set: &TySet, module: Option<&str>, depth: u8) -> TySet {
        let has = |t: &TySet| t.tys.iter().any(|x| x.name.starts_with(super::SEE) || x.item.is_some());
        if !has(set) {
            return set.clone();
        }
        let mut out = TySet { tys: vec![], any: set.any };
        for t in &set.tys {
            if let Some(target) = t.name.strip_prefix(super::SEE) {
                let r = if depth > 4 { TySet::any() } else { self.see_one(target, module, depth) };
                out = out.union(&r);
                continue;
            }
            let mut t = t.clone();
            if let Some(i) = &t.item {
                t.item = Some(Box::new(self.see(i, module, depth + 1)));
            }
            out = out.union(&TySet::one(t));
        }
        out
    }

    fn see_one(&self, target: &str, module: Option<&str>, depth: u8) -> TySet {
        let (cm, method) = match target.rsplit_once('.') {
            Some((m, f)) => (Some(m), f),
            None => (module, target),
        };
        // `см. Модуль.Метод.Параметры...` and other forms: not read
        if cm.is_some_and(|m| m.contains('.')) {
            return TySet::any();
        }
        match cm {
            None => match self.sigs.get(&lc(method)) {
                Some(sig) if sig.function => self.see(&sig.returns, None, depth + 1),
                _ => TySet::any(),
            },
            Some(cm) => {
                let Some(meta) = &self.meta else { return TySet::any() };
                let Some(c) = meta.common(cm) else { return TySet::any() };
                match c.exports.iter().find(|e| lc(&e.name) == lc(method)) {
                    Some(e) if e.function => self.see(&e.returns, Some(cm), depth + 1),
                    _ => TySet::any(),
                }
            }
        }
    }

    fn report(&mut self, rule: &'static str, n: Node, msg: impl Into<String>) {
        self.out.push(Finding { rule, at: (n.start_byte(), n.end_byte()), msg: msg.into() });
    }

    fn method(&mut self, f: Method<'a>, d: TypedDoc) {
        self.vars.clear();
        // `&НаСервереБезКонтекста`: no form attributes or items there
        self.form_on = !f.annotations().iter().any(|a| {
            let t = lc(self.m.src(*a));
            t.contains("безконтекста") || t.contains("nocontext")
        });
        for (key, row) in &d.untyped_fields {
            let line_start = self.m.text.split('\n').take(*row).map(|l| l.len() + 1).sum::<usize>();
            let len = self.m.text.split('\n').nth(*row).map_or(0, |l| l.trim_end_matches('\r').len());
            self.out.push(Finding { rule: DOC_FIELD_TYPE, at: (line_start, line_start + len), msg: format!("Поле «{key}» не имеет определения типа") });
        }
        for pn in f.params() {
            let Some(n) = pn.child_by_field_name("name") else { continue };
            let name = self.m.src(n).to_string();
            let doc = d.params.iter().find(|x| lc(&x.0) == lc(&name));
            let ty = doc.map(|x| x.1.clone()).unwrap_or_else(TySet::any);
            let declared = doc.filter(|x| x.2).map(|x| x.1.clone());
            self.vars.insert(lc(&name), Var { ty, declared, assigned: true, external: true, is_param: true, ..Default::default() });
        }
        self.returns = f.is_function().then(|| (d.returns.clone(), d.returns_given));
        // `Результат = Новый Массив; ... Возврат Результат;`: the description of the return value types it
        if f.is_function() && d.returns_given && !d.returns.unknown() {
            let mut stack = vec![f.0];
            while let Some(n) = stack.pop() {
                if n.kind() == "return_statement" {
                    if let Some(var) = n.child_by_field_name("result").and_then(|r| self.var_of(r)) {
                        let e = self.vars.entry(var).or_default();
                        if !e.is_param {
                            e.returned = Some(d.returns.clone());
                        }
                    }
                }
                stack.extend(named(n));
            }
        }
        for s in f.body() {
            self.stmt(s);
        }
        // `Перем Х;` never given a value
        let mut never: Vec<(usize, usize, String)> = self.vars.iter().filter(|(_, v)| !v.assigned && v.decl.is_some()).map(|(k, v)| (v.decl.unwrap().0, v.decl.unwrap().1, k.clone())).collect();
        never.sort();
        for (a, b, _) in never {
            let name = self.m.text[a..b].to_string();
            self.out.push(Finding { rule: VARIABLE_VALUE_TYPE, at: (a, b), msg: format!("Переменная «{name}» не имеет типа: ей не присваивается значение") });
        }
    }

    fn stmt(&mut self, s: Node<'a>) {
        match s.kind() {
            "var_statement" => {
                for n in kids(s).into_iter().filter(|k| k.kind() == "identifier") {
                    let k = lc(self.m.src(n));
                    self.vars.entry(k).or_insert(Var { ty: TySet::any(), decl: Some((n.start_byte(), n.end_byte())), ..Default::default() });
                }
            }
            "assignment_statement" => self.assign(s),
            "call_statement" => {
                for e in named(s) {
                    self.expr(e);
                }
            }
            "return_statement" => {
                if let Some(r) = s.child_by_field_name("result") {
                    let t = self.expr(r);
                    self.returned(r, &t);
                }
            }
            "for_each_statement" => {
                let ks = kids(s);
                let var = ks.iter().find(|k| k.kind() == "identifier").copied();
                let coll = ks.iter().find(|k| k.kind() == "expression").copied();
                let item = coll.map(|c| self.expr(c)).map(|t| item_of(&t)).unwrap_or_else(TySet::any);
                if let Some(v) = var {
                    let k = lc(self.m.src(v));
                    let e = self.vars.entry(k).or_default();
                    e.ty = item;
                    e.assigned = true;
                }
                self.looped(s);
            }
            "for_statement" => {
                if let Some(v) = kids(s).into_iter().find(|k| k.kind() == "identifier") {
                    let e = self.vars.entry(lc(self.m.src(v))).or_default();
                    e.ty = TySet::of("Число");
                    e.assigned = true;
                }
                for e in kids(s).into_iter().filter(|k| k.kind() == "expression") {
                    self.expr(e);
                }
                self.looped(s);
            }
            "while_statement" => {
                for e in kids(s).into_iter().filter(|k| k.kind() == "expression") {
                    self.expr(e);
                    self.narrow(e);
                }
                self.looped(s);
            }
            "if_statement" => {
                for e in kids(s).into_iter().filter(|k| k.kind() == "expression") {
                    self.expr(e);
                    self.narrow(e);
                }
                let before = self.vars.clone();
                let mut ends = Vec::new();
                // the first branch: the statements of the if itself
                let first: Vec<Node<'a>> = kids(s).into_iter().filter(|k| crate::module::is_statement(k.kind())).collect();
                ends.push(self.branch(&first));
                let mut has_else = false;
                for c in kids(s).into_iter().filter(|k| matches!(k.kind(), "elseif_clause" | "else_clause")) {
                    has_else |= c.kind() == "else_clause";
                    self.vars = before.clone();
                    for e in kids(c).into_iter().filter(|k| k.kind() == "expression") {
                        self.expr(e);
                        self.narrow(e);
                    }
                    let body: Vec<Node<'a>> = kids(c).into_iter().filter(|k| crate::module::is_statement(k.kind())).collect();
                    ends.push(self.branch(&body));
                }
                if !has_else {
                    ends.push(Some(before.clone()));
                }
                self.join(before, ends);
            }
            "try_statement" => {
                let before = self.vars.clone();
                let ks = kids(s);
                let split = ks.iter().position(|k| k.kind() == "EXCEPT_KEYWORD").unwrap_or(ks.len());
                let body: Vec<Node<'a>> = ks[..split].iter().copied().filter(|k| crate::module::is_statement(k.kind())).collect();
                let handler: Vec<Node<'a>> = ks[split..].iter().copied().filter(|k| crate::module::is_statement(k.kind())).collect();
                let a = self.branch(&body);
                // the handler may start anywhere in the body: from what was before and after it
                let mut start = before.clone();
                if let Some(x) = &a {
                    merge_into(&mut start, x);
                }
                self.vars = start;
                let b = self.branch(&handler);
                self.join(before, vec![a, b]);
            }
            "rise_error_statement" => {
                for e in named(s) {
                    self.expr(e);
                }
            }
            _ => self.block(s),
        }
    }

    /// Statements of one branch; `None` when the branch leaves (Возврат, Прервать, Продолжить, ВызватьИсключение).
    fn branch(&mut self, body: &[Node<'a>]) -> Option<HashMap<String, Var>> {
        for b in body {
            self.stmt(*b);
        }
        let leaves = body.last().is_some_and(|l| matches!(l.kind(), "return_statement" | "break_statement" | "continue_statement" | "rise_error_statement"));
        (!leaves).then(|| self.vars.clone())
    }

    /// After branches: a variable has a type of any branch that goes on.
    fn join(&mut self, before: HashMap<String, Var>, ends: Vec<Option<HashMap<String, Var>>>) {
        let live: Vec<HashMap<String, Var>> = ends.into_iter().flatten().collect();
        let Some((first, rest)) = live.split_first() else {
            // every branch leaves: what follows is not reached from here
            self.vars = before;
            return;
        };
        let mut out = first.clone();
        for r in rest {
            merge_into(&mut out, r);
        }
        self.vars = out;
    }

    /// A loop body: run once, then its types joined with the case of no iteration.
    fn looped(&mut self, s: Node<'a>) {
        // a text the body changes (assigns or passes to a method) is not the same in every iteration
        for name in self.changed_in(s) {
            if let Some(v) = self.vars.get_mut(&name) {
                v.text = None;
            }
        }
        let before = self.vars.clone();
        let body: Vec<Node<'a>> = kids(s).into_iter().filter(|k| crate::module::is_statement(k.kind())).collect();
        for b in &body {
            self.stmt(*b);
        }
        let after = self.vars.clone();
        self.join(before.clone(), vec![Some(before), Some(after)]);
    }

    /// The variables a statement may change: assigned (`Х = ...`) or passed to a method (`Метод(Х)`).
    fn changed_in(&self, s: Node<'a>) -> Vec<String> {
        let mut out = Vec::new();
        let mut stack = vec![s];
        while let Some(n) = stack.pop() {
            match n.kind() {
                "assignment_statement" => {
                    if let Some(l) = n.child_by_field_name("left").filter(|l| l.kind() == "identifier") {
                        out.push(lc(self.m.src(l)));
                    }
                }
                "arguments" => {
                    for a in named(n) {
                        if let Some(v) = self.var_of(a) {
                            out.push(v);
                        }
                    }
                }
                _ => {}
            }
            stack.extend(named(n));
        }
        out
    }

    fn block(&mut self, s: Node<'a>) {
        for k in kids(s) {
            if crate::module::is_statement(k.kind()) || matches!(k.kind(), "elseif_clause" | "else_clause" | "except_clause") {
                self.stmt(k);
            }
        }
    }

    /// A condition checks the variables it names: `Если Х <> Неопределено`, `Если ЗначениеЗаполнено(Х)`.
    /// Also `Если Умеет(Подключение) Тогда Модуль.Метод()` where `Модуль = МодульПодключения(Подключение)`: a
    /// call on the same values guards the value made from them.
    fn narrow(&mut self, cond: Node<'a>) {
        let mut stack = vec![cond];
        let guards = self.arg_names(cond);
        while let Some(n) = stack.pop() {
            if n.kind() == "identifier" {
                if let Some(v) = self.vars.get_mut(&lc(self.m.src(n))) {
                    v.narrowed = true;
                }
            }
            stack.extend(named(n));
        }
        if !guards.is_empty() {
            for v in self.vars.values_mut() {
                if v.made_from.iter().any(|x| guards.contains(x)) {
                    v.narrowed = true;
                }
            }
        }
    }

    /// The variables passed to the calls inside an expression (lowercase).
    fn arg_names(&self, e: Node<'a>) -> Vec<String> {
        let mut out = Vec::new();
        let mut stack = vec![(e, false)];
        while let Some((n, inside)) = stack.pop() {
            let inside = inside || n.kind() == "arguments";
            if inside && n.kind() == "identifier" {
                out.push(lc(self.m.src(n)));
            }
            stack.extend(named(n).into_iter().map(|c| (c, inside)));
        }
        out
    }

    fn returned(&mut self, r: Node<'a>, t: &TySet) {
        let Some((want, given)) = self.returns.clone() else { return };
        if !given {
            return;
        }
        if !meet(t, &want) {
            self.report(FUNCTION_RETURN_VALUE_TYPE, r, format!("Функция возвращает «{}», а в описании — «{}»", t.text(), want.text()));
            return;
        }
        // a constructor: the keys it builds and the keys its description promises (only a structure made
        // here: `Новый Структура` or a variable that got it here, not the result of another function)
        let made_here = match self.var_of(r) {
            Some(v) => self.vars.get(&v).is_some_and(|v| !v.external && !v.is_param),
            None => {
                let mut x = r;
                while x.kind() == "expression" && named(x).len() == 1 {
                    x = named(x)[0];
                }
                x.kind() == "new_expression"
            }
        };
        if !made_here {
            return;
        }
        let built = t.tys.iter().find_map(|x| x.fields.as_ref().filter(|_| x.key() == "структура"));
        let promised = want.tys.iter().find_map(|x| x.fields.as_ref());
        if let (Some(b), Some(p)) = (built, promised) {
            let missing: Vec<&String> = p.keys().filter(|k| !b.keys().any(|x| lc(x) == lc(k))).collect();
            let extra: Vec<&String> = b.keys().filter(|k| !p.keys().any(|x| lc(x) == lc(k))).collect();
            if !missing.is_empty() || !extra.is_empty() {
                let mut msg = String::from("Функция-конструктор: ");
                if !extra.is_empty() {
                    msg += &format!("возвращает недекларированные ключи {}", list(&extra));
                }
                if !missing.is_empty() {
                    if !extra.is_empty() {
                        msg += "; ";
                    }
                    msg += &format!("не возвращает описанные ключи {}", list(&missing));
                }
                self.report(CONSTRUCTOR_RETURN_SECTION, r, msg);
            }
        }
    }

    fn assign(&mut self, s: Node<'a>) {
        let (Some(left), Some(right)) = (s.child_by_field_name("left"), s.child_by_field_name("right")) else { return };
        let t = self.expr(right);
        // `Х = Новый Массив; // Массив Из Строка`
        let trailing = self.trailing_type(s);
        if left.kind() == "identifier" {
            let k = lc(self.m.src(left));
            let name = self.m.src(left).to_string();
            // an attribute of the object in its own module
            if !self.vars.contains_key(&k) {
                if let Some(want) = self.this_member(&name, left) {
                    if !want.unknown() && !only_undefined(&t) && !meet(&t, &want) {
                        self.report(PROPERTY_VALUE_TYPE, right, format!("Реквизиту «{name}» типа «{}» присваивается «{}»", want.text(), t.text()));
                    }
                    return;
                }
                // a property of the form (`Заголовок = ...`): not a variable
                if self.form_property(&name).is_some() {
                    return;
                }
            }
            let text = if self.module_vars.contains(&k) { None } else { self.text_of(right) };
            let from_outside = is_call(right);
            let made_from = self.arg_names(right);
            let v = self.vars.entry(k.clone()).or_default();
            let old = v.ty.clone();
            let declared = v.declared.clone();
            let had_value = v.assigned;
            let mut finding = None;
            if let Some(d) = &declared {
                if !meet(&t, d) && !only_undefined(&t) {
                    finding = Some(format!("Тип значения переменной «{name}» заменён: описан «{}», присваивается «{}»", d.text(), t.text()));
                }
            } else if had_value && !old.unknown() && !t.unknown() && !only_undefined(&t) && !only_undefined(&old.defined_or_self()) && !meet(&t, &old.defined_or_self()) {
                finding = Some(format!("Тип значения переменной «{name}» заменён: был «{}», стал «{}»", old.text(), t.text()));
            }
            let v = self.vars.get_mut(&k).unwrap();
            v.text = text;
            v.assigned = true;
            v.narrowed = false;
            v.external = from_outside;
            v.made_from = if from_outside { made_from } else { vec![] };
            if let Some(tt) = trailing {
                v.declared = Some(tt.clone());
                v.ty = merge_declared(&t, &tt);
            } else if only_undefined(&t) && !old.unknown() {
                // resetting to Неопределено keeps the type it had (EDT allows it for local variables)
                v.ty = old.union(&t);
            } else {
                v.ty = t;
            }
            if let Some(msg) = finding {
                self.report(STATEMENT_TYPE_CHANGE, left, msg);
            }
            return;
        }
        // `С.Ключ = ...` / `М[0] = ...`: the base is read
        if matches!(left.kind(), "property_access" | "access") {
            let ks = named(left);
            if ks.len() >= 2 {
                let base = self.expr(ks[0]);
                let sel = ks[ks.len() - 1];
                if sel.kind() == "property" {
                    let name = self.m.src(sel).to_string();
                    if !owners(&base).is_empty() {
                        self.uses.push((sel.start_byte(), sel.end_byte(), owners(&base), name.clone()));
                    }
                    // assigning a key a structure does not have fails at run time: as reading it
                    let want = self.member(&base, &name, false, None, sel, ks[0]);
                    // `Запрос.Текст = "ВЫБРАТЬ ..."`: the columns of the result
                    if matches!(lc(&name).as_str(), "текст" | "text") && base.tys.len() == 1 && base.tys[0].key() == "запрос" {
                        let cols = self.query_columns(right);
                        if let Some(var) = self.var_of(ks[0]) {
                            if let Some(t0) = self.vars.get_mut(&var).and_then(|v| v.ty.tys.first_mut()) {
                                t0.fields = cols;
                            }
                        }
                    }
                    // an attribute of a configuration object has the type of the configuration
                    let typed_attr = base.tys.len() == 1
                        && (meta::split_type(&base.tys[0].name).is_some_and(|x| x.1 == Role::Object)
                            || (base.tys[0].key() == "данныеформыструктура" && base.tys[0].fields.as_ref().is_some_and(|f| f.keys().any(|k| lc(k) == lc(&name)))));
                    if typed_attr && !want.unknown() && !only_undefined(&t) && !meet(&t, &want) {
                        self.report(PROPERTY_VALUE_TYPE, right, format!("Реквизиту «{name}» типа «{}» присваивается «{}»", want.text(), t.text()));
                    }
                    // a key of a structure described with types (a parameter, a function's result)
                    let described = base.tys.len() == 1
                        && base.tys[0].key() == "структура"
                        && self.var_of(ks[0]).and_then(|v| self.vars.get(&v)).is_some_and(|v| v.external);
                    if described && !typed_attr && !want.unknown() && !only_undefined(&t) && !meet(&t, &want) {
                        self.report(PROPERTY_VALUE_TYPE, right, format!("Ключу «{name}» структуры с типом «{}» присваивается «{}»", want.text(), t.text()));
                    }
                }
            }
        }
    }

    fn trailing_type(&self, s: Node<'a>) -> Option<TySet> {
        let mut n = s.next_sibling();
        if n.is_some_and(|x| x.kind() == ";") {
            n = n.and_then(|x| x.next_sibling());
        }
        let c = n.filter(|c| c.kind() == "line_comment" && c.start_position().row == s.end_position().row)?;
        docs::trailing(self.m.src(c))
    }

    fn expr(&mut self, n: Node<'a>) -> TySet {
        match n.kind() {
            "expression" | "parenthesized_expression" => named(n).into_iter().map(|c| self.expr(c)).last().unwrap_or_else(TySet::any),
            "const_expression" => named(n).first().map(|c| literal(c.kind(), self.m.src(*c))).unwrap_or_else(|| literal(n.kind(), self.m.src(n))),
            "number" | "string" | "multiline_string" | "date" | "boolean" => literal(n.kind(), self.m.src(n)),
            "identifier" => self.ident(n),
            "new_expression" => self.new_expr(n),
            "new_expression_method" => {
                for c in named(n) {
                    self.expr(c);
                }
                TySet::any()
            }
            "unary_expression" => {
                let op = n.child_by_field_name("operator").map(|o| lc(self.m.src(o))).unwrap_or_default();
                if let Some(a) = n.child_by_field_name("argument") {
                    self.expr(a);
                }
                if op == "не" || op == "not" { TySet::of("Булево") } else { TySet::of("Число") }
            }
            "binary_expression" => self.binary(n),
            "ternary_expression" => {
                if let Some(c) = n.child_by_field_name("condition") {
                    self.expr(c);
                    self.narrow(c);
                }
                let a = n.child_by_field_name("consequence").map(|c| self.expr(c)).unwrap_or_else(TySet::any);
                let b = n.child_by_field_name("alternative").map(|c| self.expr(c)).unwrap_or_else(TySet::any);
                a.union(&b)
            }
            "method_call" => self.global_call(n),
            "access" | "property_access" | "call_expression" => self.chain(n),
            "index" => named(n).into_iter().map(|c| self.expr(c)).last().unwrap_or_else(TySet::any),
            _ => {
                for c in named(n) {
                    self.expr(c);
                }
                TySet::any()
            }
        }
    }

    fn ident(&mut self, n: Node<'a>) -> TySet {
        let name = self.m.src(n);
        let k = lc(name);
        if let Some(v) = self.vars.get(&k) {
            return v.ty.clone();
        }
        if let Some(r) = self.this_member(name, n) {
            return r;
        }
        if let Some(r) = self.form_property(name) {
            return r;
        }
        if let Some(kind) = meta::collection(name) {
            if self.meta.is_some() {
                return TySet::one(Ty { name: format!("@collection.{}", kind.dir), ..Default::default() });
            }
            return TySet::any();
        }
        if let Some(m) = &self.meta {
            if m.has_common(name) {
                return TySet::one(Ty { name: format!("ОбщийМодуль.{name}"), ..Default::default() });
            }
        }
        TySet::any()
    }

    /// The columns of a query text: a string literal, a variable with a text built here, their sum.
    fn query_columns(&self, n: Node<'a>) -> Option<BTreeMap<String, TySet>> {
        let text = self.text_of(n)?;
        let meta = self.meta.clone();
        let resolve = |dir: &str, obj: &str, table: Option<&str>, path: &[&str]| match &meta {
            Some(m) => query_field(m, dir, obj, table, path),
            None => TySet::any(),
        };
        let cols = super::query::typed_columns(&text, &resolve)?;
        Some(cols.into_iter().collect())
    }

    /// The value of a string expression built from literals: `"..."`, a variable with a known text, `А + Б`,
    /// `Символы.ПС`. Anything else — not known.
    fn text_of(&self, n: Node<'a>) -> Option<String> {
        let mut x = n;
        while matches!(x.kind(), "expression" | "parenthesized_expression" | "const_expression") {
            let ks: Vec<Node<'a>> = named(x).into_iter().filter(|k| k.kind() != "line_comment").collect();
            if ks.len() != 1 {
                return None;
            }
            x = ks[0];
        }
        match x.kind() {
            "string" | "multiline_string" => Some(super::query::literal_text(self.m.src(x))),
            "identifier" => self.vars.get(&lc(self.m.src(x))).and_then(|v| v.text.clone()),
            "binary_expression" => {
                let op = x.child_by_field_name("operator").map(|o| self.m.src(o).trim().to_string())?;
                if op != "+" {
                    return None;
                }
                Some(self.text_of(x.child_by_field_name("left")?)? + &self.text_of(x.child_by_field_name("right")?)?)
            }
            "access" | "property_access" => {
                let src: String = self.m.src(x).chars().filter(|c| !c.is_whitespace()).collect();
                match lc(&src).as_str() {
                    "символы.пс" | "chars.lf" => Some("\n".into()),
                    "символы.вк" | "chars.cr" => Some("\r".into()),
                    "символы.таб" | "chars.tab" => Some("\t".into()),
                    "символы.впс" | "chars.crlf" => Some("\r\n".into()),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// A platform property of the form used without `ЭтаФорма.` (`Модифицированность`, `Заголовок`,
    /// `ЭтотОбъект`) in a method that sees the form.
    fn form_property(&self, name: &str) -> Option<TySet> {
        let f = self.form.as_ref().filter(|_| self.form_on)?;
        let info = platform::info(&f.name)?;
        let key = platform::member_key(&f.name, name);
        let mem = info.members.get(&key).filter(|m| !m.method)?;
        // `ЭтотОбъект`: the form itself, with its attributes
        if matches!(lc(&mem.ret).as_str(), "формаклиентскогоприложения") {
            return Some(TySet::one(f.clone()));
        }
        Some(resolve(&mem.ret, Some(f)))
    }

    /// In an object module: `ЭтотОбъект`, and the attributes of the object by their names.
    fn this_member(&mut self, name: &str, at: Node<'a>) -> Option<TySet> {
        if let (Some(f), true) = (&self.form, self.form_on) {
            let l = lc(name);
            if matches!(l.as_str(), "этаформа" | "thisform") {
                return Some(TySet::one(f.clone()));
            }
            // an attribute or `Элементы`; another name (a platform property of the form...) is not read here
            return f.fields.as_ref().and_then(|x| x.iter().find(|(k, _)| lc(k) == l)).map(|(_, t)| t.clone());
        }
        let this = self.this.clone()?;
        if matches!(lc(name).as_str(), "этотобъект" | "thisobject") {
            return Some(TySet::of(&this));
        }
        match self.lookup(&Ty::named(&this), name, false, None, at) {
            Lookup::Found(r) => Some(r),
            _ => None,
        }
    }

    fn new_expr(&mut self, n: Node<'a>) -> TySet {
        let tname = n.child_by_field_name("type").map(|t| self.m.src(t).to_string()).unwrap_or_default();
        let args: Vec<Node<'a>> = n.child_by_field_name("arguments").map(arg_slots).unwrap_or_default();
        let arg_types: Vec<Option<TySet>> = args.iter().map(|a| (!is_empty_slot(*a)).then(|| self.expr(*a))).collect();
        let ty = canon(&tname);
        if let Some(tn) = n.child_by_field_name("type") {
            self.uses.push((tn.start_byte(), tn.end_byte(), vec!["Новый".into()], ty.clone()));
        }
        let mut t = Ty::named(&ty);
        match lc(&ty).as_str() {
            "структура" | "фиксированнаяструктура" => {
                let mut fields = BTreeMap::new();
                if let Some(first) = args.first() {
                    match string_value(self.m, *first) {
                        Some(keys) => {
                            let names: Vec<String> = keys.split(',').map(|k| k.trim().to_string()).filter(|k| !k.is_empty()).collect();
                            let mut no_value = Vec::new();
                            for (i, k) in names.iter().enumerate() {
                                match arg_types.get(i + 1).cloned().flatten() {
                                    Some(v) => {
                                        fields.insert(k.clone(), v);
                                    }
                                    None => {
                                        no_value.push(k.clone());
                                        fields.insert(k.clone(), TySet::any());
                                    }
                                }
                            }
                            if !no_value.is_empty() {
                                self.report(STRUCTURE_CONSTRUCTOR_VALUE_TYPE, *first, format!("Ключи структуры без значения (тип не известен): {}", list(&no_value.iter().collect::<Vec<_>>())));
                            }
                            t.fields = Some(fields);
                        }
                        // the keys come from a variable or a copy: not known
                        None => t.fields = None,
                    }
                } else {
                    t.fields = Some(fields);
                }
            }
            "запрос" => {
                t.fields = args.first().and_then(|a| self.query_columns(*a));
            }
            _ => {}
        }
        TySet::one(t)
    }

    fn binary(&mut self, n: Node<'a>) -> TySet {
        let op = n.child_by_field_name("operator").map(|o| lc(self.m.src(o))).unwrap_or_default();
        let a = n.child_by_field_name("left").map(|c| self.expr(c)).unwrap_or_else(TySet::any);
        // `Х <> Неопределено И Х.Свойство`: the right side runs only when the left holds
        if matches!(op.as_str(), "и" | "and" | "или" | "or") {
            if let Some(l) = n.child_by_field_name("left") {
                self.narrow(l);
            }
        }
        let b = n.child_by_field_name("right").map(|c| self.expr(c)).unwrap_or_else(TySet::any);
        if matches!(op.as_str(), "=" | "<>") {
            let only_bool = |t: &TySet| !t.unknown() && t.tys.len() == 1 && t.has("Булево");
            let (l, r) = (n.child_by_field_name("left"), n.child_by_field_name("right"));
            let lit = |x: Option<Node>| x.is_some_and(bool_literal);
            if (lit(l) && only_bool(&b)) || (lit(r) && only_bool(&a)) {
                self.bools.push((n.start_byte(), n.end_byte()));
            }
        }
        match op.as_str() {
            "=" | "<>" | "<" | ">" | "<=" | ">=" | "и" | "или" | "and" | "or" => TySet::of("Булево"),
            "+" => {
                if a.has("Строка") && a.tys.len() == 1 {
                    TySet::of("Строка")
                } else if a.has("Дата") && a.tys.len() == 1 {
                    TySet::of("Дата")
                } else if a.has("Число") && b.has("Число") && a.tys.len() == 1 && b.tys.len() == 1 {
                    TySet::of("Число")
                } else {
                    TySet::any()
                }
            }
            "-" => {
                if a.has("Дата") && b.has("Дата") {
                    TySet::of("Число")
                } else if a.has("Дата") && a.tys.len() == 1 {
                    TySet::of("Дата")
                } else if a.has("Число") && a.tys.len() == 1 {
                    TySet::of("Число")
                } else {
                    TySet::any()
                }
            }
            "*" | "/" | "%" => TySet::of("Число"),
            _ => TySet::any(),
        }
    }

    /// `pure`: a function of the platform's global context (it does not change the variables passed to it).
    fn args(&mut self, call: Node<'a>, pure: bool) -> Vec<(Node<'a>, TySet)> {
        let out: Vec<(Node<'a>, TySet)> = call
            .child_by_field_name("arguments")
            .map(arg_slots)
            .unwrap_or_default()
            .into_iter()
            .map(|a| match a.kind() {
                "," | ")" | "(" => (a, TySet::any()),
                _ => (a, self.expr(a)),
            })
            .collect();
        // a variable passed to a method may get its value there (`Структура.Свойство(Имя, Значение)`), and a
        // structure passed to a method may get keys there (`ЗаполнитьПараметры(Параметры)`)
        for (a, _) in &out {
            if let Some(var) = self.var_of(*a) {
                if let Some(v) = self.vars.get_mut(&var) {
                    // a text (a string passed by reference) may change in the method; a platform function does not
                    // change it
                    if !pure {
                        v.text = None;
                    }
                    // the text of a query passed to a method may change there (`ЗаполнитьЗначенияСвойств` too): its
                    // columns are not known
                    for t in &mut v.ty.tys {
                        if t.key() == "запрос" {
                            t.fields = None;
                        }
                    }
                    if only_undefined(&v.ty) || !v.assigned {
                        v.ty = TySet::any();
                        v.assigned = true;
                    }
                    for t in &mut v.ty.tys {
                        if t.key() == "структура" && !v.external {
                            t.fields = None;
                        }
                    }
                }
            }
        }
        out
    }

    /// `Метод(...)`: a method of this module or of the global context.
    fn global_call(&mut self, n: Node<'a>) -> TySet {
        let name = n.child_by_field_name("name").map(|x| self.m.src(x).to_string()).unwrap_or_default();
        let pure = !self.sigs.contains_key(&lc(&name)) && platform::table().globals.contains_key(&lc(&name));
        let args = self.args(n, pure);
        if matches!(lc(&name).as_str(), "строка" | "string") && args.len() == 1 && !self.sigs.contains_key(&lc(&name)) {
            let t = args[0].1.defined();
            if !t.any && t.tys.len() == 1 && matches!(t.tys[0].key().as_str(), "дата" | "число") {
                self.strings.push((n.start_byte(), n.end_byte(), t.tys[0].name.clone()));
            }
        }
        if let (Some(nn), false) = (n.child_by_field_name("name"), self.sigs.contains_key(&lc(&name))) {
            self.uses.push((nn.start_byte(), nn.end_byte(), vec![], name.clone()));
        }
        if let Some(sig) = self.sigs.get(&lc(&name)).cloned() {
            self.check_args(&name, &sig.params, &args, n);
            // a parameter the method assigns: the variable passed has the value the method gave it
            for ((a, _), out) in args.iter().zip(&sig.outs) {
                if let (true, Some(var)) = (*out, self.var_of(*a)) {
                    if let Some(v) = self.vars.get_mut(&var) {
                        v.ty = TySet::any();
                    }
                }
            }
            return if sig.function { sig.returns } else { TySet::any() };
        }
        match platform::table().globals.get(&lc(&name)) {
            Some(g) => {
                if let Some(ps) = &g.params {
                    self.check_platform_args(&g.name, ps, &args);
                }
                resolve(&g.ret, None)
            }
            // a method of the form called without `ЭтаФорма.` (`ПроверитьЗаполнение()`)
            None => match (&self.form, self.form_on) {
                (Some(f), true) => platform::info(&f.name)
                    .and_then(|i| i.members.get(&platform::member_key(&f.name, &name)))
                    .filter(|m| m.method)
                    .map(|m| resolve(&m.ret, Some(f)))
                    .unwrap_or_else(TySet::any),
                _ => TySet::any(),
            },
        }
    }

    /// The arguments of a platform method against the types of its parameters in the table.
    fn check_platform_args(&mut self, name: &str, params: &[String], args: &[(Node<'a>, TySet)]) {
        for ((a, t), p) in args.iter().zip(params) {
            let p = p.trim_start_matches('?');
            if p == "*" || is_empty_slot(*a) {
                continue;
            }
            let want = super::parse(p);
            if !meet(t, &want) {
                self.report(INVOCATION_PARAMETER_TYPE, *a, format!("Тип выражения «{}» не пересекается с типом «{}» параметра функции «{name}»", t.text(), want.text()));
            }
        }
    }

    fn check_args(&mut self, name: &str, params: &[(String, TySet, bool)], args: &[(Node<'a>, TySet)], at: Node<'a>) {
        if args.len() > params.len() {
            self.report(PARAMETER_COUNT, at, format!("Слишком много параметров для «{name}»: передано {}, принимает {}", args.len(), params.len()));
            return;
        }
        for ((a, t), (pn, pt, _)) in args.iter().zip(params) {
            if is_empty_slot(*a) {
                continue;
            }
            if !meet(t, pt) {
                self.report(INVOCATION_PARAMETER_TYPE, *a, format!("Тип выражения «{}» не пересекается с типом «{}» параметра «{pn}» метода «{name}»", t.text(), pt.text()));
            }
        }
    }

    /// `База.Свойство`, `База.Метод(...)`, `База[Индекс]`.
    fn chain(&mut self, n: Node<'a>) -> TySet {
        let ks = named(n);
        if ks.len() == 1 {
            return self.expr(ks[0]);
        }
        if ks.len() < 2 {
            return TySet::any();
        }
        let base_node = ks[0];
        let sel = ks[ks.len() - 1];
        let base = self.expr(base_node);
        match sel.kind() {
            "property" => {
                let name = self.m.src(sel).to_string();
                // `Таблица.Колонки.Добавить(...)`: the columns are no longer those of the query
                if matches!(lc(&name).as_str(), "колонки" | "columns") {
                    if let Some(var) = self.var_of(base_node) {
                        if let Some(v) = self.vars.get_mut(&var) {
                            for t in &mut v.ty.tys {
                                t.item = None;
                            }
                        }
                    }
                }
                if !owners(&base).is_empty() {
                    self.uses.push((sel.start_byte(), sel.end_byte(), owners(&base), name.clone()));
                }
                self.member(&base, &name, false, None, sel, base_node)
            }
            "method_call" => {
                let name = sel.child_by_field_name("name").map(|x| self.m.src(x).to_string()).unwrap_or_default();
                if let (Some(nn), false) = (sel.child_by_field_name("name"), owners(&base).is_empty()) {
                    self.uses.push((nn.start_byte(), nn.end_byte(), owners(&base), name.clone()));
                }
                let args = self.args(sel, false);
                self.side_effects(&base, &name, &args, base_node, sel);
                self.member(&base, &name, true, Some(&args), sel, base_node)
            }
            "index" => {
                for c in named(sel) {
                    self.expr(c);
                }
                item_or_value(&base)
            }
            _ => TySet::any(),
        }
    }

    /// The variable a chain starts from, when the base is one.
    fn var_of(&self, base: Node<'a>) -> Option<String> {
        let mut n = base;
        while n.kind() == "access" || n.kind() == "expression" {
            let ks = named(n);
            if ks.len() != 1 {
                return None;
            }
            n = ks[0];
        }
        (n.kind() == "identifier").then(|| lc(self.m.src(n)))
    }

    /// What `Добавить` / `Вставить` / `Удалить` / `Очистить` do to the collection in a variable.
    fn side_effects(&mut self, base: &TySet, method: &str, args: &[(Node<'a>, TySet)], base_node: Node<'a>, at: Node<'a>) {
        let Some(var) = self.var_of(base_node) else { return };
        let Some(v) = self.vars.get(&var).cloned() else { return };
        if base.tys.len() != 1 || base.any {
            return;
        }
        let t = &base.tys[0];
        // `Добавить` / `Add`: the Russian name
        let m = platform::member_key(&t.name, method);
        match (t.key().as_str(), m.as_str()) {
            ("массив" | "списокзначений", "добавить" | "вставить") => {
                let value = if m == "добавить" { args.first() } else { args.get(1) };
                let Some((vn, vt)) = value else { return };
                let item = t.item.clone().or_else(|| v.returned.as_ref().and_then(|r| r.tys.iter().find(|x| x.key() == t.key()).and_then(|x| x.item.clone())));
                match &item {
                    None if v.returned.as_ref().is_some_and(|r| r.has(&t.name)) => {}
                    None => {
                        if !vt.unknown() && v.declared.is_none() && !v.told {
                            if let Some(e) = self.vars.get_mut(&var) {
                                e.told = true;
                            }
                            self.report(TYPED_VALUE_TO_UNTYPED_COLLECTION, *vn, format!("Типизированное значение «{}» добавляется в нетипизированную коллекцию «{}» (опишите её тип: // {} Из {})", vt.text(), t.name, t.name, vt.text()));
                        }
                    }
                    Some(item) => {
                        if !meet(vt, item) {
                            self.report(INVOCATION_PARAMETER_TYPE, *vn, format!("Тип значения «{}» не совпадает с типом элементов «{}»", vt.text(), item.text()));
                        }
                    }
                }
            }
            ("соответствие", "вставить") => {
                let Some((vn, vt)) = args.get(1) else { return };
                if t.item.is_none() && !vt.unknown() && v.declared.is_none() && !v.told && !v.returned.as_ref().is_some_and(|r| r.has("Соответствие")) {
                    if let Some(e) = self.vars.get_mut(&var) {
                        e.told = true;
                    }
                    self.report(TYPED_VALUE_TO_UNTYPED_COLLECTION, *vn, format!("Типизированное значение «{}» добавляется в нетипизированное соответствие (опишите его тип: // Соответствие Из {})", vt.text(), vt.text()));
                }
            }
            ("структура", "вставить") => {
                let key = args.first().and_then(|(a, _)| string_value(self.m, *a));
                let vt = args.get(1).map(|x| x.1.clone()).unwrap_or_else(|| TySet::of("Неопределено"));
                let mut msg: Option<String> = None;
                {
                let entry = self.vars.get_mut(&var).unwrap();
                let Some(tt) = entry.ty.tys.first_mut() else { return };
                match (key, tt.fields.as_mut()) {
                    (Some(k), Some(fields)) => {
                        let old = fields.iter().find(|(x, _)| lc(x) == lc(&k)).map(|(_, t)| t.clone());
                        match old {
                            Some(o) if v.external && !meet(&vt, &o) => {
                                msg = Some(format!("Тип ключа «{k}» структуры заменён вне функции-конструктора: был «{}», стал «{}»", o.text(), vt.text()));
                            }
                            Some(_) => {}
                            None => {
                                if v.external {
                                    msg = Some(format!("В структуру, полученную извне, добавляется ключ «{k}» вне функции-конструктора"));
                                }
                                fields.insert(k, vt);
                            }
                        }
                    }
                    // a key from a variable: the keys are no longer known
                    (None, _) => tt.fields = None,
                    (Some(_), None) => {}
                }
                }
                if let Some(msg) = msg {
                    self.report(STRUCTURE_KEY_MODIFICATION, at, msg);
                }
            }
            ("структура", "удалить" | "очистить") => {
                if v.external && t.fields.is_some() {
                    self.report(STRUCTURE_KEY_MODIFICATION, at, format!("Нельзя {} ключи структуры, полученной извне, вне функции-конструктора", if m == "удалить" { "удалять" } else { "очищать" }));
                }
                let entry = self.vars.get_mut(&var).unwrap();
                if let Some(tt) = entry.ty.tys.first_mut() {
                    if m == "очистить" {
                        tt.fields = Some(BTreeMap::new());
                    } else if let (Some(k), Some(f)) = (args.first().and_then(|(a, _)| string_value(self.m, *a)), tt.fields.as_mut()) {
                        f.retain(|x, _| lc(x) != lc(&k));
                    }
                }
            }
            _ => {}
        }
    }

    /// A property or a method of a value: its type, and a finding when the type certainly has no such member.
    fn member(&mut self, base: &TySet, name: &str, method: bool, args: Option<&[(Node<'a>, TySet)]>, at: Node<'a>, base_node: Node<'a>) -> TySet {
        if base.unknown() {
            return TySet::any();
        }
        // a value that may be Неопределено, read before a check (our check, beyond EDT)
        if base.has("Неопределено") && base.tys.len() > 1 {
            if let Some(var) = self.var_of(base_node) {
                if self.vars.get(&var).is_some_and(|v| !v.narrowed && !v.is_param) {
                    let shown = self.m.src(base_node).to_string();
                    self.report(UNDEFINED_ACCESS, at, format!("Значение «{shown}» может быть Неопределено: проверьте его перед обращением к «{name}»"));
                    if let Some(v) = self.vars.get_mut(&var) {
                        v.narrowed = true;
                    }
                }
            }
        }
        let defined = base.defined();
        if defined.tys.is_empty() {
            return TySet::any();
        }
        let mut out = TySet::default();
        let mut missing_in = Vec::new();
        for t in &defined.tys {
            match self.lookup(t, name, method, args, at) {
                Lookup::Found(r) => out = out.union(&r),
                Lookup::Unknown => return TySet::any(),
                Lookup::Missing(owner) => missing_in.push(owner),
            }
        }
        if !missing_in.is_empty() && out.tys.is_empty() && !out.any {
            let what = if method { "Метод" } else { "Свойство" };
            let rule = if method { METHOD_NOT_FOUND } else { PROPERTY_NOT_FOUND };
            let mut owners: Vec<String> = missing_in;
            owners.dedup();
            self.report(rule, at, format!("{what} «{name}» не найден{} у типа «{}»", if method { "" } else { "о" }, owners.join(", ")));
            return TySet::any();
        }
        if out.tys.is_empty() {
            return TySet::any();
        }
        out
    }

    fn lookup(&mut self, t: &Ty, name: &str, method: bool, args: Option<&[(Node<'a>, TySet)]>, at: Node<'a>) -> Lookup {
        let key = lc(name);
        // the collections of the configuration: Справочники.Валюты
        if let Some(dir) = t.name.strip_prefix("@collection.") {
            let Some(kind) = meta::KINDS.iter().find(|k| k.dir == dir) else { return Lookup::Unknown };
            if method {
                return Lookup::Unknown;
            }
            let Some(m) = self.meta.clone() else { return Lookup::Unknown };
            return match m.object(kind, name) {
                Some(_) => Lookup::Found(TySet::of(&format!("{}.{name}", kind.manager.0))),
                // an extension does not show all the objects of the base configuration
                None if m.extension => Lookup::Unknown,
                None => {
                    self.report(METADATA_OBJECT_NOT_FOUND, at, format!("В конфигурации нет объекта {}.{name}", kind.collection.0));
                    Lookup::Found(TySet::any())
                }
            };
        }
        // common modules: their export methods
        if let Some(cm) = t.name.strip_prefix("ОбщийМодуль.") {
            let Some(m) = self.meta.clone() else { return Lookup::Unknown };
            let Some(common) = m.common(cm) else { return Lookup::Unknown };
            if !method {
                return if common.adopted { Lookup::Unknown } else { Lookup::Missing(t.name.clone()) };
            }
            return match common.exports.iter().find(|e| lc(&e.name) == key) {
                Some(e) => {
                    if let Some(a) = args {
                        let params: Vec<(String, TySet, bool)> = e.params.iter().map(|(n, t)| (n.clone(), self.see(t, Some(cm), 0), false)).collect();
                        self.check_args(&format!("{cm}.{}", e.name), &params, a, at);
                    }
                    Lookup::Found(if e.function { self.see(&e.returns, Some(cm), 0) } else { TySet::any() })
                }
                None if common.adopted => Lookup::Unknown,
                None => Lookup::Missing(format!("{} (нет экспортного метода)", t.name)),
            };
        }
        // the types of the configuration
        if let Some((kind, role, obj_name)) = meta::split_type(&t.name) {
            let Some(m) = self.meta.clone() else { return Lookup::Unknown };
            if !kind.closed {
                return Lookup::Unknown;
            }
            let Some(obj) = m.object(kind, &obj_name) else { return Lookup::Unknown };
            if obj.adopted {
                // the base configuration's object: the extension shows only part of it
                return Lookup::Unknown;
            }
            let ref_t = kind.reference.map(|r| format!("{}.{obj_name}", r.0));
            let obj_t = kind.object.map(|r| format!("{}.{obj_name}", r.0));
            let sub = |s: &str| -> TySet {
                match s {
                    "@ref" => ref_t.as_deref().map(TySet::of).unwrap_or_else(TySet::any),
                    "@object" => obj_t.as_deref().map(TySet::of).unwrap_or_else(TySet::any),
                    "" => TySet::any(),
                    x => super::parse(x),
                }
            };
            return match role {
                Role::Manager => {
                    if method {
                        if let Some((_, r)) = kind.manager_methods.iter().find(|(n, _)| lc(n) == key) {
                            return Lookup::Found(sub(r));
                        }
                        if obj.manager_methods.as_ref().is_some_and(|v| v.contains(&key)) {
                            return Lookup::Found(TySet::any());
                        }
                        Lookup::Missing(t.name.clone())
                    } else if kind.dir == "Enums" {
                        if obj.values.iter().any(|v| lc(v) == key) {
                            Lookup::Found(sub("@ref"))
                        } else {
                            Lookup::Missing(t.name.clone())
                        }
                    } else {
                        // predefined items are not read: anything
                        Lookup::Found(sub("@ref"))
                    }
                }
                Role::Ref | Role::Object => {
                    if method {
                        let std: &[(&str, &str)] = &[
                            ("ПолучитьОбъект", "@object"), ("Пустая", "Булево"), ("Метаданные", ""), ("УникальныйИдентификатор", "УникальныйИдентификатор"),
                            ("ПолучитьИмяПредопределенного", "Строка"), ("Записать", ""), ("Удалить", ""), ("Заблокировать", ""), ("Разблокировать", ""),
                            ("Заблокирован", "Булево"), ("Прочитать", ""), ("Заполнить", ""), ("ПроверитьЗаполнение", "Булево"), ("ЭтоНовый", "Булево"),
                            ("Скопировать", "@object"), ("УстановитьПометкуУдаления", ""), ("ПолучитьСсылкуНового", "@ref"), ("УстановитьСсылкуНового", ""),
                            ("УстановитьНовыйКод", ""), ("УстановитьНовыйНомер", ""), ("ПолучитьФорму", ""), ("ВыбратьИзменения", ""), ("Модифицированность", "Булево"),
                            ("ОбменДанными", ""), ("ПолучитьВремя", "Дата"), ("УстановитьВремя", ""), ("Движения", ""), ("ДополнительныеСвойства", "Структура"),
                            // hierarchical catalogs and charts, documents (the platform's context help)
                            ("Уровень", "Число"), ("ПолныйКод", "Строка"), ("ПолноеНаименование", "Строка"), ("ПринадлежитЭлементу", "Булево"),
                            ("МоментВремени", ""), ("ПолучитьМакет", ""), ("УстановитьКомментарийВерсииИсторииДанных", ""),
                        ];
                        if let Some((_, r)) = std.iter().find(|(n, _)| lc(n) == key) {
                            return Lookup::Found(sub(r));
                        }
                        if role == Role::Object && obj.object_methods.as_ref().is_some_and(|v| v.contains(&key)) {
                            return Lookup::Found(TySet::any());
                        }
                        Lookup::Missing(t.name.clone())
                    } else {
                        if let Some((_, r)) = kind.standard.iter().find(|(n, _)| lc(n) == key) {
                            return Lookup::Found(sub(r));
                        }
                        if let Some((_, ty)) = obj.attrs.iter().find(|(n, _)| lc(n) == key) {
                            return Lookup::Found(ty.clone());
                        }
                        if let Some((_, cols)) = obj.tables.iter().find(|(n, _)| lc(n) == key) {
                            let mut fields = cols.clone();
                            fields.insert("НомерСтроки".into(), TySet::of("Число"));
                            if let Some(r) = &ref_t {
                                fields.insert("Ссылка".into(), TySet::of(r));
                            }
                            let row = Ty { name: "СтрокаТабличнойЧасти".into(), item: None, fields: Some(fields) };
                            return Lookup::Found(TySet::one(Ty { name: "ТабличнаяЧасть".into(), item: Some(Box::new(TySet::one(row))), fields: None }));
                        }
                        Lookup::Missing(t.name.clone())
                    }
                }
            };
        }
        // a query with a known text: its result, selection and table have its columns
        if let Some(cols) = &t.fields {
            let with = |name: &str| Ty { name: name.into(), item: None, fields: Some(cols.clone()) };
            let rkey = platform::member_key(&t.name, name);
            match (t.key().as_str(), rkey.as_str(), method) {
                ("запрос", "выполнить", true) => return Lookup::Found(TySet::one(with("РезультатЗапроса"))),
                ("результатзапроса", "выбрать", true) | ("выборкаизрезультатазапроса", "выбрать", true) => return Lookup::Found(TySet::one(with("ВыборкаИзРезультатаЗапроса"))),
                ("результатзапроса", "выгрузить", true) => {
                    let row = with("СтрокаТаблицыЗначений");
                    return Lookup::Found(TySet::one(Ty { name: "ТаблицаЗначений".into(), item: Some(Box::new(TySet::one(row))), fields: None }));
                }
                ("выборкаизрезультатазапроса" | "строкатаблицызначений", _, false) => {
                    return match cols.iter().find(|(k, _)| lc(k) == key) {
                        Some((_, ty)) => Lookup::Found(ty.clone()),
                        // a member of the platform type (Выборка.Количество...) is not a column
                        None if platform::info(&t.name).is_some_and(|i| i.members.contains_key(&key)) => Lookup::Unknown,
                        None => Lookup::Missing(format!("{} (колонки запроса: {})", t.name, cols.keys().cloned().collect::<Vec<_>>().join(", "))),
                    };
                }
                _ => {}
            }
        }
        // form data, the form and its items: the fields read from the form and the configuration; any other
        // name may be added by code (a platform member keeps its type)
        if !method && matches!(t.key().as_str(), "данныеформыструктура" | "данныеформыэлементколлекции" | "формаклиентскогоприложения" | "всеэлементыформы") {
            if let Some((_, ty)) = t.fields.as_ref().and_then(|f| f.iter().find(|(k, _)| lc(k) == key)) {
                return Lookup::Found(ty.clone());
            }
        }
        // a row of a tabular section: its columns
        if t.key() == "строкатабличнойчасти" {
            return match (&t.fields, method) {
                (Some(f), false) => match f.iter().find(|(k, _)| lc(k) == key) {
                    Some((_, ty)) => Lookup::Found(ty.clone()),
                    None => Lookup::Missing("СтрокаТабличнойЧасти".into()),
                },
                _ => Lookup::Unknown,
            };
        }
        // the platform's types
        let Some(info) = platform::info(&t.name) else { return Lookup::Unknown };
        if !method && info.keys {
            return match &t.fields {
                Some(f) => match f.iter().find(|(k, _)| lc(k) == key) {
                    Some((_, ty)) => Lookup::Found(ty.clone()),
                    None => Lookup::Missing(format!("{} (ключи: {})", t.name, if f.is_empty() { "нет".into() } else { f.keys().cloned().collect::<Vec<_>>().join(", ") })),
                },
                None => Lookup::Unknown,
            };
        }
        match info.members.get(&key).filter(|m| m.method == method) {
            Some(mem) => Lookup::Found(resolve(&mem.ret, Some(t))),
            None => {
                let closed = if method { info.closed_methods } else { info.closed_props };
                if closed { Lookup::Missing(t.name.clone()) } else { Lookup::Unknown }
            }
        }
    }
}

enum Lookup {
    Found(TySet),
    Missing(String),
    Unknown,
}

impl TySet {
    /// The type without Неопределено, or itself if that is all it is.
    fn defined_or_self(&self) -> TySet {
        let d = self.defined();
        if d.tys.is_empty() { self.clone() } else { d }
    }
}

/// The type of the object whose module this is (`СправочникОбъект.Валюты` for `Catalogs/Валюты/Ext/ObjectModule.bsl`
/// or `Catalogs/Валюты/ObjectModule.bsl` of EDT).
fn this_type(path: &str, cfg: &Meta) -> Option<String> {
    let p = std::path::Path::new(path);
    if !p.file_name()?.to_str()?.eq_ignore_ascii_case("ObjectModule.bsl") {
        return None;
    }
    let mut parts: Vec<&str> = p.iter().filter_map(|x| x.to_str()).collect();
    parts.pop();
    if parts.last() == Some(&"Ext") {
        parts.pop();
    }
    let name = parts.pop()?;
    let dir = parts.pop()?;
    let kind = meta::KINDS.iter().find(|k| k.dir == dir)?;
    let obj = kind.object?;
    cfg.object(kind, name)?;
    Some(format!("{}.{name}", obj.0))
}

/// A field of the query language in English (`Ref`, `Description`) by its Russian name.
fn query_word(w: &str) -> &str {
    match w.to_lowercase().as_str() {
        "ref" => "Ссылка",
        "code" => "Код",
        "description" => "Наименование",
        "date" => "Дата",
        "number" => "Номер",
        "posted" => "Проведен",
        "deletionmark" => "ПометкаУдаления",
        "parent" => "Родитель",
        "owner" => "Владелец",
        "isfolder" => "ЭтоГруппа",
        "predefined" => "Предопределенный",
        "linenumber" => "НомерСтроки",
        _ => w,
    }
}

/// The type of a field of a table the query reads (`Справочник.Валюты`, field path `Курс`, `Родитель.Код`):
/// from the configuration; a field it does not show — not known. A field through a reference may be NULL.
fn query_field(m: &Meta, dir: &str, obj: &str, table: Option<&str>, path: &[&str]) -> TySet {
    let Some(kind) = meta::KINDS.iter().find(|k| k.dir == dir) else { return TySet::any() };
    let Some(first) = path.first().map(|w| query_word(w)) else { return TySet::any() };
    let ref_t = kind.reference.map(|r| format!("{}.{obj}", r.0));
    if m.object(kind, obj).is_none() {
        return TySet::any();
    }
    let mut t = match table {
        Some(tab) => {
            let Some(o) = m.object(kind, obj) else { return TySet::any() };
            match first {
                "Ссылка" => ref_t.as_deref().map(TySet::of).unwrap_or_else(TySet::any),
                "НомерСтроки" => TySet::of("Число"),
                f => o.tables.iter().find(|(n, _)| lc(n) == lc(tab)).and_then(|(_, cols)| cols.iter().find(|(n, _)| lc(n) == lc(f))).map(|(_, t)| t.clone()).unwrap_or_else(TySet::any),
            }
        }
        None => object_field(m, kind, obj, first),
    };
    // `Т.Контрагент.ИНН`: through a reference (an empty one gives NULL)
    for seg in &path[1..] {
        if t.unknown() || t.tys.len() != 1 {
            return TySet::any();
        }
        let Some((k, Role::Ref, o)) = meta::split_type(&t.tys[0].name) else { return TySet::any() };
        t = object_field(m, k, &o, query_word(seg));
        if t.unknown() {
            return t;
        }
        t = t.union(&TySet::of("Null"));
    }
    t
}

/// A standard field or an attribute of an object of the configuration.
fn object_field(m: &Meta, kind: &meta::Kind, obj: &str, field: &str) -> TySet {
    let Some(o) = m.object(kind, obj) else { return TySet::any() };
    if let Some((_, r)) = kind.standard.iter().find(|(n, _)| lc(n) == lc(field)) {
        return match *r {
            "@ref" => kind.reference.map(|x| TySet::of(&format!("{}.{obj}", x.0))).unwrap_or_else(TySet::any),
            "" => TySet::any(),
            x => super::parse(x),
        };
    }
    if lc(field) == "ссылка" {
        return kind.reference.map(|x| TySet::of(&format!("{}.{obj}", x.0))).unwrap_or_else(TySet::any);
    }
    o.attrs.iter().find(|(n, _)| lc(n) == lc(field)).map(|(_, t)| t.clone()).unwrap_or_else(TySet::any)
}

/// `ЭтаФорма` of a form module: the form with its attributes and `Элементы` (the items by their kinds) as fields.
fn form_type(f: &Form, cfg: Option<&Meta>) -> Ty {
    let mut fields = BTreeMap::new();
    for (name, raws) in &f.attrs {
        let mut set = TySet::default();
        for r in raws {
            let one = match r {
                Raw::Ty(t) => TySet::one(t.clone()),
                Raw::Object(o) => TySet::one(form_object(o, cfg)),
                Raw::Table(cols) => TySet::one(form_collection(cols.clone())),
                Raw::Tree => TySet::of("ДанныеФормыДерево"),
                Raw::List => TySet::of("СписокЗначений"),
                Raw::DynamicList => TySet::of("ДинамическийСписок"),
                Raw::Unknown => TySet::any(),
            };
            set = set.union(&one);
        }
        if set.tys.is_empty() {
            set.any = true;
        }
        fields.insert(name.clone(), set);
    }
    let items: BTreeMap<String, TySet> = f.items.iter().map(|(n, k)| (n.clone(), TySet::of(k))).collect();
    let items = TySet::one(Ty { name: "ВсеЭлементыФормы".into(), item: None, fields: Some(items) });
    fields.entry("Элементы".into()).or_insert(items);
    Ty { name: "ФормаКлиентскогоПриложения".into(), item: None, fields: Some(fields) }
}

/// A collection of form data (a table attribute, a tabular section of the main attribute) with these columns.
fn form_collection(mut cols: BTreeMap<String, TySet>) -> Ty {
    cols.entry("НомерСтроки".into()).or_insert_with(|| TySet::of("Число"));
    let row = Ty { name: "ДанныеФормыЭлементКоллекции".into(), item: None, fields: Some(cols) };
    Ty { name: "ДанныеФормыКоллекция".into(), item: Some(Box::new(TySet::one(row))), fields: None }
}

/// The form data of a configuration object (`Объект` of an item form): its attributes and tabular sections.
fn form_object(obj_type: &str, cfg: Option<&Meta>) -> Ty {
    let unknown = Ty { name: "ДанныеФормыСтруктура".into(), item: None, fields: None };
    let Some((kind, _, name)) = meta::split_type(obj_type) else { return unknown };
    let Some(obj) = cfg.and_then(|c| c.object(kind, &name)) else { return unknown };
    let ref_t = kind.reference.map(|r| format!("{}.{name}", r.0));
    let mut fields = BTreeMap::new();
    for (n, r) in kind.standard {
        let t = match *r {
            "@ref" => ref_t.as_deref().map(TySet::of).unwrap_or_else(TySet::any),
            "" => TySet::any(),
            x => super::parse(x),
        };
        fields.insert(n.to_string(), t);
    }
    for (n, t) in &obj.attrs {
        fields.insert(n.clone(), t.clone());
    }
    for (n, cols) in &obj.tables {
        fields.insert(n.clone(), TySet::one(form_collection(cols.clone())));
    }
    Ty { name: "ДанныеФормыСтруктура".into(), item: None, fields: Some(fields) }
}

/// Joins the variables of another branch into these.
/// The known types of a value (none when it is not known).
fn owners(t: &TySet) -> Vec<String> {
    if t.unknown() {
        return vec![];
    }
    t.defined().tys.iter().map(|x| x.name.clone()).collect()
}

fn merge_into(out: &mut HashMap<String, Var>, other: &HashMap<String, Var>) {
    // a text known on one way only is not known after the ways join
    for (k, o) in out.iter_mut() {
        if other.get(k).is_none_or(|v| v.text != o.text) {
            o.text = None;
        }
    }
    for (k, v) in other {
        match out.get_mut(k) {
            Some(o) => {
                if o.ty != v.ty {
                    o.ty = o.ty.union(&v.ty);
                }
                o.assigned |= v.assigned;
                o.narrowed &= v.narrowed;
                o.external |= v.external;
                if o.declared.is_none() {
                    o.declared = v.declared.clone();
                }
            }
            None => {
                out.insert(k.clone(), Var { text: None, ..v.clone() });
            }
        }
    }
}

/// The variables a method assigns (`Х = ...`) anywhere in its body (lowercase).
fn assigned_names(m: &Module, method: Node) -> std::collections::HashSet<String> {
    let mut out = std::collections::HashSet::new();
    let mut stack = vec![method];
    while let Some(n) = stack.pop() {
        if n.kind() == "assignment_statement" {
            if let Some(l) = n.child_by_field_name("left").filter(|l| l.kind() == "identifier") {
                out.insert(lc(m.src(l)));
            }
        }
        stack.extend(named(n));
    }
    out
}

fn only_undefined(t: &TySet) -> bool {
    !t.any && !t.tys.is_empty() && t.tys.iter().all(|x| matches!(x.key().as_str(), "неопределено" | "null"))
}

/// `Новый Массив; // Массив Из Строка`: the declared type, with the keys/elements the value already has.
fn merge_declared(value: &TySet, declared: &TySet) -> TySet {
    if value.unknown() {
        return declared.clone();
    }
    let mut d = declared.clone();
    for t in &mut d.tys {
        if t.fields.is_none() {
            if let Some(v) = value.tys.iter().find(|v| v.key() == t.key()) {
                t.fields = v.fields.clone();
            }
        }
    }
    d
}

fn is_call(n: Node) -> bool {
    let mut x = n;
    loop {
        match x.kind() {
            "expression" => match named(x).first() {
                Some(c) => x = *c,
                None => return false,
            },
            "method_call" | "call_expression" => return true,
            _ => return false,
        }
    }
}

fn literal(kind: &str, text: &str) -> TySet {
    match kind {
        "number" => TySet::of("Число"),
        "string" | "multiline_string" => TySet::of("Строка"),
        "date" => TySet::of("Дата"),
        "boolean" => TySet::of("Булево"),
        "UNDEFINED_KEYWORD" => TySet::of("Неопределено"),
        "NULL_KEYWORD" => TySet::of("Null"),
        _ => match text.to_lowercase().as_str() {
            "неопределено" | "undefined" => TySet::of("Неопределено"),
            "null" => TySet::of("Null"),
            "истина" | "ложь" | "true" | "false" => TySet::of("Булево"),
            _ => TySet::any(),
        },
    }
}

/// The text of a string constant argument (`"К1, К2"`).
fn string_value(m: &Module, n: Node) -> Option<String> {
    let mut x = n;
    loop {
        match x.kind() {
            "expression" | "const_expression" => x = *named(x).first()?,
            "string" | "multiline_string" => return Some(super::query::literal_text(m.src(x))),
            _ => return None,
        }
    }
}

/// The arguments of a call by position: an expression, or the `,` / `)` after a skipped one (`Ф(1, , 3)`).
/// Comments between the arguments are not arguments.
fn arg_slots(args: Node) -> Vec<Node> {
    let mut out = Vec::new();
    let mut filled = false;
    let mut any_comma = false;
    for k in kids(args) {
        match k.kind() {
            "(" => {}
            "," | ")" => {
                if k.kind() == "," {
                    any_comma = true;
                }
                if !filled && (k.kind() == "," || any_comma) {
                    out.push(k);
                }
                filled = false;
            }
            "line_comment" => {}
            _ if k.is_named() => {
                out.push(k);
                filled = true;
            }
            _ => {}
        }
    }
    out
}

/// A skipped argument (`Ф(1, , 3)`).
fn is_empty_slot(n: Node) -> bool {
    matches!(n.kind(), "," | ")")
}

/// A type of the table's return column: `Число|Неопределено`, `@item`, `Массив Из Строка`.
fn resolve(ret: &str, owner: Option<&Ty>) -> TySet {
    if ret.is_empty() {
        return TySet::any();
    }
    let mut out = TySet::default();
    for part in ret.split('|') {
        let p = match part {
            "@item" | "@value" => owner.and_then(|o| o.item.as_deref().cloned()).unwrap_or_else(TySet::any),
            x if x.contains("@item") => {
                // `Массив Из @item`
                let mut t = super::parse(&x.replace("@item", "Произвольный"));
                for ty in &mut t.tys {
                    if ty.item.is_some() {
                        ty.item = owner.and_then(|o| o.item.clone());
                    }
                }
                t
            }
            "@self" => owner.map(|o| TySet::one(o.clone())).unwrap_or_else(TySet::any),
            x => super::parse(x),
        };
        out = out.union(&p);
    }
    out
}

/// What `Для Каждого Х Из Коллекция` gives.
fn item_of(t: &TySet) -> TySet {
    if t.unknown() {
        return TySet::any();
    }
    let mut out = TySet::default();
    for x in &t.tys {
        let one = if let Some(i) = &x.item {
            match x.key().as_str() {
                // a map gives КлючИЗначение with its value type
                "соответствие" | "фиксированноесоответствие" => TySet::one(Ty { name: "КлючИЗначение".into(), item: Some(i.clone()), fields: None }),
                _ => (**i).clone(),
            }
        } else if let Some(it) = platform::info(&x.name).and_then(|i| i.item.clone()) {
            TySet::of(&it)
        } else {
            return TySet::any();
        };
        out = out.union(&one);
    }
    if out.tys.is_empty() { TySet::any() } else { out }
}

/// What `Коллекция[Индекс]` gives.
fn item_or_value(t: &TySet) -> TySet {
    if t.unknown() {
        return TySet::any();
    }
    let mut out = TySet::default();
    for x in &t.tys {
        match &x.item {
            Some(i) => out = out.union(i),
            None => return TySet::any(),
        }
    }
    if out.tys.is_empty() { TySet::any() } else { out }
}

fn list(v: &[&String]) -> String {
    v.iter().map(|s| format!("«{s}»")).collect::<Vec<_>>().join(", ")
}
