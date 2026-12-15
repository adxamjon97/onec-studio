//! queryStandardFieldNames of query-builder-core.js: the standard fields a query can read by table kind.
pub const ENGLISH: &[&str] = &["Ref", "DeletionMark", "Predefined", "PredefinedDataName", "DataVersion", "Presentation", "Code", "Description", "Parent", "Owner", "IsFolder", "Number", "Date", "Posted", "PointInTime", "Started", "Completed", "HeadTask", "Executed", "BusinessProcess", "RoutePoint", "ThisNode", "SentNo", "ReceivedNo", "Order", "ValueType", "ActionPeriodIsBasic", "ExtDimensionType", "OffBalance", "Kind", "ExtDimensionTypes", "BaseCalculationTypes", "LeadingCalculationTypes", "DisplacingCalculationTypes", "RoutePoints", "LineNumber", "Period", "Recorder", "Active", "RecordType", "Type", "Account", "Value", "Name"];
pub const OBJECT_EXTRA: &[&str] = &["Ссылка", "ПометкаУдаления", "Предопределенный", "ИмяПредопределенныхДанных", "ВерсияДанных", "Представление", "Код", "Наименование", "Родитель", "Владелец", "ЭтоГруппа", "Номер", "Дата", "Проведен", "МоментВремени", "Стартован", "Завершен", "ВедущаяЗадача", "Выполнена", "БизнесПроцесс", "ТочкаМаршрута", "ЭтотУзел", "НомерОтправленного", "НомерПринятого", "Вид", "ЗапретитьИспользованиеВНовыхЗаписях", "Порядок", "ТипЗначения", "ПериодДействияБазовый", "ВидСубконто", "Забалансовый", "ВидыСубконто", "БазовыеВидыРасчета", "ВедущиеВидыРасчета", "ВытесняющиеВидыРасчета", "ТочкиМаршрута"];
pub const REGISTER_EXTRA: &[&str] = &["Период", "Регистратор", "НомерСтроки", "Активность", "ВидДвижения", "МоментВремени", "Представление"];
pub const JOURNAL_EXTRA: &[&str] = &["Тип", "МоментВремени", "Ссылка", "Представление"];

pub fn query_standard_field_names(kind: &str) -> Vec<&'static str> {
    let extra = if kind == "DocumentJournal" { JOURNAL_EXTRA } else if kind.ends_with("Register") { REGISTER_EXTRA } else { OBJECT_EXTRA };
    ENGLISH.iter().chain(extra.iter()).copied().collect()
}
