#!/usr/bin/env python3
"""Complexity of edtconv against BSL LS: per method (values from CognitiveComplexity / CyclomaticComplexity
messages, only methods above the thresholds) and per file (metrics cognitiveComplexity / cyclomaticComplexity).

Usage: tests/check-complexity.py <bsl-ls.json> <edtconv.json>
"""
import json, os, re, sys, urllib.parse as u


def files(path):
    out = {}
    for f in json.load(open(path))["fileinfos"]:
        out[os.path.normpath(u.unquote(f["path"]).replace("file://", ""))] = f
    return out


def per_method(f, code):
    vals = {}
    for x in f["diagnostics"]:
        if x["code"] == code:
            m = re.search(r'"(.+)" с (\d+) до', x["message"])
            if m:
                vals[(m.group(1), x["range"]["start"]["line"])] = int(m.group(2))
    return vals


def main():
    ref, ours = files(sys.argv[1]), files(sys.argv[2])
    for code, metric in (("CognitiveComplexity", "cognitiveComplexity"), ("CyclomaticComplexity", "cyclomaticComplexity")):
        same = diff = missing = extra = 0
        examples = []
        fsame = fdiff = 0
        fex = []
        for p, rf in ref.items():
            of = ours.get(p)
            if of is None:
                continue
            a, b = per_method(rf, code), per_method(of, code)
            for k, v in a.items():
                if k not in b:
                    missing += 1
                    examples.append((p, k, v, None))
                elif b[k] == v:
                    same += 1
                else:
                    diff += 1
                    examples.append((p, k, v, b[k]))
            extra += len(set(b) - set(a))
            rm, om = (rf.get("metrics") or {}).get(metric), (of.get("metrics") or {}).get(metric)
            if rm is not None and om is not None:
                if rm == om:
                    fsame += 1
                else:
                    fdiff += 1
                    fex.append((p, rm, om))
        print(f"{code}: methods same {same}, other value {diff}, only BSL LS {missing}, only edtconv {extra}; "
              f"files with the same total {fsame}, other {fdiff}")
        for p, k, v, w in examples[:8]:
            print(f"  {p[-50:]} {k[0]} (line {k[1] + 1}): BSL LS {v}, edtconv {w}")
        for p, rm, om in fex[:4]:
            print(f"  total {p[-50:]}: BSL LS {rm}, edtconv {om}")


if __name__ == "__main__":
    main()
