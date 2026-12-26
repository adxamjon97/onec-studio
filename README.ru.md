<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/img/wordmark-dark.png">
    <img src="docs/img/wordmark-light.png" alt="1Studio" width="360">
  </picture>
</p>

<p align="center">Одна программа для разработчика 1С:Предприятия: базы и релизы, конвертер cf/cfe/epf ↔ XML ↔ EDT без
платформы, чтение .1CD и .dt, проверка BSL без Java и редактор как в 1C:EDT.</p>

<p align="center">
  <a href="https://github.com/adxamjon97/1studio/actions/workflows/ci.yml"><img src="https://github.com/adxamjon97/1studio/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/adxamjon97/1studio/releases"><img src="https://img.shields.io/github/v/release/adxamjon97/1studio" alt="Релиз"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT%20%2F%20LGPL--3.0-blue.svg" alt="Лицензия"></a>
</p>

<p align="center"><sub>Раньше называлась <b>1C Studio</b> (переименована в 0.17.0). Для разработчиков на 1С:Предприятии.</sub></p>

<p align="center"><a href="README.md">English</a> · Русский · <a href="README.uz.md">Özbekça</a></p>

<p align="center"><img src="docs/img/editor/02-module.png" alt="Раздел «Редактор» 1Studio" width="900"></p>

## Возможности

Замеры 24–25.12.2026: медиана 3 прогонов, AMD Ryzen 7 7840HS (16 потоков), Linux. Все числа и условия —
[docs/comparison.html](docs/comparison.html).

- **Платформа 1С не нужна.** Конвертация, чтение баз и проверка кода работают без 1С, лицензии и Java. Программа —
  один файл около 40 МБ, а 1C:EDT вместе с JDK занимает 7,4 ГБ.
- **EDT → cf/cfe/epf одним шагом,** без промежуточного XML: 0,7 с против 19,6 с у 1cedtcli + ibcmd (в 28 раз).
- **EDT → XML в 32 раза быстрее 1C:EDT** на большой конфигурации: 6,1 с против 196 с, памяти 0,9 ГБ против 5,3 ГБ.
- **Проверка BSL в 20 раз быстрее BSL Language Server** на расширении: 0,5 с против 9,9 с, 234 МБ против 1,9 ГБ.
  На большой конфигурации (8 474 модуля) — 41 с против 81 с, 1,3 ГБ против 4,9 ГБ.
- **Все 197 правил BSL LS;** на его тестовых примерах совпадает 145 из 145. Сверх них — строгие типы, советы стандартов
  1С и проверки метаданных.
- **cf → XML там, где ibcmd падает:** большая конфигурация — 14,3 с на всех ядрах; ibcmd 8.3.25 на всех ядрах падает с
  ошибкой формата потока, в один поток — 63 с (у нас — 52 с).
- **Чтение без 1С:** базы .1CD, выгрузки .dt с данными (321 544 строки за 6 с), табличные документы .mxl, журнал
  регистрации.
- **Один MCP-сервер для ИИ-агентов** (`1studio-cli mcp`, 32 инструмента): базы, выгрузки конфигураций и проверка BSL,
  конвертер, базы .1CD и релизы. По умолчанию только чтение; пишет только по новому пути, который назвал пользователь.
- **Редактор как в 1C:EDT:** подсказки и F1 по справке установленной платформы, редактор форм, конструктор запроса,
  новые и заимствованные объекты, Git. Ctrl+B собирает обработку за 0,5 с.
- **Linux, Windows и macOS,** x86-64 и ARM64; окно на русском, английском и узбекском.

Где не быстрее: на большой конфигурации cf → XML в один поток берёт больше памяти, чем ibcmd (0,91 ГБ против 0,73 ГБ),
а сборка большой .cf — 2,0 ГБ. ibcmd 8.5.4 при каждом запуске около 43 с ищет лицензию, поэтому сравнения с ним
в основном измеряют этот поиск; основное сравнение — с ibcmd 8.3.25.

## Установка

Файлы — на странице [Releases](https://github.com/adxamjon97/1studio/releases); какой взять —
[docs/ru/platforms.md](docs/ru/platforms.md).

| Система | Как |
|---|---|
| Windows 10/11 | `1studio-<v>-windows-x86_64.msi` (или `aarch64`), либо переносной `.exe` / `.zip` |
| macOS 11+ | `1studio-<v>-macos-aarch64.dmg` (Apple silicon) или `-x86_64.dmg` (Intel) |
| Ubuntu, Debian, Mint | `sudo apt install ./1studio_<v>_amd64.deb` |
| Fedora, RHEL, openSUSE | `sudo dnf install ./1studio-<v>-1.x86_64.rpm` / `sudo zypper install ./…rpm` |
| Arch, Manjaro | `sudo pacman -U 1studio-bin-<v>-1-x86_64.pkg.tar.zst` или `makepkg -si` с `PKGBUILD-1studio-bin` |
| NixOS / Nix | `nix run github:adxamjon97/1studio` (окно), `nix run github:adxamjon97/1studio#cli` |
| Любой Linux | `1studio-<v>-x86_64.AppImage`, Flatpak или статический `1studio-cli-<v>-linux-x86_64-musl` |
| Из исходников | `cargo build --release -p onestudio -p onestudio-cli` (Rust 1.85+) |

Сборки пока без подписи: macOS при первом запуске просит подтверждение (правый щелчок → «Открыть»), Windows
SmartScreen может предупредить. Проверяйте файлы по `SHA256SUMS`.

## Быстрый старт

```sh
1studio                                   # окно; раздел, тема и язык — как в прошлый раз
1studio база/1Cv8.1CD                     # сразу «Чтение базы» с этим файлом
1studio-cli base list                     # базы из ibases.v8i и платформа каждой
1studio-cli convert cf2xml config.cf xml/ # конвертер без платформы
1studio-cli convert xml2epf ПАПКА x.epf
1studio-cli check ПАПКА_ИЛИ_ФАЙЛ.bsl       # проверка BSL без Java
1studio-cli read tables база.1CD --names
1studio-cli mcp                           # MCP-сервер для ИИ-агентов (stdio)
```

Окно выполняет и все команды: `1studio <команда> …` = `1studio-cli <команда> …`.

## Документация

[docs/ru](docs/ru/index.md): [руководство](docs/ru/guide.md), [редактор](docs/ru/editor.md),
[какой файл для какой системы](docs/ru/platforms.md), [скорость и память](docs/comparison.html),
[устройство](docs/architecture.html), [архитектурные решения](docs/adr/README.md), [история изменений](CHANGELOG.md).

## Состояние

Версия 0.16. Используется каждый день на настоящих проектах 1С; результат конвертера сверяется байт в байт с ibcmd и
1C:EDT на нескольких конфигурациях. В базы 1С ничего не пишется, кроме явной команды «Загрузить в базу»; `ibases.v8i`
меняется только по команде (с `.bak`); пароль releases.1c.ru хранится в хранилище паролей системы.

## Участие

Замечания и pull request — пожалуйста: [CONTRIBUTING.md](CONTRIBUTING.md). Об уязвимостях: [SECURITY.md](SECURITY.md).

## Лицензия

[MIT](LICENSE); `crates/bsl-check` — LGPL-3.0-or-later; другие части — под своими лицензиями, см. [NOTICE.md](NOTICE.md).
1С и 1С:Предприятие — товарные знаки ООО «1С»; проект независимый и с фирмой «1С» не связан.
