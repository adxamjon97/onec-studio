#!/usr/bin/env bash
# The verdict of scripts/frames-test.sh from the logs: per scenario and step — slow frames (over 8 ms), the worst
# frame, the time to the first frame, the module checks, memory. Fails (exit 1) when a frame after the mark
# «warm» is over the limit or a scenario has no log. A step may carry its own limit: «== step: magic limit=150»
# (a one-time action that lays out a whole new text, as opening a module does).
#   summary.sh <limit ms> <out folder> <scenario …>
set -uo pipefail
MAX=$1 OUT=$2; shift 2
TSV=$OUT/summary.tsv
printf 'scenario\tstep\tslow_frames\tworst_ms\n' > "$TSV"
bad=0
for s in "$@"; do
  L=$OUT/$s.log
  if [ ! -s "$L" ] || ! grep -q '^== step: end' "$L"; then
    echo "FAIL $s: нет лога или сценарий не дошёл до конца ($L)"; bad=1; continue
  fi
  awk -v s="$s" -v max="$MAX" -v tsv="$TSV" '
    /^first frame:/ { first = $3 }
    /^module check:/ { checks = checks sprintf(" %s", $3) }
    /^== step: / {
      step = $3; lim = max
      if ($4 ~ /^limit=/) lim = substr($4, 7) + 0
      if (!(step in n)) { order[++k] = step; n[step] = 0; w[step] = 0 }
      next
    }
    /^slow frame:/ {
      ms = $3 + 0; st = (step == "" ? "start" : step)
      if (!(st in n)) { order[++k] = st; n[st] = 0; w[st] = 0 }
      n[st]++; if (ms > w[st]) w[st] = ms
      if (step != "" && step != "end" && ms > lim) { over++; msg = msg sprintf("  %.1f ms на шаге %s (предел %s)\n", ms, st, lim) }
    }
    /^VmHWM:/ { hwm = $2 / 1024 }
    /^VmRSS:/ { rss = $2 / 1024 }
    END {
      for (i = 1; i <= k; i++) if (order[i] != "end") printf "%s\t%s\t%d\t%.1f\n", s, order[i], n[order[i]], w[order[i]] >> tsv
      printf "%s %s: первый кадр %s мс; проверки модуля, мс:%s; память %.0f МБ (пик %.0f МБ)\n", (over ? "FAIL" : "ok  "), s, first, (checks == "" ? " —" : checks), rss, hwm
      printf "%s", msg
      exit (over ? 1 : 0)
    }' "$L" || bad=1
done
column -t -s $'\t' "$TSV"
[ $bad = 0 ] && echo "frames-test: все кадры после старта не дольше $MAX мс" || echo "frames-test: есть кадры дольше $MAX мс"
exit $bad
