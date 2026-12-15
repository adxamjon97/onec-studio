# Библиотеки для 1С (встраиваются в 1C_Studio)

`x86_64/` — библиотеки, которых 1С ждёт под именами, которых нет на части систем. Встраиваются в окно
(`scripts/release.sh`, `ONEC_RUNTIME_LIBS`), распаковываются в кэш, при запуске 1С в `LD_LIBRARY_PATH`
попадают только те, которых в системе нет (`crates/onec-core/src/runtime.rs`).

| Файл | Откуда | Лицензия | Зачем |
|---|---|---|---|
| libwoff2dec.so.1.0.2, libwoff2common.so.1.0.2 | Debian 11, libwoff1 1.0.2 | MIT (LICENSE-woff2) | webkit2gtk-4.0 (окна 1С с HTML) собран под 1.0.2; в Arch — 1.0.3 |
| libbrotlidec.so.1.0.9, libbrotlicommon.so.1.0.9 | Debian 11, libbrotli1 | MIT (LICENSE-brotli) | зависимость woff2 |

Обновить: `podman run --rm --network host -v $PWD:/src 1c-studio-linux bash /src/tools/runtime-libs/fetch.sh /src/tmp/runtime-libs`,
затем скопировать в `x86_64/`. Нужна glibc ≤ 2.31 (проверяет release.sh).

## Не встраиваются (ставит система)

Проверка: `scripts/portability/runtime-libs-test.sh` (ldd бинарников и библиотек 1С 8.3.25, 8.5.1, 8.5.4 в чистых
Debian 12, Ubuntu 22.04/24.04, Fedora 41). Чего не хватает на минимальной системе — большие и LGPL/GPL, их ставит
пакетный менеджер (кнопка «Установить библиотеки» / команда в «Проверке запуска»):

- GTK 3 и её окружение: libgtk-3, libgdk-3, libatk-1.0, libpango, libpangocairo, libcairo, libcairo-gobject,
  libgdk_pixbuf-2.0, libglib-2.0/gio/gobject/gthread, libX11, libSM, libXxf86vm;
- WebKit: libwebkit2gtk-4.0 (8.5.4 — и 4.1), libjavascriptcoregtk-4.0, libsoup-2.4;
- OpenGL: libGL, libGLU (8.5.x); печать: libcups; Kerberos: libgssapi_krb5, libkrb5, libk5crypto (8.3.25, 8.5.1);
- 8.5.4: libuno_* (LibreOffice UNO, нужен только для работы с офисными документами).
