# Architecture decision records (ADR)

Each important technical decision is written down in its own file: context, decision, consequences. When a decision
changes, the old ADR is not deleted: a new one is written (or the replacement is named), and the old one is marked
"Superseded by …".

ADRs 0001–0005 were written for 1C_Launcher, one of the four programs 1Studio grew out of (see
[ORIGINS.md](../ORIGINS.md)), and restored here from its history in English; each file notes what still holds in
1Studio.

| No. | Title | Status | Date |
|---|---|---|---|
| [0001](0001-architecture.md) | Architecture and stack of the launcher (Python core, PySide6 + QML, VS Code + BSL LS) | Superseded by [0003](0003-rust-core.md) and the egui window | 2026-11-29 |
| [0002](0002-mcp-dev-and-app-control.md) | A 1C MCP server for AI: read/write code, apply to an infobase, drive the application | Accepted, partly implemented (read tools) | 2026-11-29 |
| [0003](0003-rust-core.md) | Move the core to Rust, Cargo workspace | Accepted (core); UI part superseded by egui | 2026-11-29 |
| [0004](0004-bsl-diagnostics.md) | BSL code checks via BSL Language Server | Superseded by `bsl-check` (ST-6, ST-9) | 2026-11-29 |
| [0005](0005-edt-conversion.md) | One-click cf/cfe/epf/erf ↔ EDT conversion (ibcmd + 1cedtcli) | Superseded by `onec-convert` (ST-4, ST-25) | 2026-11-30 |

## A new ADR

Take the next number and copy [`template.md`](template.md). File name: `NNNN-short-name.md`. Add a row to the table
above.
