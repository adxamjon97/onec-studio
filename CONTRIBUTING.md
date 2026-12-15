# Contributing / Как помочь проекту

- Build: `cargo build --release -p onec-studio -p onec-studio-cli`. Tests: `scripts/test.sh` (no 1C and no network needed).
- One change per pull request; add or update tests for the behaviour you change; keep `cargo test --workspace` green.
- Window text goes through `tr()`; add the Russian, English and Uzbek line to `crates/onec-reader-ui/i18n/strings.tsv`.
- Nothing may write into 1C infobases or `.1CD` files; `ibases.v8i` changes only on an explicit user action.
- Do not commit 1C platform files, configurations or other material you have no right to publish.

RU: сборка и тесты — как выше; одна правка — один pull request с тестами; тексты окна — через `tr()` и
`strings.tsv` (ru/en/uz); в базы 1С ничего не пишется.
