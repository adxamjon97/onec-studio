# Qaysi tizim uçun qaysi fayl

[English](../en/platforms.md) · [Русский](../ru/platforms.md) · Özbekça

Har bir reliz (`v*` tegi, `.github/workflows/release.yml`) quyidagi fayllarni öz içiga oladi; `<v>` — versiya.
Linux fayllari Debian 11 da (glibc 2.31) yiğiladi va glibc 2.30 va undan yangisida işlaydi.

| Tizim | Oyna | Faqat buyruqlar qatori |
|---|---|---|
| Ubuntu 20.04+, Debian 11+, Mint, Pop!_OS | `1studio_<v>_amd64.deb` / `_arm64.deb` | öşa paket (`1studio-cli`) |
| Fedora, RHEL/Alma/Rocky 9+, openSUSE Leap 15.6+/Tumbleweed | `1studio-<v>-1.x86_64.rpm` / `.aarch64.rpm` | öşa paket |
| Arch, Manjaro, EndeavourOS | `1studio-bin-<v>-1-x86_64.pkg.tar.zst` (`pacman -U`) yoki `PKGBUILD-1studio-bin` (`makepkg -si`) | öşa paket |
| NixOS, istalgan Linux/macOS da Nix | `nix run github:adxamjon97/1studio` | `nix run github:adxamjon97/1studio#cli` |
| glibc ≥ 2.30 bölgan istalgan Linux | `1studio-<v>-x86_64.AppImage` / `-aarch64.AppImage` yoki `.tar.gz` | `1studio-cli-<v>-linux-<arch>` |
| Istalgan libc li Linux (Alpine, Void musl, eski glibc, konteynerlar) | — (pastga qarang) | `1studio-cli-<v>-linux-<arch>-musl` (statik) |
| Flatpak (Flatpak örnatilgan istalgan distributiv) | `1studio-<v>-x86_64.flatpak` | — |
| Windows 10/11 x64, ARM64 | `1studio-<v>-windows-<arch>.msi` (örnatuvçi: «Пуск» menyusi, PATH), `.exe` yoki `.zip` | `1studio-cli-<v>-windows-<arch>.exe` |
| macOS 11+ Apple silicon, Intel | `1studio-<v>-macos-<arch>.dmg` yoki `.tar.gz` | `1Studio.app/Contents/MacOS/1studio-cli` |

Har bir relizda SBOM (CycloneDX) bor: `1studio-<v>.cdx.json`, `1studio-cli-<v>.cdx.json` — dastur içidagi barça
kutubxonalar versiya va litsenziyalari bilan. Oyna buyruqlar qatorining hamma buyruqlarini ham bajaradi:
`1studio <buyruq> …` = `1studio-cli <buyruq> …`.

**Nega oyna statik (musl) emas.** U OpenGL yoki Vulkan orqali çizadi va Wayland yoki X11 bilan işlaydi. Bu
kutubxonalar tizimning grafik drayveri bilan keladi va iş paytida (`dlopen`) tizimning glibc kutubxonalaridan
yuklanadi; statik musl dastur ularni yuklay olmaydi. Şuning uçun oynaga glibc ≥ 2.30 (yoki öz muhiti bilan
Flatpak) kerak, buyruqlar qatori esa butunlay statik.

**Imzosiz.** Sertifikatlar bölmagunça macOS birinçi işga tuşirişda ogohlantiradi (öng tugma → «Open»), Windows
SmartScreen ham ogohlantirişi mumkin. Repozitoriyga `MACOS_CERTIFICATE`, `MACOS_CERTIFICATE_PASSWORD`,
`MACOS_IDENTITY`, `APPLE_ID`, `APPLE_TEAM_ID`, `APPLE_APP_PASSWORD` (Apple Developer akkaunti) va `WINDOWS_CERTIFICATE`,
`WINDOWS_CERTIFICATE_PASSWORD` (kod imzolaş sertifikati) maxfiy qiymatlari qöşilsa, `build.yml` dagi imzolaş özi
yoqiladi.

GitHub dagi birinçi işga tuşirişgaça nima tekşirilgani — [inglizça versiyadagi](../en/platforms.md#checked-25122026-before-the-first-github-run) jadvalda.
