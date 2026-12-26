<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/img/wordmark-dark.png">
    <img src="docs/img/wordmark-light.png" alt="1Studio" width="360">
  </picture>
</p>

<p align="center">One app for 1C:Enterprise developers: infobases and releases, a cf/cfe/epf ↔ XML ↔ EDT converter
without the platform, .1CD and .dt reading, BSL checks without Java and an editor like 1C:EDT.</p>

<p align="center">
  <a href="https://github.com/adxamjon97/1studio/actions/workflows/ci.yml"><img src="https://github.com/adxamjon97/1studio/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/adxamjon97/1studio/releases"><img src="https://img.shields.io/github/v/release/adxamjon97/1studio" alt="Release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT%20%2F%20LGPL--3.0-blue.svg" alt="License"></a>
</p>

<p align="center"><sub>Formerly <b>1C Studio</b> (renamed in 0.17.0). For 1C:Enterprise developers.</sub></p>

<p align="center">English · <a href="README.ru.md">Русский</a> · <a href="README.uz.md">Özbekça</a></p>

<p align="center"><img src="docs/img/editor/02-module.png" alt="The Editor section of 1Studio" width="900"></p>

## Features

Measured on 24–25.12.2026: median of 3 runs, AMD Ryzen 7 7840HS (16 threads), Linux. All numbers and conditions are
in [docs/comparison.html](docs/comparison.html).

- **No 1C platform needed.** Converting, reading infobases and checking code work without 1C, a licence or Java.
  The program is one file of about 40 MB; 1C:EDT with its JDK takes 7.4 GB.
- **EDT → cf/cfe/epf in one step,** with no XML in between: 0.7 s, against 19.6 s for 1cedtcli + ibcmd (28×).
- **EDT → XML 32× faster than 1C:EDT** on a large configuration: 6.1 s vs 196 s, 0.9 GB of memory vs 5.3 GB.
- **BSL checks 20× faster than BSL Language Server** on an extension: 0.5 s vs 9.9 s, 234 MB vs 1.9 GB. On a large
  configuration (8,474 modules): 41 s vs 81 s, 1.3 GB vs 4.9 GB.
- **All 197 BSL LS rules;** on its own test samples the results match in 145 of 145 tests. Plus strict types, 1C
  coding-standard tips and metadata checks.
- **cf → XML where ibcmd fails:** a large configuration in 14.3 s on all cores; ibcmd 8.3.25 stops with a stream format
  error on all cores and takes 63 s on one thread (ours: 52 s).
- **Reads files without 1C:** .1CD infobases, .dt dumps with their data (321,544 rows in 6 s), .mxl spreadsheets and
  the event log.
- **One MCP server for AI agents** (`1studio-cli mcp`, 32 tools): infobases, configuration dumps and BSL checks, the
  converter, .1CD infobases and releases. Read-only by default; writes only to a new path the user names.
- **An editor like 1C:EDT:** completion and F1 help from the installed platform, a form editor, a query builder, new
  and adopted objects, Git. Ctrl+B builds a data processor in 0.5 s.
- **Linux, Windows and macOS,** x86-64 and ARM64; the window in English, Russian and Uzbek.

Where it is not faster: on a large configuration, cf → XML on one thread uses more memory than ibcmd (0.91 GB vs
0.73 GB), and building a large .cf takes 2.0 GB. ibcmd 8.5.4 spends about 43 s looking for a licence on every start,
so comparisons with it mostly measure that; the main reference is ibcmd 8.3.25.

## Install

Files are on the [Releases](https://github.com/adxamjon97/1studio/releases) page; which one to take —
[docs/en/platforms.md](docs/en/platforms.md).

| System | How |
|---|---|
| Windows 10/11 | `1studio-<v>-windows-x86_64.msi` (or `aarch64`), or the portable `.exe` / `.zip` |
| macOS 11+ | `1studio-<v>-macos-aarch64.dmg` (Apple silicon) or `-x86_64.dmg` (Intel) |
| Ubuntu, Debian, Mint | `sudo apt install ./1studio_<v>_amd64.deb` |
| Fedora, RHEL, openSUSE | `sudo dnf install ./1studio-<v>-1.x86_64.rpm` / `sudo zypper install ./…rpm` |
| Arch, Manjaro | `sudo pacman -U 1studio-bin-<v>-1-x86_64.pkg.tar.zst`, or `makepkg -si` with `PKGBUILD-1studio-bin` |
| NixOS / Nix | `nix run github:adxamjon97/1studio` (window), `nix run github:adxamjon97/1studio#cli` |
| Any Linux | `1studio-<v>-x86_64.AppImage`, Flatpak bundle, or the static `1studio-cli-<v>-linux-x86_64-musl` |
| From source | `cargo build --release -p onestudio -p onestudio-cli` (Rust 1.85+) |

The builds are not signed yet: macOS asks to confirm the first start (right-click → Open), Windows SmartScreen may warn.
Check the files with `SHA256SUMS`.

## Quick start

```sh
1studio                                   # the window; section, theme and language as last time
1studio infobase/1Cv8.1CD                 # open «Read infobase» with this file
1studio-cli base list                     # infobases from ibases.v8i and the platform of each
1studio-cli convert cf2xml config.cf xml/ # converter without the platform
1studio-cli convert xml2epf FOLDER x.epf
1studio-cli check FOLDER_OR_FILE.bsl      # BSL check without Java
1studio-cli read tables infobase.1CD --names
1studio-cli mcp                           # MCP server for AI agents (stdio)
```

The window runs every command too: `1studio <command> …` = `1studio-cli <command> …`.

## Documentation

[docs/en](docs/en/index.md): the [user guide](docs/en/guide.md), the [editor](docs/en/editor.md),
[which file for which system](docs/en/platforms.md), [speed and memory](docs/comparison.html),
[architecture](docs/architecture.html), [decision records](docs/adr/README.md), [changelog](CHANGELOG.md).

## Status

Version 0.16. Used daily on real 1C projects; the converter's output is checked byte for byte against ibcmd and 1C:EDT
on several configurations. Nothing is ever written into 1C infobases except by an explicit «Load into infobase»;
`ibases.v8i` changes only by a command (with a `.bak`); the releases.1c.ru password stays in the system keyring.

## Contributing

Issues and pull requests are welcome: [CONTRIBUTING.md](CONTRIBUTING.md). Security reports: [SECURITY.md](SECURITY.md).

## License

[MIT](LICENSE); `crates/bsl-check` is LGPL-3.0-or-later; other parts keep their licences — [NOTICE.md](NOTICE.md).
1C and 1C:Enterprise are trademarks of 1C LLC; this project is independent and not affiliated with 1C.
