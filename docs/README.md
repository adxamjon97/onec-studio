# 1C Studio — документация / documentation

Руководство пользователя / User guide: [Русский](guide-ru.md) · [English](guide-en.md) · [Oʻzbekcha](guide-uz.md)
(тот же текст, что в разделе «Руководство» окна / the same text as the «Guide» section of the window).

Устройство / Architecture: [architecture.html](architecture.html) · Строгие типы BSL / strict types: [strict-types.md](strict-types.md)

## Скриншоты / Screenshots

| Раздел / Section | |
|---|---|
| **Базы / Bases** — список `ibases.v8i` по группам, платформа каждой базы, запуск 1С и EDT / the infobase list by groups, the platform of each base, starting 1C and EDT | ![bases](screenshots/bases.png) |
| **Загрузка / Releases** — каталог releases.1c.ru, загрузка и установка шаблонов / the releases.1c.ru catalog, downloads, template install | ![releases](screenshots/releases.png) |
| **Конвертация / Convert** — cf/cfe/epf/erf ↔ XML ↔ EDT без платформы / without the platform | ![convert](screenshots/convert.png) |
| **Чтение базы / Read infobase** — конфигурация `testdata/cfg83` без 1С, только чтение / read-only, no 1C needed | ![reader](screenshots/reader.png) |
| **Проверка кода / Check code** — BSL без Java / BSL checks without Java | ![check](screenshots/check.png) |
| **Руководство / Guide** | ![guide](screenshots/guide.png) |
| **Настройки / Settings** — язык, тема, запуск 1С, платформы, редактор кода / language, theme, launching 1C, platforms, code editor | ![settings](screenshots/settings.png) |

Снимки сделаны в Xvfb (`scripts/gui-run.sh`) с демо-списком баз; реальные базы не использовались.
Screenshots were taken in Xvfb (`scripts/gui-run.sh`) with a demo base list; no real infobases were used.
