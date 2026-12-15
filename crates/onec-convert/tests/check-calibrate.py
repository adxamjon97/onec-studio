#!/usr/bin/env python3
"""Compares `edtconv check --json` with the json report of BSL Language Server on the same folder.

Usage: tests/check-calibrate.py <bsl-ls.json> <edtconv.json> [rule ...]
For each edtconv rule: how many findings both have (same file, line, start column), only BSL LS, only edtconv;
then up to 5 examples of each difference.
"""
import json, os, sys, urllib.parse as u
from collections import defaultdict


def load(path, rules=None):
    d = json.load(open(path))
    out = defaultdict(set)
    for f in d["fileinfos"]:
        p = os.path.normpath(u.unquote(f["path"]).replace("file://", ""))
        for x in f["diagnostics"]:
            if rules is None or x["code"] in rules:
                s = x["range"]["start"]
                out[x["code"]].add((p, s["line"], s["character"]))
    return out


def main():
    ours = load(sys.argv[2])
    rules = set(sys.argv[3:]) or set(ours)
    ref = load(sys.argv[1], rules)
    print(f"{'rule':32} {'both':>6} {'only BSL LS':>12} {'only edtconv':>13}")
    for r in sorted(rules):
        a, b = ref.get(r, set()), ours.get(r, set())
        print(f"{r:32} {len(a & b):>6} {len(a - b):>12} {len(b - a):>13}")
    for r in sorted(rules):
        a, b = ref.get(r, set()), ours.get(r, set())
        for name, diff in (("only BSL LS", a - b), ("only edtconv", b - a)):
            for e in sorted(diff)[:5]:
                print(f"  {r} {name}: {e[0][-60:]}:{e[1] + 1}:{e[2] + 1}")


if __name__ == "__main__":
    main()
