#!/bin/sh
# All tests of 1C_Studio with one command (no 1C, no network: the site is the local mock).
set -e
cd "$(dirname "$0")/.."
cargo test --workspace "$@"
