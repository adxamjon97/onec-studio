# Which file for which system

English · [Русский](../ru/platforms.md) · [Oʻzbekcha](../uz/platforms.md)

Every release (a `v*` tag, `.github/workflows/release.yml`) has these files; `<v>` is the version.
Linux files are built on Debian 11 (glibc 2.31) and need glibc 2.30 or newer.

| System | Window (GUI) | Command line only |
|---|---|---|
| Ubuntu 20.04+, Debian 11+, Mint, Pop!_OS | `1studio_<v>_amd64.deb` / `_arm64.deb` | the same package (`1studio-cli`) |
| Fedora, RHEL/Alma/Rocky 9+, openSUSE Leap 15.6+/Tumbleweed | `1studio-<v>-1.x86_64.rpm` / `.aarch64.rpm` | the same package |
| Arch, Manjaro, EndeavourOS | `1studio-bin-<v>-1-x86_64.pkg.tar.zst` (`pacman -U`), or `PKGBUILD-1studio-bin` (`makepkg -si`) | the same package |
| NixOS, Nix on any Linux/macOS | `nix run github:adxamjon97/1studio` | `nix run github:adxamjon97/1studio#cli` |
| Any Linux with glibc ≥ 2.30 | `1studio-<v>-x86_64.AppImage` / `-aarch64.AppImage`, or the `.tar.gz` | `1studio-cli-<v>-linux-<arch>` |
| Any Linux, any libc (Alpine, Void musl, old glibc, containers) | — (see below) | `1studio-cli-<v>-linux-<arch>-musl` (static) |
| Flatpak (any distribution with Flatpak) | `1studio-<v>-x86_64.flatpak` | — |
| Windows 10/11 x64, ARM64 | `1studio-<v>-windows-<arch>.msi` (installer: Start menu, PATH), `.exe` or `.zip` | `1studio-cli-<v>-windows-<arch>.exe` |
| macOS 11+ Apple silicon, Intel | `1studio-<v>-macos-<arch>.dmg` or `.tar.gz` | `1Studio.app/Contents/MacOS/1studio-cli` |

Every release also has an SBOM (CycloneDX): `1studio-<v>.cdx.json`, `1studio-cli-<v>.cdx.json` — every
library inside the programs, with versions and licences.

The window also runs every command of the command line: `1studio <command> …` = `1studio-cli <command> …`.

**Why the window is not a static (musl) file.** It draws with OpenGL or Vulkan and talks to Wayland or X11. Those
libraries come with the system's graphics driver and are opened at run time (`dlopen`) from the system's glibc
libraries; a static musl program cannot load them. So the window needs glibc ≥ 2.30 (or Flatpak, which brings its
own runtime), while the command line has no such need and is fully static.

**Unsigned builds.** Without signing certificates macOS shows a Gatekeeper warning (right-click → Open the first
time) and Windows SmartScreen may warn. Signing runs by itself in `build.yml` once the repository has the secrets
`MACOS_CERTIFICATE`, `MACOS_CERTIFICATE_PASSWORD`, `MACOS_IDENTITY`, `APPLE_ID`, `APPLE_TEAM_ID`,
`APPLE_APP_PASSWORD` (an Apple Developer account) and `WINDOWS_CERTIFICATE`, `WINDOWS_CERTIFICATE_PASSWORD`
(a code signing certificate).

## Checked (25.12.2026, before the first GitHub run)

| Where | What | Result |
|---|---|---|
| Ubuntu 20.04 (glibc 2.31) container | `.deb` installed with `dpkg -i`, `1studio-cli --version`; window binary `--version`, `ldd` | works, no missing libraries |
| Ubuntu 22.04 (2.35), Debian 11 (2.31) containers | raw binaries `--version`, `ldd` | works |
| Fedora 41 (2.40), openSUSE Leap 15.6 (2.38) containers | `.rpm` installed with `rpm -i`, `--version` | works |
| Arch Linux | `makepkg` of the PKGBUILD from the release `.tar.gz` (`scripts/package-arch.sh`) | package built: /usr/bin, .desktop, icon, licences |
| Arch Linux | SBOM with `cargo cyclonedx` | CycloneDX, 333 components of the window |
| Arch Linux, Xvfb | the AppImage starts the window and keeps running | works |
| Alpine, Ubuntu 20.04, Fedora 41 containers | static musl command line (`static-pie`) `--version` | works |
| Nix (on Arch) | `nix build .#cli` | see the release notes of this version |

Only the first real run on GitHub checks: Windows ARM64, Linux aarch64, both macOS builds and the `.dmg`, the
Flatpak bundle, the `.msi` (WiX runs only on Windows) and the signing steps.
