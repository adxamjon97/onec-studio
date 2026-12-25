"""Builds deprecated.tsv: platform types, methods and properties not recommended since a version, with
the recommended replacements, from the platform's own help (FileStorage of shcntx_ru.hbk, unpacked as a zip).

    python3 -I gen_deprecated.py <FileStorage.zip> > deprecated.tsv
Columns: owner_ru, owner_en (empty for the global context; the type itself for a type row), member_ru,
member_en (empty for a type row), deprecated since, replacements (Russian names, «, » between them)."""
import posixpath
import re
import sys
import zipfile

TITLE = re.compile(r'<h1 class="V8SH_pagetitle">([^<]*)</h1>')
SINCE = re.compile(r'Не рекомендуется использовать, начиная с версии (8\.\d+(?:\.\d+)?)')
BLOCK = re.compile(r'<ul class="__DEPRECATED_SHOW_STYLE__">(.*?)</ul>', re.S)
HREF = re.compile(r'<a href="(?:v8help://SyntaxHelperContext/)?([^"]+)">')
PAIR = re.compile(r'^(.*?) \((.*)\)$')
GLOBAL_PROPS = {'МенеджерОбработкиОшибок': 'ОбработкаОшибок', 'КлиентскоеПриложениеМенеджер': 'КлиентскоеПриложение'}

z = zipfile.ZipFile(sys.argv[1])
names = set(z.namelist())


def title_of(path):
    if path not in names:
        return None
    t = TITLE.search(z.read(path).decode('utf-8', 'ignore'))
    m = t and PAIR.match(t.group(1).strip())
    if not m:
        return None
    # a manager type reached through its global property: the property's name, as code writes it
    ru = m.group(1).replace('Глобальный контекст.', '')
    for t, prop in GLOBAL_PROPS.items():
        if ru.startswith(t + '.'):
            ru = prop + ru[len(t):]
    return ru


rows = set()
for name in sorted(names):
    if not name.endswith('.html') or '/events/' in name or '/formparams/' in name or '/ctors/' in name:
        continue
    t = z.read(name).decode('utf-8', 'ignore')
    title, since = TITLE.search(t), SINCE.search(t)
    if not title or not since:
        continue
    m = PAIR.match(title.group(1).strip())
    if not m:
        continue
    ru, en = m.group(1), m.group(2)
    repl = []
    b = BLOCK.search(t)
    for href in HREF.findall(b.group(1) if b else ''):
        path = href if href.startswith('objects/') else posixpath.normpath(posixpath.join(posixpath.dirname(name), href))
        r = title_of(path)
        if r and r not in repl:
            repl.append(r)
    member = '/methods/' in name or '/properties/' in name
    if member:
        if '.' not in ru or '.' not in en:
            continue
        o_ru, m_ru = ru.rsplit('.', 1)
        o_en, m_en = en.rsplit('.', 1)
        if o_ru == 'Глобальный контекст':
            o_ru = o_en = ''
        rows.add((o_ru, o_en, m_ru, m_en, since.group(1), ', '.join(repl)))
    elif ' ' not in ru:
        rows.add((ru, en, '', '', since.group(1), ', '.join(repl)))
for r in sorted(rows):
    print('\t'.join(r))
