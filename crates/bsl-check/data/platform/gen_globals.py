"""Builds globals.tsv: the methods of the global context (Russian and English names), from the platform's own
help (FileStorage of shcntx_ru.hbk, unpacked as a zip).

    python3 -I gen_globals.py <FileStorage.zip> > globals.tsv"""
import html
import re
import sys
import zipfile

TITLE = re.compile(r'<h1 class="V8SH_pagetitle">([^<]*)</h1>')
z = zipfile.ZipFile(sys.argv[1])
rows = set()
for name in z.namelist():
    if '/methods/' not in name or not name.endswith('.html'):
        continue
    t = TITLE.search(z.read(name).decode('utf-8', 'ignore'))
    m = t and re.match(r'^Глобальный контекст\.(\w+) \(Global context\.(\w+)\)', html.unescape(t.group(1)))
    if m:
        rows.add(m.groups())
print('# ru\ten (gen_globals.py from the platform help)')
for r in sorted(rows):
    print('\t'.join(r))
