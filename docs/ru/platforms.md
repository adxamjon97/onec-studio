# Какой файл для какой системы

[English](../en/platforms.md) · Русский · [Oʻzbekcha](../uz/platforms.md)

Каждый релиз (тег `v*`, `.github/workflows/release.yml`) содержит эти файлы; `<v>` — версия.
Файлы для Linux собираются на Debian 11 (glibc 2.31) и работают с glibc 2.30 и новее.

| Система | Окно | Только командная строка |
|---|---|---|
| Ubuntu 20.04+, Debian 11+, Mint, Pop!_OS | `1studio_<v>_amd64.deb` / `_arm64.deb` | тот же пакет (`1studio-cli`) |
| Fedora, RHEL/Alma/Rocky 9+, openSUSE Leap 15.6+/Tumbleweed | `1studio-<v>-1.x86_64.rpm` / `.aarch64.rpm` | тот же пакет |
| Arch, Manjaro, EndeavourOS | `1studio-bin-<v>-1-x86_64.pkg.tar.zst` (`pacman -U`) или `PKGBUILD-1studio-bin` (`makepkg -si`) | тот же пакет |
| NixOS, Nix на любом Linux/macOS | `nix run github:adxamjon97/1studio` | `nix run github:adxamjon97/1studio#cli` |
| Любой Linux с glibc ≥ 2.30 | `1studio-<v>-x86_64.AppImage` / `-aarch64.AppImage` или `.tar.gz` | `1studio-cli-<v>-linux-<arch>` |
| Любой Linux с любой libc (Alpine, Void musl, старая glibc, контейнеры) | — (см. ниже) | `1studio-cli-<v>-linux-<arch>-musl` (статический) |
| Flatpak (любой дистрибутив с Flatpak) | `1studio-<v>-x86_64.flatpak` | — |
| Windows 10/11 x64, ARM64 | `1studio-<v>-windows-<arch>.msi` (установщик: меню «Пуск», PATH), `.exe` или `.zip` | `1studio-cli-<v>-windows-<arch>.exe` |
| macOS 11+ Apple silicon, Intel | `1studio-<v>-macos-<arch>.dmg` или `.tar.gz` | `1Studio.app/Contents/MacOS/1studio-cli` |

В каждом релизе есть SBOM (CycloneDX): `1studio-<v>.cdx.json`, `1studio-cli-<v>.cdx.json` — все библиотеки внутри
программ с версиями и лицензиями. Окно выполняет и все команды командной строки: `1studio <команда> …` =
`1studio-cli <команда> …`.

**Почему окно не статическое (musl).** Оно рисует через OpenGL или Vulkan и работает с Wayland или X11. Эти библиотеки
приходят с графическим драйвером системы и подгружаются во время работы (`dlopen`) из системных библиотек glibc;
статическая musl-программа их не загрузит. Поэтому окну нужна glibc ≥ 2.30 (или Flatpak со своей средой), а
командная строка полностью статическая.

**Без подписи.** Пока нет сертификатов, macOS при первом запуске предупреждает (правый щелчок → «Открыть»), Windows
SmartScreen тоже может предупредить. Подпись в `build.yml` включится сама, когда в репозитории появятся секреты
`MACOS_CERTIFICATE`, `MACOS_CERTIFICATE_PASSWORD`, `MACOS_IDENTITY`, `APPLE_ID`, `APPLE_TEAM_ID`,
`APPLE_APP_PASSWORD` (аккаунт Apple Developer) и `WINDOWS_CERTIFICATE`, `WINDOWS_CERTIFICATE_PASSWORD` (сертификат
подписи кода).

Что проверено до первого запуска на GitHub — таблица в [английской версии](../en/platforms.md#checked-25122026-before-the-first-github-run).
