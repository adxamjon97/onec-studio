#!/usr/bin/env bash
# Differential check: Rust output vs Node v8conv golden. Usage: diff-golden.sh <golden-dir> <rust-dir>
# Inline keep comments (<!--xml-keep:...-->, the lossless-roundtrip layer) are compared separately: KEEP=1 to include them.
g=$1; r=$2; same=0; diff=0; miss=0; extra=0
strip() { if [ "$KEEP" = 1 ]; then cat "$1"; else perl -0pe 's/<!--xml-keep:.*?-->\r?\n?//gs' "$1"; fi; }
while IFS= read -r f; do
  if [ ! -f "$r/$f" ]; then miss=$((miss+1)); echo "MISSING $f"
  elif cmp -s <(strip "$g/$f") <(strip "$r/$f"); then same=$((same+1)); else diff=$((diff+1)); echo "DIFF    $f"; fi
done < <(cd "$g" && find . -type f -not -path './.xml-keep/*' | sed 's|^\./||' | sort)
while IFS= read -r f; do [ -f "$g/$f" ] || { extra=$((extra+1)); echo "EXTRA   $f"; }; done < <(cd "$r" && find . -type f | sed 's|^\./||' | sort)
echo "same=$same diff=$diff missing=$miss extra=$extra"
