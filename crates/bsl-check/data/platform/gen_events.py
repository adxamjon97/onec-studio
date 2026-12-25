"""Builds events.tsv: platform events that a module of a configuration object handles by a method of the same
name, from the platform's own help (FileStorage of shcntx_ru.hbk, unpacked as a zip).

    python3 -I gen_events.py <FileStorage.zip> > events.tsv
Columns: owner (СправочникОбъект, РегистрСведенийНаборЗаписей, КонстантаМенеджерЗначения, Модуль команды,
Глобальный контекст, ...), event_ru, event_en, signatures (each `min-max`, `;` between the variants of the
syntax), the parameters of the first variant (`, ` between)."""
import html
import re
import sys
import zipfile

SYNTAX = re.compile(r'Синтаксис:\s*\w+\(([^)]*)\)')
TAGS = re.compile(r'<[^>]+>')
TITLE = re.compile(r'<h1 class="V8SH_pagetitle">([^<]*)</h1>')
WANT = re.compile(r'^(\w+(?:Объект|Менеджер|НаборЗаписей|МенеджерЗначения))\.<[^>]*>\.(\w+) \(\w+\.<[^>]*>\.(\w+)\)$')
FIXED = re.compile(r'^(Глобальный контекст|Модуль команды|Модуль бота)\.(\w+) \([\w ]+\.(\w+)\)$')

z = zipfile.ZipFile(sys.argv[1])
rows = set()
for name in z.namelist():
    if '/events/' not in name or not name.endswith('.html'):
        continue
    page = z.read(name).decode('utf-8', 'ignore')
    t = TITLE.search(page)
    if not t:
        continue
    title = html.unescape(t.group(1)).strip()
    m = WANT.match(title) or FIXED.match(title)
    if m:
        text = html.unescape(re.sub(r'\s+', ' ', TAGS.sub(' ', page)))
        sigs, first = [], None
        for args in SYNTAX.findall(text):
            ps = re.findall(r'<(\w+)>', args)
            opt = sum(1 for p in ps if re.search(r'<' + p + r'> \(необязательный\)', text))
            sigs.append(f'{len(ps) - opt}-{len(ps)}')
            if first is None:
                first = ', '.join(ps)
        rows.add(m.groups() + (';'.join(dict.fromkeys(sigs)), first or ''))
print('# owner\tevent_ru\tevent_en\tsignatures\tparameters (gen_events.py from the platform help)')
for r in sorted(rows):
    print('\t'.join(r))
