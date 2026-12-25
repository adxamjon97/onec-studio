#!/usr/bin/env bash
# ST-25: round-trip of the .cf build. cf → xml (A) → cf → xml (B), A against B.
# Usage: scripts/cf-roundtrip.sh <file.cf | xml-dir> <work-dir>   (CLI=путь к 1C_Studio_cli)
set -u
src=$1; w=$2; cli=${CLI:-$(dirname "$0")/../target/release/1C_Studio_cli}
mkdir -p "$w"; export TMPDIR=${TMPDIR:-$w}
if [ -d "$src" ]; then a=$src; else a=$w/a; [ -d "$a" ] || { "$cli" convert cf2xml "$src" "$a" >"$w/a.log" 2>&1; rc=$?; [ $rc = 0 ] || [ $rc = 3 ]; } || { echo "cf2xml A failed"; exit 1; }; fi
s=$(date +%s%N)
"$cli" convert xml2cf "$a" "$w/b.cf" >"$w/build.log" 2>&1 || { echo "xml2cf failed"; tail "$w/build.log"; exit 1; }
echo "xml2cf: $(( ($(date +%s%N)-s)/1000000 )) ms, примечаний $(grep -c '^примечание' "$w/build.log")"
mv "$w/b" "$w/b.old.$(date +%s)" 2>/dev/null
# code 3: done, with notes (what is not translated yet)
{ "$cli" convert cf2xml "$w/b.cf" "$w/b" >"$w/b.log" 2>&1; rc=$?; [ $rc = 0 ] || [ $rc = 3 ]; } || { echo "cf2xml B failed"; tail "$w/b.log"; exit 1; }
bash "$(dirname "$0")/../crates/onec-convert/tests/diff-golden.sh" "$a" "$w/b" > "$w/diff.txt"
# ConfigDumpInfo.xml: the versions of the streams are new on every build — not compared
d=$(grep -c '^DIFF' "$w/diff.txt"); m=$(grep -c '^MISSING' "$w/diff.txt"); x=$(grep -c '^EXTRA' "$w/diff.txt")
grep -q '^DIFF    ConfigDumpInfo.xml' "$w/diff.txt" && d=$((d-1))
same=$(sed -n 's/^same=\([0-9]*\).*/\1/p' "$w/diff.txt"); total=$((same+d+m))
echo "same=$same diff=$d missing=$m extra=$x — $(( same*1000/total/10 )).$(( same*1000/total%10 )) %"
