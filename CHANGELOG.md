# Changelog — 1C_Studio

## 0.5.6 — 2026-12-15 (first public release)

RU. Первая открытая версия. Одна программа для работы с 1С:Предприятием:
- **Базы** — список `ibases.v8i` по группам, поиск, выбор платформы, запуск 1С:Предприятия, тонкого клиента,
  Конфигуратора и 1C:EDT, новая база, сведения о файле и конфигурации, разбор неудачного запуска.
- **Загрузка** — каталог releases.1c.ru, загрузка с докачкой, установка шаблонов конфигураций.
- **Конвертация** — cf/cfe/epf/erf ↔ выгрузка XML ↔ проект EDT без платформы.
- **Чтение базы** — файловые базы .1CD, .cf/.cfe/.epf/.erf, выгрузки XML и проекты EDT без 1С, только чтение.
- **Проверка кода** — проверка BSL без Java (правила BSL Language Server, перенесённые на Rust).
- Окно на русском, английском и узбекском; темы ui-kit; Linux x86-64 (glibc 2.31+) и Windows x86-64.

EN. First public version. One program for 1C:Enterprise work:
- **Bases** — the `ibases.v8i` list by groups, search, platform choice, starting 1C:Enterprise, the thin client,
  Designer and 1C:EDT, new infobase, file and configuration facts, reading why a start failed.
- **Releases** — the releases.1c.ru catalog, resumable downloads, installing configuration templates.
- **Convert** — cf/cfe/epf/erf ↔ XML dump ↔ EDT project without the platform.
- **Read infobase** — .1CD file infobases, .cf/.cfe/.epf/.erf, XML dumps and EDT projects without 1C, read-only.
- **Check code** — BSL checks without Java (BSL Language Server rules ported to Rust).
- UI in Russian, English and Uzbek; ui-kit themes; Linux x86-64 (glibc 2.31+) and Windows x86-64.
