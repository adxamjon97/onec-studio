//! UsingSynchronousCalls: synchronous calls of extensions, add-ins and file dialogs in client code, where the
//! configuration forbids them. Server modules and server methods are not checked.
use super::{module_type, ModuleType, Rule};
use crate::module::{is_directive, is_name};
use crate::{config, Diagnostic, Module};

pub static RULE: Rule = Rule { key: "UsingSynchronousCalls", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };

/// The synchronous method (lower case) and what to call instead.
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
    ("подключитьрасширениеработыскриптографией", "НачатьПодключениеРасширенияРаботыСКриптографией"),
    ("attachcryptoextension", "BeginAttachingCryptoExtension"),
    ("подключитьрасширениеработысфайлами", "НачатьПодключениеРасширенияРаботыСФайлами"),
    ("attachfilesystemextension", "BeginAttachingFileSystemExtension"),
    ("поместитьфайл", "НачатьПомещениеФайла"),
    ("putfile", "BeginPutFile"),
    ("копироватьфайл", "НачатьКопированиеФайла"),
    ("filecopy", "BeginCopyingFile"),
    ("переместитьфайл", "НачатьПеремещениеФайла"),
    ("movefile", "BeginMovingFile"),
    ("найтифайлы", "НачатьПоискФайлов"),
    ("findfiles", "BeginFindingFiles"),
    ("удалитьфайлы", "НачатьУдалениеФайлов"),
    ("deletefiles", "BeginDeletingFiles"),
    ("создатькаталог", "НачатьСозданиеКаталога"),
    ("createdirectory", "BeginCreatingDirectory"),
    ("каталогвременныхфайлов", "НачатьПолучениеКаталогаВременныхФайлов"),
    ("tempfilesdir", "BeginGettingTempFilesDir"),
    ("каталогдокументов", "НачатьПолучениеКаталогаДокументов"),
    ("documentsdir", "BeginGettingDocumentsDir"),
    ("рабочийкаталогданныхпользователя", "НачатьПолучениеРабочегоКаталогаДанныхПользователя"),
    ("userdataworkdir", "BeginGettingUserDataWorkDir"),
    ("получитьфайлы", "НачатьПолучениеФайлов"),
    ("getfiles", "BeginGettingFiles"),
    ("поместитьфайлы", "НачатьПомещениеФайлов"),
    ("putfiles", "BeginPuttingFiles"),
    ("запроситьразрешениепользователя", "НачатьЗапросРазрешенияПользователя"),
    ("requestuserpermission", "BeginRequestingUserPermission"),
    ("запуститьприложение", "НачатьЗапускПриложения"),
    ("runapp", "BeginRunningApplication"),
];

fn client_module(path: &str) -> bool {
    match module_type(path) {
        ModuleType::Command | ModuleType::Form | ModuleType::ManagedApplication | ModuleType::OrdinaryApplication => true,
        // A common module without client flags is a server one.
        ModuleType::Common => {
            let yes = |p: &str| config::object_property(path, p).is_some_and(|v| v == "true");
            config::object_file(path).is_none() || yes("ClientManagedApplication") || yes("ClientOrdinaryApplication")
        }
        _ => false,
    }
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    if config::property(&m.path, "SynchronousPlatformExtensionAndAddInCallUseMode").is_some_and(|v| v.eq_ignore_ascii_case("Use"))
        || !client_module(&m.path)
    {
        return vec![];
    }
    let mut out = Vec::new();
    for n in m.of_kind(&["method_call"]) {
        if n.prev_sibling().is_some_and(|p| p.kind() == ".") {
            continue;
        }
        // Server methods may call them.
        let server = m.method_of(n).is_some_and(|f| {
            f.annotations().into_iter().filter(|a| is_directive(m, *a)).next_back().is_some_and(|a| {
                is_name(m.src(a).trim_start_matches('&').trim(), &["НаСервере", "AtServer", "НаСервереБезКонтекста", "AtServerNoContext"])
            })
        });
        if server {
            continue;
        }
        let Some(name) = n.child_by_field_name("name") else { continue };
        let name = m.src(name);
        if let Some((_, instead)) = PAIRS.iter().find(|(k, _)| *k == name.to_lowercase()) {
            out.push(r.node(m, n, format!("Вместо синхронного метода `{name}` необходимо использовать `{instead}`")));
        }
    }
    out
}
