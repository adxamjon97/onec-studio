# ADR 0001: Architecture and stack of the launcher

- **Status:** Superseded by [ADR 0003](0003-rust-core.md) and the egui window of 1Studio 0.2.0: the Python core was
  removed on 2026-11-30, the Qt Quick window was replaced by egui, and 1Studio now has its own editor.
- **Date:** 2026-11-29
- *Originally written for 1C_Launcher (then called `1c_mod`), 2026-11-29; translated from Russian for 1Studio.*

## Context

The 1C user interface cannot be redrawn from outside, so the product is a layer around 1C: a launcher, an installer
for the theme extension (`.cfe`) and a bridge to an external IDE (VS Code + BSL Language Server). Linux first, then
Windows; platforms 8.3 and 8.5.

## Decision

```
onec_mod/
  core.py        # ibases.v8i, finding platforms, building the command line (no UI, testable)
  versions/      # later: version modules (8.3, 8.3.14+ ibcmd, 8.3.27+ theme, 8.5) — for now Platform.has_* properties
  ide.py         # later: Dump/Load, VS Code workspace + .bsl-language-server.json
  mcp_server.py  # MCP (stdio) for AI: list_infobases, list_platforms, launch_infobase
  ui/            # PySide6 Backend (QObject) + Main.qml (Qt Quick, Material)
```

- **Core:** Python 3.13, standard library only, a uv project; the repository CI (ruff, pytest, pip-audit, bandit)
  runs it directly.
- **Version modules:** instead of a class hierarchy, capability properties on `Platform` (`has_ibcmd`). If the
  differences grow, they move to a `versions/` package.
- **UI:** PySide6 + QML (Qt Quick Controls, Material). The Python `Backend` exposes only `bases`, `platforms` and
  `launch()`; look and settings (theme, colour, compact mode, `QtCore.Settings`) live in QML. For Windows, later a
  single `.exe` via PyInstaller/Nuitka.
- **IDE:** no editor of our own. VS Code + `1c-syntax.language-1c-bsl` (BSL LS inside) is used; the launcher only
  dumps/loads and creates the workspace.
- **Launch:** `1cv8 ENTERPRISE|DESIGNER` with `/F` (file), `/S` (server) or `/WS` (web) connection switches. A value
  containing `"` is rejected (switch injection). The password is not passed on the command line (v0.1).

## Consequences

- Platforms: Linux `/opt/1cv8/x86_64/<ver>/1cv8`, Windows `C:\Program Files\1cv8\<ver>\bin\1cv8.exe`. On Linux the
  command is passed as an argument list, on Windows as a raw string (so a quoted `/F` value is not broken).
- `ibases.v8i` sections without `Connect` are folders and do not appear in the base list.
- A real check on Windows is still needed. If the CI has no Qt libraries, the UI tests are skipped.
- The version boundaries (8.3, 8.3.14, 8.3.27) come from public sources and need checking on real installations.

## What still holds in 1Studio

The launch rules (quote rejection, no password on the command line, list vs raw string per OS, folder sections of
`ibases.v8i`) live on in `onec-core` (`build_command`, `ibases.rs`).
