# Qaysi tizim uchun qaysi fayl

[English](../en/platforms.md) · [Русский](../ru/platforms.md) · Oʻzbekcha

Har bir reliz (`v*` tegi, `.github/workflows/release.yml`) quyidagi fayllarni oʻz ichiga oladi; `<v>` — versiya.
Linux fayllari Debian 11 da (glibc 2.31) yigʻiladi va glibc 2.30 va undan yangisida ishlaydi.

| Tizim | Oyna | Faqat buyruqlar qatori |
|---|---|---|
| Ubuntu 20.04+, Debian 11+, Mint, Pop!_OS | `1c-studio_<v>_amd64.deb` / `_arm64.deb` | oʻsha paket (`1C_Studio_cli`) |
| Fedora, RHEL/Alma/Rocky 9+, openSUSE Leap 15.6+/Tumbleweed | `1c-studio-<v>-1.x86_64.rpm` / `.aarch64.rpm` | oʻsha paket |
| Arch, Manjaro, EndeavourOS | `1c-studio-bin-<v>-1-x86_64.pkg.tar.zst` (`pacman -U`) yoki `PKGBUILD-1c-studio-bin` (`makepkg -si`) | oʻsha paket |
| NixOS, istalgan Linux/macOS da Nix | `nix run github:adxamjon97/onec-studio` | `nix run github:adxamjon97/onec-studio#cli` |
| glibc ≥ 2.30 boʻlgan istalgan Linux | `1C_Studio-<v>-x86_64.AppImage` / `-aarch64.AppImage` yoki `.tar.gz` | `1C_Studio_cli-<v>-linux-<arch>` |
| Istalgan libc li Linux (Alpine, Void musl, eski glibc, konteynerlar) | — (pastga qarang) | `1C_Studio_cli-<v>-linux-<arch>-musl` (statik) |
| Flatpak (Flatpak oʻrnatilgan istalgan distributiv) | `1C_Studio-<v>-x86_64.flatpak` | — |
| Windows 10/11 x64, ARM64 | `1C_Studio-<v>-windows-<arch>.msi` (oʻrnatuvchi: «Пуск» menyusi, PATH), `.exe` yoki `.zip` | `1C_Studio_cli-<v>-windows-<arch>.exe` |
| macOS 11+ Apple silicon, Intel | `1C_Studio-<v>-macos-<arch>.dmg` yoki `.tar.gz` | `1C Studio.app/Contents/MacOS/1C_Studio_cli` |

Har bir relizda SBOM (CycloneDX) bor: `1C_Studio-<v>.cdx.json`, `1C_Studio_cli-<v>.cdx.json` — dastur ichidagi barcha
kutubxonalar versiya va litsenziyalari bilan. Oyna buyruqlar qatorining hamma buyruqlarini ham bajaradi:
`1C_Studio <buyruq> …` = `1C_Studio_cli <buyruq> …`.

**Nega oyna statik (musl) emas.** U OpenGL yoki Vulkan orqali chizadi va Wayland yoki X11 bilan ishlaydi. Bu
kutubxonalar tizimning grafik drayveri bilan keladi va ish paytida (`dlopen`) tizimning glibc kutubxonalaridan
yuklanadi; statik musl dastur ularni yuklay olmaydi. Shuning uchun oynaga glibc ≥ 2.30 (yoki oʻz muhiti bilan
Flatpak) kerak, buyruqlar qatori esa butunlay statik.

**Imzosiz.** Sertifikatlar boʻlmaguncha macOS birinchi ishga tushirishda ogohlantiradi (oʻng tugma → «Open»), Windows
SmartScreen ham ogohlantirishi mumkin. Repozitoriyga `MACOS_CERTIFICATE`, `MACOS_CERTIFICATE_PASSWORD`,
`MACOS_IDENTITY`, `APPLE_ID`, `APPLE_TEAM_ID`, `APPLE_APP_PASSWORD` (Apple Developer akkaunti) va `WINDOWS_CERTIFICATE`,
`WINDOWS_CERTIFICATE_PASSWORD` (kod imzolash sertifikati) maxfiy qiymatlari qoʻshilsa, `build.yml` dagi imzolash oʻzi
yoqiladi.

GitHub dagi birinchi ishga tushirishgacha nima tekshirilgani — [inglizcha versiyadagi](../en/platforms.md#checked-25122026-before-the-first-github-run) jadvalda.
