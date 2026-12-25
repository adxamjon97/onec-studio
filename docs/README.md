# 1C Studio — документация / documentation

Руководство пользователя / User guide: [Русский](guide-ru.md) · [English](guide-en.md) · [Oʻzbekcha](guide-uz.md)
(тот же текст, что в разделе «Руководство» окна / the same text as the «Guide» section of the window).

Устройство / Architecture: [architecture.html](architecture.html) · Строгие типы BSL / strict types: [strict-types.md](strict-types.md)

## Главное (RU)

Замеры 24–25.12.2026: медиана 3 прогонов, AMD Ryzen 7 7840HS (16 потоков), Linux. Все числа и условия — [docs/comparison.html](comparison.html).

- **Платформа 1С не нужна.** Конвертация, чтение баз и проверка кода работают без 1С, лицензии и Java. Программа — один файл около 40 МБ, а 1C:EDT вместе с JDK занимает 7,4 ГБ.
- **EDT → cf/cfe/epf одним шагом, без промежуточного XML.** На малой конфигурации — 0,7 с, а у 1cedtcli + ibcmd через XML — 19,6 с (в 28 раз быстрее).
- **EDT → XML в 32 раза быстрее 1C:EDT** на большой конфигурации: 6,1 с против 196 с, памяти 0,9 ГБ против 5,3 ГБ. В обратную сторону (XML → EDT) — 15,1 с против 22,9 с.
- **Проверка кода BSL в 20 раз быстрее BSL Language Server** на расширении: 0,5 с против 9,9 с, памяти 234 МБ против 1,9 ГБ. На большой конфигурации (8 474 модуля) — 41 с против 81 с, памяти 1,3 ГБ против 4,9 ГБ.
- **Все 197 правил BSL LS**, на его тестовых примерах результат совпадает в 145 из 145. Сверх них — строгие типы, советы стандартов 1С и проверки метаданных.
- **cf → XML там, где ibcmd падает.** Большая конфигурация — 14,3 с на всех ядрах. ibcmd 8.3.25 на всех ядрах завершается с «Ошибка формата потока», в один поток тратит 63 с (у нас в один поток — 52 с).
- **Чтение без 1С:** файловые базы .1CD, выгрузки .dt вместе с данными (все 321 544 строки демо-шаблона проверяются за 6 с), табличные документы .mxl, журнал регистрации.
- **Редактор как в 1C:EDT:** модули с подсказками и F1 по справке установленной платформы, редактор форм, конструктор запроса, новые и заимствованные объекты, Git. Сборка — по Ctrl+B, обработка собирается за 0,5 с.
- **Один исполняемый файл на Rust** для Linux и Windows, окно на русском, английском и узбекском.

**Где не быстрее:**
- Большая конфигурация cf → XML в один поток: по времени теперь быстрее (52 с против 63 с у ibcmd 8.3.25), но памяти
  берёт больше: 0,91 ГБ против 0,73 ГБ.
- Сборка большой .cf (XML → cf) — 2,0 ГБ памяти на всех ядрах (в один поток 1,5 ГБ); было 5–7 ГБ до 0.16.17. ibcmd на
  этих данных .cf не собрал, сравнить не с чем.

**Оговорка о сравнении с ibcmd 8.5.4.** Это не наш недостаток, а особенность ibcmd: при каждом запуске он около 43 с ищет лицензию (замер — запуск ibcmd без работы: 42–46 с, процессорного времени 1,4–1,8 с). Поэтому, например, в XML → cfe (0,7 с против 42,7 с) почти вся разница — этот поиск; в таблице замера есть столбец «без поиска лицензии». Основное сравнение по большой конфигурации — с ibcmd 8.3.25, который лицензию так не ищет.

## Top benefits (EN)

Measured on 24–25.12.2026: median of 3 runs, AMD Ryzen 7 7840HS (16 threads), Linux. All numbers and conditions are in [docs/comparison.html](comparison.html).

- **No 1C platform needed.** Converting, reading infobases and checking code work without 1C, a licence or Java. The program is one file of about 40 MB; 1C:EDT with its JDK takes 7.4 GB.
- **EDT → cf/cfe/epf in one step, with no XML in between.** A small configuration builds in 0.7 s; 1cedtcli + ibcmd through XML take 19.6 s (28× faster).
- **EDT → XML 32× faster than 1C:EDT** on a large configuration: 6.1 s vs 196 s, 0.9 GB of memory vs 5.3 GB. The other way (XML → EDT): 15.1 s vs 22.9 s.
- **BSL code checks 20× faster than BSL Language Server** on an extension: 0.5 s vs 9.9 s, 234 MB of memory vs 1.9 GB. On a large configuration (8,474 modules): 41 s vs 81 s, 1.3 GB vs 4.9 GB.
- **All 197 BSL LS rules.** On its own test samples the results match in 145 of 145 tests. On top of them: strict types, 1C coding-standard tips and metadata checks.
- **cf → XML where ibcmd fails.** A large configuration takes 14.3 s on all cores. ibcmd 8.3.25 stops with "stream format error" on all cores and takes 63 s on one thread (ours: 52 s).
- **Reads files without 1C:** .1CD file infobases, .dt dumps with their data (all 321,544 rows of the demo template check in 6 s), .mxl spreadsheets and the event log.
- **An editor like 1C:EDT:** modules with completion and F1 help from the installed platform, a form editor, a query builder, new and adopted objects, and Git. Ctrl+B builds a data processor in 0.5 s.
- **One Rust executable** for Linux and Windows. The UI is in Russian, English and Uzbek.

**Where it is not faster:**
- On a large configuration, cf → XML on one thread is now faster (52 s vs 63 s for ibcmd 8.3.25) but uses more memory:
  0.91 GB vs 0.73 GB.
- Building a large .cf (XML → cf) takes 2.0 GB of memory on all cores (1.5 GB on one thread); before 0.16.17 it was
  5–7 GB. ibcmd did not build a .cf from this data, so there is nothing to compare with.

**A note on comparisons with ibcmd 8.5.4.** This is ibcmd's own behaviour, not ours: on every start it spends about 43 s looking for a licence (measured: ibcmd started with no work takes 42–46 s, with 1.4–1.8 s of CPU). So in XML → cfe (0.7 s vs 42.7 s), for example, almost all the gap is that lookup; the comparison table has a "without the licence lookup" column. The main comparison on the large configuration is against ibcmd 8.3.25, which does no such lookup.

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
