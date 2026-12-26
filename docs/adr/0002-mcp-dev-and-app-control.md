# ADR 0002: A 1C MCP server for AI — read and write code, apply to an infobase, drive the application

- **Status:** Accepted, partly implemented. The single MCP server and the read-only tools (stage F1) exist in
  `crates/onec-mcp` (`1studio-cli mcp`); writing and applying (F2), driving the running application (F3) and the
  live-infobase extension (F4) are not built.
- **Date:** 2026-11-29
- *Originally written for 1C_Launcher, 2026-11-29; translated from Russian for 1Studio. Implemented in Rust per
  [ADR 0003](0003-rust-core.md).*

## Context

The first MCP server only listed infobases and launched them. The goal: an AI agent (Claude Code and others) can
read the whole 1C configuration (modules, forms, metadata), change it, apply the changes to an infobase and see the
errors, and also drive a running managed application (open forms, click, fill fields, read state).

Constraints: only official platform mechanisms (no binary patching); a production infobase is never touched, all
work happens in a copy; GUI only inside a private sandbox display (own Xvfb, D-Bus, XDG folders), never on the
user's screen. First 8.3.25 on Linux (in a distrobox container), then 8.5 and Windows.

## Existing open projects (11.2026)

| Project | Approach | Licence | What we take |
|---|---|---|---|
| [vladimir-kharin/1c_mcp](https://github.com/vladimir-kharin/1c_mcp) | Extension in the infobase + HTTP service, Python proxy | MIT | HTTP-service template for metadata and queries from a live infobase (stage 4) |
| ditrixnew/edt-mcp | 1C:EDT plug-in | AGPL-3.0 | The idea only (tool sets, presets). No code copied: AGPL |
| feenlace/mcp-1c | Go binary exposing the configuration | unclear | The idea only |
| Vanessa Automation MCP | On top of Vanessa Automation | ISC | Tool names for driving the application; Vanessa itself (BSD-3) as an example of TestClient |
| v8-runner, mcp-onec-test-runner ([list](https://github.com/Untru/1c-mcp)) | Designer/ibcmd batch mode | various | The idea of batch commands and log parsing |
| Answer42 MCP | UI control | commercial | not used |

Conclusion: none gives the needed triple (file-level read/write + apply through Designer/ibcmd + UI through
TestClient) in one server on Linux. We write our own inside the existing server, learn from MIT/ISC/BSD code and do
not copy AGPL code.

## Decision

Extend the existing MCP server (no separate server): the launcher already knows infobases, platforms and how to
build commands.

Planned parts: a runner (1cv8/ibcmd with a container prefix, sandbox, timeout, `/Out` log), a sandbox (working copy
of the infobase, backup `.cf`, lock), a workspace (XML dump, metadata index, module and form paths, changed files by
hash snapshot), designer commands (Dump/Load/UpdateDBCfg/CheckModules/CheckConfig and error parsing) and an
application bridge to TestManager (HTTP on 127.0.0.1 + token, a BSL bridge `.epf` built from sources).

### 1. Working copy (the basis of safety)

- `workspace_open(name)` makes a copy of the source infobase: for a file infobase `ibcmd infobase dump` / Designer
  `/DumpIB` → `.dt` → a new file infobase via `/RestoreIB` (copying an open `1Cv8.1CD` may give a broken copy). The
  copy lives in the program's cache folder; the source infobase is only read.
- Server infobases: only on explicit request (DumpIB loads the server).
- Write, apply and UI tools work only on the working copy; there is no tool that writes to the source infobase. The
  result is handed out as `result.cf` / `result.cfe` and a diff; the user loads it into the source infobase.
- A backup `.cf` is taken before each `apply`; `rollback` restores it.
- The test user and password come from `.env` (`ONEC_TEST_USER`, `ONEC_TEST_PASSWORD`) and are masked in logs.

### 2. Code and metadata (file level)

- Dump: `DESIGNER /DumpConfigToFiles <dir> -Format Hierarchical`, next time `-update -configDumpInfoForChanges`
  (fast). On 8.3.14+ prefer `ibcmd infobase config export` (no display needed).
- Read tools: `list_metadata(kind)`, `get_object(full_name)`, `read_module(path, from_line, to_line)`,
  `search_code(regex, scope)`, `find_method(name)` (definition and calls), `read_form(object, form)` (element tree,
  attributes, commands from Form.xml in compact form).
- Write: `write_module` / `patch_module`, `write_form`, `add_object(kind, name)` from a template. Claude Code may also
  edit files directly: the tools return paths.
- Check without an infobase: XML validity, plus BSL Language Server diagnostics if installed.
- `apply(check=True)`: partial `/LoadConfigFromFiles <dir> -listFile <list> -partial` of the changed files, then
  `/UpdateDBCfg`, then `/CheckModules -ThinClient -Server -ExternalConnection` (optionally `/CheckConfig`). The `/Out`
  log becomes a list `{file, line, message}` and the AI fixes the error itself.
- Extension mode: with `extension=<name>` everything goes through `-Extension` into a `.cfe` (recommended for vendor
  configurations under support). External data processors and reports:
  `/DumpExternalDataProcessorOrReportToFiles` and `/LoadExternalDataProcessorOrReportFromFiles`.

### 3. Driving the running application

The platform's automated testing mode (official, within the licence):

1. Application: the thin client in Enterprise mode on the working copy with `/TESTCLIENT -TPort <port>`, inside the
   sandbox (Xvfb).
2. Manager: a second thin client with `/TESTMANAGER /Execute onec_bridge.epf /C"<mcp_url>;<token>"`, also sandboxed.
3. `onec_bridge.epf` (our own BSL) attaches to the tested application and, from an idle handler, takes commands from
   the MCP HTTP queue on 127.0.0.1 and returns results.

Tools: `app_start`, `app_state` (windows, active form, element tree with type, name, title, value, visibility;
messages), `app_open(link | command)` (`e1cib/...` navigation link or section command), `app_click`,
`app_set_value`, `app_table`, `app_close_window`, `app_screenshot` (PNG from Xvfb), `app_stop`.
Vanessa Automation may be added later as an alternative backend.

### 3a. Driving Designer windows

TestClient works only in the Enterprise client, not in Designer. For Designer, in order of priority:

1. Batch mode: code, forms, metadata, update, check — the tools of section 2, no window needed.
2. Input inside the sandbox: labwc + Xwayland (or Xvfb), keys, menus and keyboard via `xdotool`, screenshots via
   `import`/`grim`. Tools `designer_start`, `designer_windows`, `designer_key`, `designer_click(x, y)`,
   `designer_menu(path)`, `designer_screenshot`; the AI acts from screenshots.
3. Research (read only, no patches): map command identifiers and menu tables of the platform libraries to
   "command name → menu path / shortcut", and try GTK accessibility (AT-SPI) for element names; kept per platform
   version. The 1C licence may restrict decompilation, so analysis is limited to the minimum needed for
   interoperability; code and binaries are never changed or redistributed.

### 4. Later (optional)

- Queries and code in a live infobase (`run_query`, `eval_bsl`) through an extension with an HTTP service installed
  into the working copy (1c_mcp template, MIT).
- Windows: no Xvfb, the TestClient window opens on the desktop, so only in a separate session or VM.
- 8.5: the same switches, to be checked on a real installation.

## Stages (each — TDD, CI, reviewer)

1. F1: runner + sandbox + workspace + read tools; tests on XML dump fixtures, without 1C.
2. F2: write, `apply`, error parsing, backup and rollback, extension mode.
3. F3: TestClient bridge and `app_*` tools, sandbox screenshots; `designer_*` input tools and the UI map.
4. F4: extension with HTTP service, Windows, 8.5.

## Open questions

- Xvfb and a private D-Bus inside distrobox: must the sandbox run inside the container (assumed: yes)?
- Does Designer batch mode work on Linux without a display (assumed: no, Xvfb needed)?
- Which TestClient methods exist in 8.3.25 (table rows, navigation) — to check on a real infobase.
- Licences: TestClient and TestManager are separate client sessions and count against the licence pool.

## State in 1Studio (2026-12-26)

`onec-mcp` is the one server (`1studio-cli mcp`, 32 tools since ST-6): infobases, platforms and launch, workspace
attach and list, `list_metadata`, `get_object`, `read_module`, `search_code`, `find_method`, `read_form`, BSL checks,
the converter, `.1CD` reading and releases. Nothing writes to an infobase through MCP; `apply`, `rollback`, `app_*`
and `designer_*` were not implemented.
