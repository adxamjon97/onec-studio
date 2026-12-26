# ADR 0003: Move the core to Rust, Cargo workspace

- **Status:** Accepted, in force for the core: 1Studio is a Rust Cargo workspace, and `onec-runner` keeps the
  `Tool` / `Target` / `RunSpec` / `resolve` / `spawn` / `run` API below. The UI part (`onec-ui` with cxx-qt, later
  Qt Bridge for Rust, over the old QML) is superseded by the egui window `apps/1studio` + `crates/onec-reader-ui`
  (1Studio 0.2.0, 2026-12-11).
- **Date:** 2026-11-29 (update 2026-12-08)
- *Originally written for 1C_Launcher (then `1c_mod`), 2026-11-29; translated from Russian for 1Studio. In 1Studio
  the single binary is `1studio-cli` (and the window `1studio`) instead of `onec-mod`.*

## Context

Direction: a Rust backend, a QML UI (through a bridge), one command `onec-mod` that starts every 1C tool (1cv8,
1cv8c, ibcmd, ibsrv, rac, ras, ragent, rphost, 1cedtcli, 1cedt) from one place, hooks into 1C that change its
behaviour (for example `libv8dark`), a separate module per 1C version, a "Modules" section in the launcher and a
summary "integrated in N/M versions".

At the time: a Python core (uv) + a PySide6/QML UI + a Python MCP + a C shim (`native/v8dark.c`). Part of the QML
(`ui/qml/`) was clean: it talked to Python only through `Backend` (properties `bases`, `platforms`, slots `launch`,
`saveSettings`, `addInfobase`) and `image://icon`.

## Decision

The project becomes a Cargo workspace:

```
Cargo.toml                 # workspace
crates/
  onec-core/               # read/write ibases.v8i (with .bak), find platforms (Linux /opt/1cv8, Windows Program Files, distrobox), Version, capabilities
  onec-runner/             # start every 1C tool: Tool, RunSpec, Target, sandbox, /Out log, secret masking
  onec-modules/            # version modules: Module trait, registry, support matrix
  onec-v8dark/             # LD_PRELOAD shim: the existing C code built by build.rs + cc (Rust later if needed)
  onec-ui/                 # cxx-qt: QObject Backend (current names), IconProvider; QML files move unchanged
  onec-mcp/                # MCP (rmcp, stdio)
apps/onec-mod/             # one binary: CLI (clap) + GUI + `mcp` subcommand
ui/qml/                    # the existing QML (theme, components, views, dialogs, shaders)
```

### CLI

```
onec-mod                         # GUI (compact launcher)
onec-mod list | run <base> [--designer] [--user U]
onec-mod <tool> [--platform 8.3.25] [--target host|distrobox:<name>] -- <args...>
    tool: 1cv8 1cv8c ibcmd ibsrv rac ras ragent rphost 1cedtcli 1cedt
onec-mod modules [--json]        # module × version matrix
onec-mod mcp                     # MCP server (stdio)
```

### onec-runner API (other crates build on it)

```rust
pub enum Tool { Designer, Thick, Thin, Ibcmd, Ibsrv, Rac, Ras, Ragent, Rphost, EdtCli, Edt }
pub enum Target { Host, Distrobox(String) }
pub struct RunSpec {
    pub tool: Tool,
    pub platform: VersionMask,          // "8.3", "8.3.25", "8.5.4.2072", "" = newest
    pub target: Target,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,     // modules write here (for example LD_PRELOAD)
    pub sandbox: bool,                  // separate display, D-Bus, XDG
    pub out_log: bool,                  // read and return the /Out file (Designer, ibcmd)
    pub secrets: Vec<String>,           // masked in logs
}
pub fn resolve(tool: Tool, platform: &VersionMask, target: &Target) -> Result<Executable>;
pub fn spawn(spec: &RunSpec) -> Result<Child>;                      // GUI: detached process
pub fn run(spec: &RunSpec, timeout: Duration) -> Result<RunResult>; // batch: code, stdout, /Out
```

### Modules

```rust
pub trait Module {
    fn id(&self) -> &str;                       // "v8dark", "v8-chroma", "style-dark-cfe", ...
    fn support(&self, p: &Platform) -> Support; // Full / Partial(reason) / No(reason)
    fn prepare(&self, spec: &mut RunSpec) -> Result<()>;
}
```

First modules: `v8dark` (Linux, checked on 8.3.25 and 8.5.4), `v8-chroma` (Windows, external CLI),
`client-theme-85` (the 8.5 application theme, no patching). The "Modules" section and `modules` CLI count
"N/M versions" from this registry.

## Stages

1. Workspace, `onec-core` + `onec-runner` + CLI (list, run, tools) side by side with Python; `cargo test`, a Rust CI
   job.
2. `onec-modules` + `onec-v8dark` (C via cc) + the `modules` matrix.
3. `onec-ui` (cxx-qt): the Rust Backend plugs into the existing QML; UI tests with Qt Quick Test in the sandbox.
4. `onec-mcp`.
5. Windows: paths, the `v8-chroma` module, a check on a Windows machine.
6. The Python code is removed (after parity is confirmed).

## Consequences

- One static binary, fast start, simple Windows build.
- cxx-qt needs Qt 6; the QML and design work is kept.
- During the transition the Python version keeps working; each stage is checked separately.

## Update 2026-12-08

The window moved from cxx-qt to Qt Bridge for Rust (`qtbridge` 0.4.1, Qt ≥ 6.10): `LauncherCore` is a struct with
`#[qobject]`, the QML module `OnecMod` is registered at start-up, no `build.rs`. The QML-facing names of properties,
methods and signals stayed the same, the QML did not change.

## State in 1Studio (2026-12-26)

- Kept: the Rust Cargo workspace; `onec-core`, `onec-runner` (API above, `Target::Distrobox` included), `onec-mcp`.
- Changed: the Qt/QML window (and with it `onec-ui`, cxx-qt and qtbridge) was not carried over; 1Studio's window is
  egui + ui-kit (`apps/1studio`, `crates/onec-reader-ui`). `libv8dark` is built into `onec-core` (`launch.rs`,
  `build.rs`) instead of a separate `onec-v8dark` crate. The `onec-modules` registry and the `modules` command were
  not built. See [ORIGINS.md](../ORIGINS.md).
