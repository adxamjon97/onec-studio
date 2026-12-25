"""Builds readonly.tsv: properties of platform types that are read only ("Использование: Только чтение"), from
the platform's own help (FileStorage of shcntx_ru.hbk, unpacked as a zip).

    python3 -I gen_readonly.py <FileStorage.zip> > readonly.tsv
Columns: owner_ru (a type of the configuration as its kind: СправочникОбъект), property_ru, property_en."""
import html
import re
import sys
import zipfile

TITLE = re.compile(r'<h1 class="V8SH_pagetitle">([^<]*)</h1>')
PAIR = re.compile(r'^(.*)\.(\w+) \((.*)\.(\w+)\)$')
TAGS = re.compile(r'<[^>]+>')

z = zipfile.ZipFile(sys.argv[1])
rows = set()
for name in z.namelist():
    if '/properties/' not in name or not name.endswith('.html'):
        continue
    page = z.read(name).decode('utf-8', 'ignore')
    t = TITLE.search(page)
    if not t:
        continue
    m = PAIR.match(html.unescape(t.group(1)).strip())
    if not m:
        continue
    text = html.unescape(re.sub(r'\s+', ' ', TAGS.sub(' ', page)))
    if not re.search(r'Использование:\s*Только чтение', text):
        continue
    # the help marks some properties "read only" while the text says they are set (then saved by a method)
    if 'Изменение свойства возможно' in text or 'Чтобы сохранить значение свойства' in text:
        continue
    owner = m.group(1)
    if '.<' in owner:
        owner = owner.split('.<')[0]
    if owner.startswith('Глобальный контекст'):
        continue
    rows.add((owner, m.group(2), m.group(4)))
print('# owner_ru\tproperty_ru\tproperty_en (gen_readonly.py from the platform help)')
for r in sorted(rows):
    print('\t'.join(r))
