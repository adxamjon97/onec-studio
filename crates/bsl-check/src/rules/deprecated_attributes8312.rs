//! DeprecatedAttributes8312: chart and form-group properties renamed in platform 8.3.12
//! (`Диаграмма.ОтображатьЛегенду`, `ОбластьПостроенияДиаграммы.ОтображатьШкалу`, ...).
use super::Rule;
use crate::{Diagnostic, Module};
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "DeprecatedAttributes8312", kind: "CODE_SMELL", severity: "INFO", default_on: true, check };

/// (deprecated property, what to use instead).
type Renames = &'static [(&'static str, &'static str)];

/// (object names, (deprecated property, what to use instead)).
const GROUPS: &[(&[&str], Renames)] = &[
    (
        &["ОбластьПостроенияДиаграммы", "ChartPlotArea"],
        &[
            ("ОтображатьШкалу", "ОтображатьШкалы"), ("ShowScale", "ShowScales"),
            ("ЛинииШкалы", "ЛинииШкал"), ("ЦветШкалы", "ЦветШкал"),
            ("ОтображатьПодписиШкалыСерий", "ШкалаСерий.ПоложениеПодписейШкалы"), ("ShowSeriesScaleLabels", "SeriesScale.ScaleLabelLocation"),
            ("ОтображатьПодписиШкалыТочек", "ШкалаТочек.ПоложениеПодписейШкалы"), ("ShowPointsScaleLabels", "PointsScale.ScaleLabelLocation"),
            ("ОтображатьПодписиШкалыЗначений", "ШкалаЗначений.ПоложениеПодписейШкалы"), ("ShowValuesScaleLabels", "ValuesScale.ScaleLabelLocation"),
            ("ОтображатьЛинииЗначенийШкалы", "ШкалаЗначений.ОтображениеЛинийСетки"), ("ShowScaleValueLines", "ValuesScale.GridLinesShowMode"),
            ("ФорматШкалыЗначений", "ШкалаЗначений.ФорматПодписей"), ("ValueScaleFormat", "ValuesScale.LabelFormat"),
            ("ОриентацияМеток", "ШкалаТочек.ОриентацияПодписей"), ("LabelsOrientation", "PointsScale.LabelOrientation"),
        ],
    ),
    (
        &["Диаграмма", "Chart", "ДиаграммаГанта", "GanttChart", "СводнаяДиаграмма", "PivotChart"],
        &[
            ("ОтображатьЛегенду", "одно из свойств ОбластьЛегендыДиаграммы, ОбластьЛегендыДиаграммыГанта или ОбластьЛегендыСводнойДиаграммы"),
            ("ShowLegend", "one of the properties of ChartLegendArea, GanttChartLegendArea or PivotChartLegendArea"),
            ("ОтображатьЗаголовок", "одно из свойств ОбластьЗаголовкаДиаграммы, ОбластьЗаголовкаДиаграммыГанта или ОбластьЗаголовкаСводнойДиаграммы"),
            ("ShowTitle", "one of the properties of ChartTitleArea, GanttChartTitleArea or PivotChartTitleArea"),
            ("МаксимальноеКоличествоЦветовГрадиентнойПалитры", "ОписаниеПалитрыЦветов.МаксимальноеКоличествоЦветовГрадиентнойПалитры"),
            ("GradientPaletteMaxColors", "ColorPaletteDescription.GradientPaletteMaxColors"),
        ],
    ),
    (
        &["ГруппировкаПодчиненныхЭлементовФормы", "ChildFormItemsGroup"],
        &[("Горизонтальная", "ГоризонтальнаяВсегда"), ("Horizontal", "AlwaysHorizontal")],
    ),
];

fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// The first name of an access chain.
fn first<'a>(n: Node<'a>) -> Option<Node<'a>> {
    let mut n = n;
    loop {
        if n.kind() == "identifier" {
            return Some(n);
        }
        n = n.named_child(0)?;
    }
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for p in m.of_kind(&["property"]) {
        let (Some(dot), Some(chain)) = (p.prev_sibling(), p.parent()) else { continue };
        let Some(start) = chain.named_child(0).and_then(first) else { continue };
        let (obj, name) = (m.src(start), m.src(p));
        // only `Объект.Свойство` itself, not `Что-то.Объект.Свойство`
        let direct = chain.named_child(0) == Some(start)
            || chain.named_child(0).is_some_and(|c| c.kind() == "access" && c.named_child(0) == Some(start));
        if !direct {
            continue;
        }
        // `ОриентацияМетокДиаграммы.Х`: the old name of the enumeration
        if same(obj, "ОриентацияМетокДиаграммы") {
            out.push(r.at(m, (m.pos(start.start_position()), m.pos(p.end_position())), "Используется старое наименование \"ОриентацияМетокДиаграммы\". Вместо него необходимо использовать \"ОриентацияПодписейДиаграммы\""));
            continue;
        }
        for (objects, props) in GROUPS {
            if !objects.iter().any(|o| same(o, obj)) {
                continue;
            }
            if let Some((_, new)) = props.iter().find(|(o, _)| same(o, name)) {
                out.push(r.at(m, (m.pos(dot.start_position()), m.pos(p.end_position())), format!("Атрибут \"{name}\" устарел. Вместо него стоит использовать {new}")));
            }
        }
    }
    out
}
