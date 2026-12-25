#!/usr/bin/env python3
"""edtconv vs 1C tools (1cedtcli, ibcmd): wall time, peak memory, output size.

Usage: tests/bench.py <edtconv binary> <work dir> [--skip-big | --chain-only]
--chain-only: only the ExtApi.cfe chain, in the EDT workspace a previous full run left in <work dir>.
Writes <work dir>/bench.json and prints a Markdown table (paste into README.md).
Peak memory is the max RSS of the tool's process tree (getrusage of children).
"""
import json, os, resource, shutil, subprocess, sys, time

C = __import__("os").environ.get("ONEC_BENCH_ROOT", ".")
EDT = "/opt/1C/1CE/components/1c-edt-2026.2.2+21-x86_64/1cedtcli"
IBCMD = "/opt/1cv8/x86_64/8.3.25.1394/ibcmd"
IBCMD_85 = "/opt/1cv8/x86_64/8.5.4.2072/ibcmd"  # XML format 2.21 (8.5) is unknown to 8.3.25
# EDT 2026.2 needs Java 25 (osgi.requiredJavaVersion); the system default (21) makes 1cedtcli exit
# silently with code 1 - so the bundled JDK goes first in PATH.
EDT_JAVA = "/opt/1C/1CE/components/axiom-jdk-full-25.0.4+5-x86_64"
EDT_MEMORY = "-Xmx7g"  # as ext.json edtMemory

XML_CFG_SMALL = f"{C}/tmp/convert-recipes/xml-cfg"
XML_UT = f"{C}/projects/Ext/reference/main_cfg_xml"
XML_EXTAPI = f"{C}/projects/Ext/build/xml"
EPF_DUMPS = {
    "Шаблон (8.5)": f"{C}/tmp/convert-recipes/xml-epf",
    "CR_Тесты": f"{C}/projects/CompanyReports/tests",
    "EXT_Tests": f"{C}/projects/Ext/src/1c/EXT_Tests",
    "EXT_Товар1С": f"{C}/projects/Ext/src/1c/EXT_Товар1С",
}


def run(cmd, env=None, timeout=3600):
    """Runs cmd; returns (seconds, peak RSS MB of this child tree, rc, tail of output)."""
    before = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    t = time.monotonic()
    p = subprocess.run(cmd, capture_output=True, text=True, env=env, timeout=timeout)
    sec = time.monotonic() - t
    after = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    # ru_maxrss of children is a running max: a smaller later process cannot be seen,
    # so every measured command runs in its own python child (see measure()).
    return sec, max(after, before) // 1024, p.returncode, (p.stdout + p.stderr)[-400:]


def measure(cmd, env=None):
    """Runs cmd in a fresh python child so its peak RSS is its own."""
    code = (
        "import json,sys,os;sys.path.insert(0,%r);import bench;"
        "print(json.dumps(bench.run(%r, env=%r)))" % (os.path.dirname(__file__), cmd, env)
    )
    out = subprocess.run([sys.executable, "-c", code], capture_output=True, text=True).stdout
    sec, mb, rc, tail = json.loads(out.strip().splitlines()[-1])
    return {"sec": round(sec, 3), "mb": mb, "rc": rc, "tail": tail}


def size(path):
    if os.path.isfile(path):
        return os.path.getsize(path)
    return sum(os.path.getsize(os.path.join(d, f)) for d, _, fs in os.walk(path) for f in fs)


def files(path):
    if os.path.isfile(path):
        return 1
    return sum(len(fs) for _, _, fs in os.walk(path))


def edt_env():
    e = dict(os.environ)
    e["_JAVA_OPTIONS"] = EDT_MEMORY
    e["JAVA_HOME"] = EDT_JAVA
    e["PATH"] = EDT_JAVA + "/bin:" + e["PATH"]
    return e


