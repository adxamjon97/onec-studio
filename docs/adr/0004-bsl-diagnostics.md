# ADR 0004: BSL code checks (errors, cognitive complexity, Sonar-style issues)

- **Status:** Superseded by `bsl-check` (1Studio, ST-6 and ST-9): the main engine is now the built-in Rust checker
  without Java; BSL Language Server is only an optional extra (`bsl_ls=true` in MCP `check_code`). The issue model and
  the BSL LS wrapper of this ADR live on as the module `onec_mcp::check` (`check/model.rs`, `check/bslls.rs`); the
  separate `onec-check` crate is gone.
- **Date:** 2026-11-29 (stage C1 started 2026-11-30)
- *Originally written for 1C_Launcher, 2026-11-29; translated from Russian for 1Studio. Builds on
  [ADR 0002](0002-mcp-dev-and-app-control.md) (MCP) and [ADR 0003](0003-rust-core.md) (Rust core).*

## Context

The goal: BSL code checks in the launcher — syntax and semantic errors, cognitive complexity, SonarQube-style issues
(bug, vulnerability, code smell). The result is shown in the launcher and given to AI through the 1C MCP. Per
[ADR 0001](0001-architecture.md) there is no editor of our own: code is edited in VS Code (or EDT); the launcher and
MCP only check and show results.

Available on the development machine: Java 21, 1C:EDT 2026.2.2 (`1cedtcli` with a `validate` command), VS Code.
BSL Language Server was not installed.

## How EDT does it (the idea only; no code copied, EDT is closed)

1. **Layers.** Lexer/parser (Xtext grammar) → syntax errors; linking and type inference (platform context, metadata)
   → unknown method/variable, wrong type; a check framework (each check has an `id`, severity, type) → standards
   (the open part `1C-Company/v8-code-style`, EPL-2.0).
2. **Highlighting** in two passes: lexical (keywords, strings, comments) at once, semantic (local variable, export
   method, unknown identifier) after analysis.
3. **In the background and incrementally:** only the changed module and its dependants are rechecked; results are
   grouped by metadata object as "Configuration errors".
4. **Settings in the project file**, suppression by a code comment (`//@skip-check <id>`).
5. **CLI:** `1cedtcli -data <ws> -command validate --project-list <dir> --file out.tsv`.

We take the same layers with an open engine: BSL Language Server.

## Decision

### Engines (providers)

| Provider | What it gives | Speed | When |
|---|---|---|---|
| `bsl-ls` (main) | ~200 diagnostics: syntax errors, bug, vulnerability, security hotspot, code smell; `CognitiveComplexity`, `CyclomaticComplexity`; file metrics | fast, no infobase | always |
| `platform` | `DESIGNER /CheckModules` (ADR 0002 F2): platform compile errors, the most reliable | slow, needs a working copy | after `apply` |
| `edt` (optional) | `1cedtcli validate` → TSV: type-inference and metadata-link checks | very slow (JVM + import) | manually or nightly |

