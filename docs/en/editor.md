# 1C Studio «Editor» — guide

English · [Русский](../ru/editor.md) · [Oʻzbekcha](../uz/editor.md)

The «Editor» section works with 1C sources — an XML dump (Designer, ibcmd, `edtconv cf2xml`) or a 1C:EDT project —
without Designer and without EDT: editing modules and forms, new objects, queries, git, and building `.cf`/`.cfe`/`.epf`
with our converter. The guide follows version 0.16. The screenshots are the window on a virtual screen with demo
projects.

## 1. Projects and modules

On the left: the projects of the workspace (buttons above the tree: open a folder, an EDT workspace, refresh) and the
object tree with search (Ctrl+P). A module opens in a tab; on the right — project details, the build (Ctrl+B, «Build
project») and the outline of the module. At the bottom — «Problems»: the BSL check on every change.

![Object module](../img/editor/02-module.png)

## 2. Completion

Completion appears by itself after a dot and two letters (or Ctrl+Space): the module's procedures and variables, the
project's common modules and their export methods, metadata objects, platform methods. Inside a call — parameter hints;
F1 — the help article. The help is taken from the installed 1C platform (`shcntx_ru.hbk`); 1C Studio does not ship it.

![Completion](../img/editor/12-complete.png)
![Call parameters](../img/editor/13-params.png)

Completion knows the attributes of objects: the type is followed along a chain (`Документы.X.СоздатьДокумент()`,
`.Ссылка`, a reference attribute, `.ТЧ.Добавить()`), through variables and `Для Каждого … Из`; in a form module —
`Объект.`, in an object module — `ЭтотОбъект.`.

![Document attributes in completion](../img/editor/28-attrs-document.png)

## 3. Forms

The «Form» tab of a form module: the element tree, a sketch of the form and the properties of the selected element by
its kind. «＋ Field» — from the attributes of the form and the object (Boolean becomes a check box), «＋ Button» — for a
command; on the «Events» tab — «＋ create» (the event in the form and a procedure stub in the module, with its compiler
directive and parameters).

![Form element properties](../img/editor/16-form-props.png)

Attributes can be dragged from the list under the tree onto the sketch or into the tree; a tabular section becomes a
table with all its columns. Forms of EDT projects (`Form.form`) are edited the same way and written back; without
edits the file does not change.

![Dragging an attribute](../img/editor/30-form-drag.png)
![A form of an EDT project](../img/editor/32-edt-form.png)

## 4. Changes — git

The «Changes» button (when the project is in git): changed files, a diff against the last commit (a click on a line
goes to that line of the module), committing the checked files, «Revert file» with a confirmation, the last commits.
The program never pushes.

![Changes](../img/editor/19-git-diff.png)

## 5. Query builder

Ctrl+Shift+Q or the button above the text. The configuration's tables with fields and types (register virtual tables
included); a double click adds a table or a field; a second table is joined by itself on the referencing field. Tabs
«Joins», «Conditions», «Order», «Text»; «Insert into the module» replaces the old text or inserts a whole statement.
A query the builder cannot show (a batch, UNION, TOTALS…) is left unchanged, with an explanation.

![Query builder](../img/editor/22-query-builder.png)

## 6. New objects and adoption

The «＋» button above the tree (Ctrl+Shift+N). «Create» — 9 kinds (common module, constant, catalog, document,
enumeration, report, data processor, information and accumulation registers); the name is checked, the synonym is
made from the name. In an extension — «Adopt from the configuration»: search by name and kind, objects already adopted
are grey. The same from the command line: `edtconv object list|new|adopt <project> [Kind] [Name]`.

![New object](../img/editor/33-new-object.png)
![Adoption](../img/editor/35-adopt.png)

## 7. Build and load into an infobase

«Build project» (Ctrl+B) writes `.cf`, `.cfe` or `.epf` with our converter — no platform and no Java. «Load into
infobase…» puts the built file into a file infobase from the «Bases» list through ibcmd of the installed platform
(`config load` + `config apply`): the confirmation names the file, the infobase, the platform and what will change, and
by default first copies `1Cv8.1CD` next to it. Server infobases are not offered.

## 8. Command line

Everything the «Editor» does with files is also in `edtconv`, for scripts and CI: `cf2xml`, `xml2cf`, `xml2cfe`,
`xml2epf`, `xml2edt`, `edt2xml`, `edt2cf`, `edt2cfe`, `object`, `check`. Speed and memory against ibcmd and 1C:EDT —
[comparison.html](../comparison.html).
