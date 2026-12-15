//! FileSystemAccess (off by default): file system methods and objects.
use super::{find_method::mark_calls, use_system_information::new_type, Rule};
use crate::module::is_name;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "FileSystemAccess", kind: "VULNERABILITY", severity: "MAJOR", default_on: false, check };

const NEW: &[&str] = &[
    "File", "Файл", "xBase", "HTMLWriter", "ЗаписьHTML", "HTMLReader", "ЧтениеHTML", "FastInfosetReader",
    "ЧтениеFastInfoset", "FastInfosetWriter", "ЗаписьFastInfoset", "XSLTransform", "ПреобразованиеXSL", "ZipFileWriter",
    "ЗаписьZipФайла", "ZipFileReader", "ЧтениеZipФайла", "TextReader", "ЧтениеТекста", "TextWriter", "ЗаписьТекста",
    "TextExtraction", "ИзвлечениеТекста", "BinaryData", "ДвоичныеДанные", "FileStream", "ФайловыйПоток",
    "FileStreamsManager", "МенеджерФайловыхПотоков", "DataWriter", "ЗаписьДанных", "DataReader", "ЧтениеДанных",
];
const GLOBAL: &[&str] = &[
    "ЗначениеВФайл", "ValueToFile", "КопироватьФайл", "FileCopy", "ОбъединитьФайлы", "MergeFiles", "ПереместитьФайл",
    "MoveFile", "РазделитьФайл", "SplitFile", "СоздатьКаталог", "CreateDirectory", "УдалитьФайлы", "DeleteFiles",
    "КаталогПрограммы", "BinDir", "КаталогВременныхФайлов", "TempFilesDir", "КаталогДокументов", "DocumentsDir",
    "РабочийКаталогДанныхПользователя", "UserDataWorkDir", "НачатьПодключениеРасширенияРаботыСФайлами",
    "BeginAttachingFileSystemExtension", "НачатьУстановкуРасширенияРаботыСФайлами", "BeginInstallFileSystemExtension",
    "УстановитьРасширениеРаботыСФайлами", "InstallFileSystemExtension", "УстановитьРасширениеРаботыСФайламиАсинх",
    "InstallFileSystemExtensionAsync", "ПодключитьРасширениеРаботыСФайламиАсинх", "AttachFileSystemExtensionAsync",
    "КаталогВременныхФайловАсинх", "TempFilesDirAsync", "КаталогДокументовАсинх", "DocumentsDirAsync",
    "НачатьПолучениеКаталогаВременныхФайлов", "BeginGettingTempFilesDir", "НачатьПолучениеКаталогаДокументов",
    "BeginGettingDocumentsDir", "НачатьПолучениеРабочегоКаталогаДанныхПользователя", "BeginGettingUserDataWorkDir",
    "РабочийКаталогДанныхПользователяАсинх", "UserDataWorkDirAsync", "КопироватьФайлАсинх", "CopyFileAsync",
    "НайтиФайлыАсинх", "FindFilesAsync", "НачатьКопированиеФайла", "BeginCopyingFile", "НачатьПеремещениеФайла",
    "BeginMovingFile", "НачатьПоискФайлов", "BeginFindingFiles", "НачатьСозданиеДвоичныхДанныхИзФайла",
    "BeginCreateBinaryDataFromFile", "НачатьСозданиеКаталога", "BeginCreatingDirectory", "НачатьУдалениеФайлов",
    "BeginDeletingFiles", "ПереместитьФайлАсинх", "MoveFileAsync", "СоздатьДвоичныеДанныеИзФайлаАсинх",
    "CreateBinaryDataFromFileAsync", "СоздатьКаталогАсинх", "CreateDirectoryAsync", "УдалитьФайлыАсинх", "DeleteFilesAsync",
];
const MSG: &str = "Проверьте обращение к файловой системе";

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = mark_calls(m, r, GLOBAL, true, false, MSG);
    for n in m.of_kind(&["new_expression", "new_expression_method"]) {
        if new_type(m, n).is_some_and(|t| is_name(&t, NEW)) {
            out.push(r.node(m, n, MSG));
        }
    }
    out
}