[BSL Language Server](https://github.com/1c-syntax/bsl-language-server) (LGPL-3.0, then `v1.0.7`) runs as a separate
process and is not linked, so LGPL does not affect our code. It understands both the Designer XML dump and an EDT
project, so the ADR 0002 working folder works directly.

**Sonar style without a SonarQube server:** BSL LS gives each diagnostic the same `type` (ERROR, CODE_SMELL,
VULNERABILITY, SECURITY_HOTSPOT) and `severity` (BLOCKER..INFO) as Sonar; `sonar-bsl-plugin-community` uses exactly
this metadata. So the launcher and MCP show the Sonar categories themselves. With a SonarQube server, a
`--reporter generic` (or `sarif`) file is imported into it; the plug-in itself is not needed.

**Settings:** no format of our own. `.bsl-language-server.json` in the working folder (BSL LS's own file, also read
by the VS Code extension, so the rules are the same in both). Suppression comments are BSL LS's too:
`// BSLLS:CognitiveComplexity-off`. Ours: only which providers are on and the BSL LS version.

**Delivery:** on first use `bsl-language-server_nix.zip` / `_win.zip` (with its own JRE, no system Java needed) is
downloaded into the program's cache under `tools/bsl-ls/<version>/`; version and sha256 are pinned in the code. The
launcher asks once ("Download BSL LS? ~N MB").

### Crate `crates/onec-check`

```
onec-check/
  model.rs      # Issue, MethodMetric, Report: independent of providers
  bslls/
    batch.rs    # `analyze -s <src> -r json -o <out>` -> Report (first full scan, CI, CLI)
    daemon.rs   # LSP process (stdio): didOpen/didChange -> publishDiagnostics, codeLens -> method complexity
  edt.rs        # TSV from 1cedtcli validate -> Issue (via onec-runner Tool::EdtCli)
  platform.rs   # /CheckModules /Out log -> Issue (from the designer part of ADR 0002)
  cache.rs      # file hash -> Issue; only changed files are rechecked
```

```rust
pub enum Kind { Error, Bug, Vulnerability, Hotspot, CodeSmell }      // Sonar categories
pub enum Severity { Blocker, Critical, Major, Minor, Info }
pub enum Source { BslLs, Platform, Edt }
pub struct Issue {
    pub file: PathBuf,
    pub mdo_ref: Option<String>,   // "Document.Order.ObjectModule": for grouping by object
    pub range: Range,              // line/column, 1-based
    pub code: String,              // "CognitiveComplexity", "UsingServiceTag", ...
    pub message: String,
    pub kind: Kind, pub severity: Severity, pub source: Source,
}
pub struct MethodMetric { pub file: PathBuf, pub method: String, pub line: u32, pub cognitive: u32, pub cyclomatic: u32 }
pub struct Report { pub issues: Vec<Issue>, pub methods: Vec<MethodMetric>, pub files: usize, pub took: Duration }

pub trait Provider { fn check(&self, ws: &Workspace, files: Option<&[PathBuf]>) -> Result<Report>; }
```

The provider registry and the BSL LS `type/severity` → `Kind/Severity` map are a declarative table (`macro_rules!`),
not hand-written `match` chains. BSL LS and EDT both run through `onec-runner` (adding `Tool::BslLs`; `Tool::EdtCli`
exists), so timeouts, sandbox and logs are in one place.

### CLI

```
onec-mod check <folder|base> [--provider bsl-ls,platform,edt] [--min-severity major]
               [--format text|json|sarif|sonar]          # sarif/sonar: for CI and SonarQube
onec-mod check --top-complex 20                           # the most complex methods
```

Exit code 1 if there is a blocker/critical or an `Error` (usable as a CI gate).

### MCP (added to `onec-mcp`)

No separate server: the tools join the tool router of the single `onec-mcp` server and call `onec-check`.

- `check_code(paths? | object?, providers?, min_severity?)` → a compact list `{file, line, code, kind, severity,
  message}` grouped by object, paged when large. With the daemon running, ~1 s per file.
- `get_complexity(path | object, top?)` → methods sorted by cognitive and cyclomatic complexity.
- No `explain_diagnostic` tool: the server `INSTRUCTIONS` link the rule documentation
  (`https://1c-syntax.github.io/bsl-language-server/diagnostics/<code>/`) and the suppression comment
  `// BSLLS:<code>-off`.
- `write_module` / `patch_module` (ADR 0002) automatically append the file's fresh diagnostics: the AI writes and
  immediately sees the error.
- Gate for `apply`: with BSL LS `Error` issues the Designer load stops (to avoid a slow `/LoadConfigFromFiles` for
  nothing); `force=true` skips the gate.

### Launcher (QML)

- A "Check" section for the base's working folder: category chips at the top (Error / Bug / Vulnerability / Hotspot /
  Code smell, with counts), a list grouped by object, a severity filter, a "Most complex methods" table (cognitive
  ≥ 15 yellow, ≥ 30 red).
- Clicking a row opens `code -g <file>:<line>` (VS Code) or EDT. Inside the launcher a code fragment (±3 lines) with
  lexical highlighting; semantic highlighting (`semanticTokens` of BSL LS) later if needed.
- Background: file watching (`notify`), only changed files go to the daemon, chips update live.
- The Rust `Backend` exposes to QML only `checkSummary`, `issues` (model), `topMethods`, `runCheck()`, `openIssue(i)`.

## Stages (each — TDD, CI, reviewer)

1. **C1:** the `onec-check` model + `bslls/batch` (JSON reporter parsing; fixture: a small XML dump + saved BSL LS
   output, so CI needs no BSL LS), download and sha256, `onec-mod check`, MCP `check_code` and `get_complexity`
   (file level).
2. **C2:** LSP daemon (initialize, didOpen/didChange, publishDiagnostics, codeLens), method-level complexity, cache,
   auto-diagnostics in `write_module`, the `apply` gate.
3. **C3:** the "Check" section in the launcher, jump to VS Code/EDT, background watching, sandbox screenshots.
4. **C4 (optional):** `edt` and `platform` providers, `--format sonar/sarif`, upload to SonarQube (if a server
   exists).

If ADR 0003 were not accepted, the design would stay the same as a Python package `onec_mod/check/`.

## Consequences

- Checks work without an infobase and without the 1C platform (files only), including in CI.
- BSL LS is a JVM process: first start takes seconds, a full scan of a large configuration (ERP) minutes and
  ~1–2 GB of memory. Hence one full scan, then the daemon and cache.
- Rules and diagnostic texts come from BSL LS; we neither write nor maintain them.
- EDT's type-inference checks only via the optional `edt` provider; BSL LS finds some unknown-method errors less
  precisely than EDT.

## Open questions (at the time)

- BSL LS v1.0.7: the JSON reporter fields (`fileinfos[].diagnostics`, `metrics`, `mdoRef`) and the codeLens
  complexity format, to be checked on real output.
- EDT `validate` TSV columns and project import time, to be measured on a real dump.
- Is there a SonarQube server? If not, the upload part of C4 is skipped.
- Message language: the BSL LS `language` setting — `ru`/`en`.

## Why it was superseded

1Studio brought in `bsl-check` from 1C_Converter: the BSL LS rules reimplemented in Rust, with no JVM and much
less time and memory (see [comparison.html](../comparison.html)). Since ST-9 MCP `check_code` and `get_complexity` use it, and the window's "Check code" section and
`1studio-cli check` do too; BSL LS runs only when asked (`bsl_ls=true`). The daemon, the `edt`/`platform` providers
and the `apply` gate were not built.
