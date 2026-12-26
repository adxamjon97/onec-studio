# ADR 0005: One-click conversion cf/cfe/epf/erf ↔ 1C:EDT project (ibcmd + 1cedtcli, no licence)

- **Status:** Superseded by `onec-convert` (1Studio ST-4 in 0.2.0, ST-25 in 0.5.0): 1Studio converts every direction
  itself, without the 1C platform, ibcmd or 1C:EDT. The `onec-runner::convert` module described here still exists
  and is called by `1studio-cli base convert` only for a direction the converter does not have ready (none since
  ST-25).
- **Date:** 2026-11-30
- *Originally written for 1C_Launcher, 2026-11-30; translated from Russian for 1Studio.*

## Context

The goal: one button in the launcher — binary file (cf, cfe, epf, erf) → EDT project and EDT project → binary file.
Designer (1cv8 DESIGNER) needs a licence, so only `ibcmd` and `1cedtcli` are used.

Checked on a development machine (2026-11-30, EDT 2026.2.2, platforms 8.5.1.1150 and 8.5.4.2072, no licence
installed):

| Step | Command | Result |
|---|---|---|
| binary → XML | `ibcmd config export --file=<file> <dir>` | cf, cfe, epf: works, ~2 s |
| XML → EDT | `1cedtcli -data <ws> -command import --configuration-files <xml> --project <project>` | cf, cfe, epf: works, ~10 s |
| EDT → XML | `1cedtcli ... -command export --project <project> --configuration-files <xml>` | works, ~15 s |
| XML → binary | `ibcmd config import --out=<file> <dir or Name.xml>` | cf, cfe, epf: works |

Round trip (epf → EDT → epf → XML): all `.bsl` modules match; the XML differs only in the format-version attribute.

Limits found:

1. **XML format version.** `ibcmd` 8.5.4 writes XML 2.22, which EDT 2026.2.2 rejects (`platform-versions` up to
   8.5.1, XML 2.21). So the `ibcmd` version is chosen by the newest platform EDT supports (here 8.5.1).
2. **Temporary infobase.** `ibcmd --file` 8.5.4 works without an infobase, 8.5.1 needs one and by default uses the
   standalone-server folder in the user profile. Always create one in a temporary folder
   (`ibcmd infobase create --db-path=<tmp>/ib --data=<tmp>/data`) and pass `--data`/`--db-path`: the user's data is
   untouched and both versions work.
3. **epf/erf paths.** For epf `ibcmd` writes `<dir>.xml` + `<dir>/`, so the output is `<tmp>/xml/<Name>`; EDT
   returns `ExternalDataProcessors/<Name>.xml` (reports: `ExternalReports/`), and that `.xml` goes to `ibcmd import`.
4. **`1cedtcli -file` mode** hung for 10+ minutes on two imports in a row; separate `-command` calls take 10–15 s.
   Only `-command` is used, each with `-timeout`.
5. **Extension and report** imported into EDT without the main project; `--base-project-name` stays optional.

### About the licence

In practice, on a machine without a licence `ibcmd config export/import`, `infobase create` and
`1cedtcli import/export` ran without errors. 1C:EDT is free since 2021.1. The official pages are behind a login or
JavaScript, so an official "no licence needed" statement could not be quoted. Connecting clients to `ibsrv` is a
separate licence question; conversion does not use `ibsrv`.

## Options considered

| Option | Pros | Cons |
|---|---|---|
| `ibcmd` + `1cedtcli` (chosen) | no licence, checked on Linux, official tools | slow EDT JVM start (~10 s), versions must match |
| 1cv8 DESIGNER `/DumpConfigToFiles`, `/LoadExternalDataProcessorOrReportFromFiles` | works on old platforms too | needs a licence and a display |
| Our own reader/writer of the cf container | fast, no dependencies | a lot of work, closed format, high risk of errors |

## Decision

A small `convert` module inside `onec-runner` (not a separate crate):

```rust
pub enum Kind { Cf, Cfe, Epf, Erf }               // by extension; on the EDT side by the folder inside src/
pub enum Job { ToEdt { file: PathBuf, project: PathBuf }, FromEdt { project: PathBuf, file: PathBuf } }
pub fn plan(job: &Job, ibcmd: &Path, edtcli: &Path, tmp: &Path) -> Vec<RunSpec>; // pure function, tested
pub fn convert(job: Job, on_step: impl FnMut(Step)) -> Result<PathBuf>;          // plan + run, tmp cleaned
```

- Steps are a list of `RunSpec { tool: Tool::Ibcmd | Tool::EdtCli, .. }` run through `onec-runner::run`. On failure
  the EDT exit code (200–205) and the `[ERROR]` line of `ibcmd` become a readable message with the workspace log path.
- Platform choice: `1cedtcli platform-versions` (once, cached) ∩ installed platforms → the newest.
- A non-empty project folder triggers a question (EDT import appends to existing files); an existing binary file
  gets a `.bak`.
- CLI: `onec-mod convert <file.cf|.cfe|.epf|.erf> [project]` and `onec-mod convert <project> <file>`; the direction
  follows from the input.
- UI: a "Convert" dialog — drag-and-drop or pick a file/folder, the output path is suggested, one "Convert" button,
  step progress (XML → EDT), "Open folder" at the end; work runs in a separate thread.
- Tests: unit tests for `plan()` (paths, epf/erf, version choice); on a machine with 1C an `#[ignore]` integration
  round-trip test (a small epf in testdata).

## Consequences

- Works without a licence or display (in CI and on servers too).
- When EDT gains 8.5.4 support, the newer `ibcmd` is picked automatically, no code change.
- Windows: paths from `onec-core` platform discovery, `1cedtcli.exe`; to be checked later.
- Later: `.dt` (infobase) to EDT, loading from EDT into an infobase, batch conversion.

## Why it was superseded

1Studio took in the 1C_Converter engine (`onec-convert`), which reads and writes the cf container and the XML/EDT
formats itself — the third option above, once it was built and checked byte for byte against ibcmd and 1C:EDT. Since
ST-4 every ready direction runs there; since ST-25 (`xml2cf`, `edt2cf`) all directions do, so ibcmd and 1cedtcli are
no longer needed for conversion.
