"""Builds since.tsv: platform types, methods and properties with the version they appeared in, from the
platform's own help (FileStorage of shcntx_ru.hbk, unpacked as a zip). Only what appeared after 8.3.0 is kept.

    python3 -I gen_since.py <FileStorage.zip> > since.tsv
Columns: owner_ru, owner_en (empty for the global context; the type itself for a type row), member_ru,
member_en (empty for a type row), since."""
import re
import sys
import zipfile

TITLE = re.compile(r'<h1 class="V8SH_pagetitle">([^<]*)</h1>')
SINCE = re.compile(r'class="V8SH_versionInfo">Доступен, начиная с версии (8\.\d+(?:\.\d+)?)')
PAIR = re.compile(r'^(.*?) \((.*)\)$')


def version(v):
    return tuple(int(x) for x in (v.split('.') + ['0'])[:3])


rows = set()
z = zipfile.ZipFile(sys.argv[1])
for name in z.namelist():
    if not name.endswith('.html') or '/events/' in name or '/formparams/' in name or '/ctors/' in name:
        continue
    t = z.read(name).decode('utf-8', 'ignore')
    title, since = TITLE.search(t), SINCE.search(t)
    if not title or not since or version(since.group(1)) <= (8, 3, 0):
        continue
    m = PAIR.match(title.group(1).strip())
    if not m:
        continue
    ru, en = m.group(1), m.group(2)
    member = '/methods/' in name or '/properties/' in name
    if member:
        if '.' not in ru or '.' not in en:
            continue
        o_ru, m_ru = ru.rsplit('.', 1)
        o_en, m_en = en.rsplit('.', 1)
        if o_ru == 'Глобальный контекст':
            o_ru = o_en = ''
        rows.add((o_ru, o_en, m_ru, m_en, since.group(1)))
    elif ' ' not in ru:
        rows.add((ru, en, '', '', since.group(1)))
for r in sorted(rows):
    print('\t'.join(r))
