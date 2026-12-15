# Страницы настоящего releases.1c.ru

Сохранены 08.12.2026 своей учётной записью владельца (`ONEC_LOADER_DUMP_HTML=<папка>` — ядро кладёт туда каждую
страницу каталога, страницы входа — никогда) и вычищены перед добавлением в git:

- убраны `<script>` и `<style>`;
- имя учётной записи в шапке (ссылка на `login.1c.ru/user/profile`) заменено на «Пользователь»;
- значения `jsessionid`/`csrf`/`token` в ссылках (если есть) заменены на `X`;
- длинные таблицы укорочены: первые строки плюс нужные тестам (`total.html` — 25 продуктов и Platform83,
  DevelopmentTools10, Trade110, AIL; `project_*_all.html` — 12/6 версий плюс 8.3.25.1394, 8.3.10.2252, 11.4.13.71).

| Файл | Адрес |
| --- | --- |
| `total.html` | `/total` |
| `project_Platform83.html` | `/project/Platform83` — 10 версий и ссылка «Показать все обновления» |
| `project_Platform83_all.html`, `project_Trade110_all.html` | `/project/<nick>?allUpdates=true` |
| `version_files_*.html` | `/version_files?nick=&ver=` |

Тесты — `tests/real_pages.rs`. Cookies, пароль и логин в эти файлы не попадают.