def main():
    tool, work = sys.argv[1], os.path.abspath(sys.argv[2])
    skip_big = "--skip-big" in sys.argv
    chain_only = "--chain-only" in sys.argv
    if not chain_only:
        shutil.rmtree(work, ignore_errors=True)
        os.makedirs(work)
    res = []
    if chain_only and os.path.exists(f"{work}/bench.json"):
        res = [r for r in json.load(open(f"{work}/bench.json")) if not r["case"].startswith("Цепочка")]

    def add(case, who, r, out=None):
        r.update(case=case, tool=who)
        if out and os.path.exists(out):
            r.update(out_bytes=size(out), out_files=files(out))
        res.append(r)
        print(f"{case:30} {who:10} {r['sec']:>9}s {r['mb']:>6} MB rc={r['rc']}", flush=True)
        json.dump(res, open(f"{work}/bench.json", "w"), ensure_ascii=False, indent=1)

    if chain_only:
        cfe_chain(tool, work, add)
        return

    # XML -> EDT
    cases = [("XML→EDT: малая конфигурация", XML_CFG_SMALL, "small", None)]
    if not skip_big:
        cases += [
            ("XML→EDT: УТ (35 625 файлов)", XML_UT, "UT", None),
            ("XML→EDT: расширение ExtApi", XML_EXTAPI, "ExtApi", "UT"),
        ]
    for case, src, name, base in cases:
        ws = f"{work}/edt-ws-big" if name in ("UT", "ExtApi") else f"{work}/edt-ws-{name}"
        cmd = [EDT, "-data", ws, "-timeout", "3600", "-command", "import",
               "--configuration-files", src, "--project", f"{work}/edt/{name}"]
        if base:
            cmd[-2:-2] = ["--base-project-name", base]
        add(case, "1cedtcli", measure(cmd, edt_env()), f"{work}/edt/{name}")
        cmd = [tool, "xml2edt", src, f"{work}/conv/{name}"]
        if base:
            cmd += ["--base-project", base]
        add(case, "edtconv", measure(cmd), f"{work}/conv/{name}")

    # XML -> epf
    ib = f"{work}/ib"
    add("ibcmd: создание временной базы", "ibcmd",
        measure([IBCMD, "infobase", "create", f"--data={ib}/data", f"--db-path={ib}/ib"]))
    measure([IBCMD_85, "infobase", "create", f"--data={ib}85/data", f"--db-path={ib}85/ib"])
    for name, src in EPF_DUMPS.items():
        ibcmd, base = (IBCMD_85, ib + "85") if "8.5" in name else (IBCMD, ib)
        case = f"XML→epf: {name}"
        out = f"{work}/epf-ibcmd/{name}.epf"
        os.makedirs(os.path.dirname(out), exist_ok=True)
        add(case, "ibcmd", measure([ibcmd, "config", "import", f"--data={base}/data",
                                    f"--db-path={base}/ib", f"--out={out}", src]), out)
        out = f"{work}/epf-conv/{name}.epf"
        os.makedirs(os.path.dirname(out), exist_ok=True)
        add(case, "edtconv", measure([tool, "build", src, out]), out)


def cfe_chain(tool, work, add):
    """EDT project -> .cfe as the build does it: 1cedtcli export -> ibcmd config import --out.

    Uses the workspace with UT and ExtApi that the XML->EDT cases filled (edt-ws-big).
    """
    ws, chain = f"{work}/edt-ws-big", f"{work}/chain"
    shutil.rmtree(chain, ignore_errors=True)
    os.makedirs(chain)
    xml, cfe = f"{chain}/xml", f"{chain}/ExtApi.cfe"
    add("Цепочка ExtApi: 1) EDT→XML", "1cedtcli", measure(
        [EDT, "-data", ws, "-timeout", "3600", "-command", "export",
         "--project-name", "ExtApi", "--configuration-files", xml], edt_env()), xml)
    ib = f"{chain}/ib"
    add("Цепочка ExtApi: 2) временная база", "ibcmd",
        measure([IBCMD, "infobase", "create", f"--data={ib}/data", f"--db-path={ib}/ib"]))
    add("Цепочка ExtApi: 3) XML→cfe", "ibcmd", measure(
        [IBCMD, "config", "import", f"--data={ib}/data", f"--db-path={ib}/ib", f"--out={cfe}", xml]), cfe)
    help_ = subprocess.run([tool, "--help"], capture_output=True, text=True).stdout
    if "edt2cfe" in help_:
        out = f"{chain}/ExtApi-edtconv.cfe"
        add("Цепочка ExtApi: EDT→cfe", "edtconv",
            measure([tool, "edt2cfe", f"{work}/edt/ExtApi", out]), out)


if __name__ == "__main__":
    main()
