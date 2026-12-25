# Notices / Третьи стороны

The project as a whole is MIT-licensed (`LICENSE`). Some parts come from other projects and keep their licenses:

| Part | Source | License |
|---|---|---|
| `crates/bsl-check` | rules ported from [BSL Language Server](https://github.com/1c-syntax/bsl-language-server) and [sonar-bsl-plugin-community](https://github.com/1c-syntax/sonar-bsl-plugin-community); test modules from BSL LS | LGPL-3.0-or-later (`crates/bsl-check/LICENSE-LGPL-3.0`, `crates/bsl-check/NOTICE.md`) |
| `crates/bsl-check/src/edt` | checks ported from [v8-code-style](https://github.com/1C-Company/v8-code-style) | EPL-2.0 (see each file's header) |
| BSL grammar | [tree-sitter-bsl](https://github.com/alkoleft/tree-sitter-bsl) | MIT |
| `crates/onec-convert` (parts of the binary format readers) | ported from v8conv | MIT |
| `crates/onec-convert/docs/rules` | rule descriptions based on the BSL Language Server documentation | LGPL-3.0-or-later |
| `crates/onec-convert/templates/new`, `crates/onec-convert/tests/fixtures/new-cfg`, `new-ext` | object templates and test skeletons after cc-1c-skills (© 2025-2026 Nick Shirokov) | MIT (`crates/onec-convert/templates/LICENSE-cc-1c-skills`) |
| `crates/bsl-check/data/spell` | Russian word list of LanguageTool (as used by BSL LS), based on aot.ru | LGPL (`crates/bsl-check/NOTICE.md`) |
| `crates/bsl-check/data/platform` | names of platform types and methods with their versions, from the platform syntax help (names only, no descriptions) | — (`crates/bsl-check/NOTICE.md`) |
| `third_party/ui-kit` | ui-kit 0.2.0 (egui styles) | MIT; Inter font — SIL OFL 1.1 (`third_party/ui-kit/assets/fonts/Inter-LICENSE.txt`) |
| `crates/onec-reader-ui/assets/fonts` | IBM Plex Mono, Lucide icons (subset) | SIL OFL 1.1, ISC (`assets/fonts/LICENSES`) |
| `tools/runtime-libs` (fetched at release build, not stored here) | libwoff2 1.0.2, brotli 1.0.9 from Debian 11 | MIT |

**Trademarks.** 1C, 1C:Enterprise, 1C:EDT («1С», «1С:Предприятие») are trademarks of 1C LLC (ООО «1С»).
This project is independent, is not affiliated with or endorsed by 1C, and contains no 1C program code.
It works with files and programs the user already has; downloading from releases.1c.ru needs the user's own account.
