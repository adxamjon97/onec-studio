<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/img/wordmark-dark.png">
    <img src="docs/img/wordmark-light.png" alt="1C Studio" width="360">
  </picture>
</p>

<p align="center">1C:Enterprise dasturchisi uchun bitta dastur: bazalar va relizlar, platformasiz cf/cfe/epf ↔ XML ↔ EDT
konvertori, .1CD va .dt ni oʻqish, Java siz BSL tekshiruvi va 1C:EDT ga oʻxshash muharrir.</p>

<p align="center">
  <a href="https://github.com/adxamjon97/onec-studio/actions/workflows/ci.yml"><img src="https://github.com/adxamjon97/onec-studio/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/adxamjon97/onec-studio/releases"><img src="https://img.shields.io/github/v/release/adxamjon97/onec-studio" alt="Reliz"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT%20%2F%20LGPL--3.0-blue.svg" alt="Litsenziya"></a>
</p>

<p align="center"><a href="README.md">English</a> · <a href="README.ru.md">Русский</a> · Oʻzbekcha</p>

<p align="center"><img src="docs/img/editor/02-module.png" alt="1C Studio «Muharrir» boʻlimi" width="900"></p>

## Imkoniyatlar

Oʻlchovlar 24–25.12.2026: 3 ta ishga tushirishning medianasi, AMD Ryzen 7 7840HS (16 oqim), Linux. Barcha raqamlar va
shartlar — [docs/comparison.html](docs/comparison.html).

- **1C platformasi kerak emas.** Konvertatsiya, bazalarni oʻqish va kodni tekshirish 1C, litsenziya va Java siz
  ishlaydi. Dastur — taxminan 40 MB lik bitta fayl, 1C:EDT esa JDK bilan birga 7,4 GB.
- **EDT → cf/cfe/epf bir qadamda,** oraliq XML siz: 0,7 s, 1cedtcli + ibcmd da esa 19,6 s (28 marta tez).
- **EDT → XML 1C:EDT dan 32 marta tez** katta konfiguratsiyada: 6,1 s ga 196 s, xotira 0,9 GB ga 5,3 GB.
- **BSL tekshiruvi BSL Language Server dan 20 marta tez** kengaytmada: 0,5 s ga 9,9 s, 234 MB ga 1,9 GB. Katta
  konfiguratsiyada (8 474 modul) — 41 s ga 81 s, 1,3 GB ga 4,9 GB.
- **BSL LS ning 197 ta qoidasining hammasi;** uning test namunalarida 145 tadan 145 tasi mos keladi. Ustiga — qatʼiy
  turlar, 1C standartlari boʻyicha maslahatlar va metamaʼlumot tekshiruvlari.
- **ibcmd yiqiladigan joyda cf → XML:** katta konfiguratsiya barcha yadrolarda 14,3 s; ibcmd 8.3.25 barcha yadrolarda
  oqim formati xatosi bilan toʻxtaydi, bitta oqimda 63 s (bizda 52 s).
- **1C siz oʻqish:** .1CD bazalari, maʼlumotlari bilan .dt chiqarmalari (321 544 qator 6 s da), .mxl jadval
  hujjatlari, roʻyxatga olish jurnali.
- **1C:EDT ga oʻxshash muharrir:** oʻrnatilgan platforma maʼlumotnomasidan maslahatlar va F1, forma muharriri, soʻrov
  konstruktori, yangi va oʻzlashtirilgan obyektlar, Git. Ctrl+B ishlov berishni 0,5 s da yigʻadi.
- **Linux, Windows va macOS,** x86-64 va ARM64; oyna oʻzbek, rus va ingliz tillarida.

Qayerda tez emas: katta konfiguratsiyada bitta oqimda cf → XML ibcmd dan koʻproq xotira oladi (0,91 GB ga 0,73 GB),
katta .cf ni yigʻish esa 2,0 GB. ibcmd 8.5.4 har ishga tushganda taxminan 43 s litsenziya qidiradi, shuning uchun u
bilan solishtirishlar asosan shu qidiruvni oʻlchaydi; asosiy solishtiruv — ibcmd 8.3.25 bilan.

## Oʻrnatish

Fayllar [Releases](https://github.com/adxamjon97/onec-studio/releases) sahifasida; qaysi birini olish —
[docs/uz/platforms.md](docs/uz/platforms.md).

| Tizim | Qanday |
|---|---|
| Windows 10/11 | `1C_Studio-<v>-windows-x86_64.msi` (yoki `aarch64`), yoki koʻchma `.exe` / `.zip` |
| macOS 11+ | `1C_Studio-<v>-macos-aarch64.dmg` (Apple silicon) yoki `-x86_64.dmg` (Intel) |
| Ubuntu, Debian, Mint | `sudo apt install ./1c-studio_<v>_amd64.deb` |
| Fedora, RHEL, openSUSE | `sudo dnf install ./1c-studio-<v>-1.x86_64.rpm` / `sudo zypper install ./…rpm` |
| Arch, Manjaro | `sudo pacman -U 1c-studio-bin-<v>-1-x86_64.pkg.tar.zst` yoki `PKGBUILD-1c-studio-bin` bilan `makepkg -si` |
| NixOS / Nix | `nix run github:adxamjon97/onec-studio` (oyna), `nix run github:adxamjon97/onec-studio#cli` |
| Istalgan Linux | `1C_Studio-<v>-x86_64.AppImage`, Flatpak yoki statik `1C_Studio_cli-<v>-linux-x86_64-musl` |
| Manba koddan | `cargo build --release -p onec-studio -p onec-studio-cli` (Rust 1.85+) |

Yigʻmalar hozircha imzolanmagan: macOS birinchi ishga tushirishda tasdiq soʻraydi (oʻng tugma → «Open»), Windows
SmartScreen ogohlantirishi mumkin. Fayllarni `SHA256SUMS` boʻyicha tekshiring.

## Tez boshlash

```sh
1C_Studio                                   # oyna; boʻlim, mavzu va til — oxirgi marta qanday boʻlsa
1C_Studio baza/1Cv8.1CD                     # shu fayl bilan darhol «Bazani oʻqish»
1C_Studio_cli base list                     # ibases.v8i dagi bazalar va har birining platformasi
1C_Studio_cli convert cf2xml config.cf xml/ # platformasiz konvertor
1C_Studio_cli convert xml2epf PAPKA x.epf
1C_Studio_cli check PAPKA_YOKI_FAYL.bsl      # Java siz BSL tekshiruvi
1C_Studio_cli read tables baza.1CD --names
1C_Studio_cli mcp                           # AI agentlar uchun MCP server (stdio)
```

Oyna ham barcha buyruqlarni bajaradi: `1C_Studio <buyruq> …` = `1C_Studio_cli <buyruq> …`.

## Hujjatlar

[docs/uz](docs/uz/index.md): [qoʻllanma](docs/uz/guide.md), [muharrir](docs/uz/editor.md),
[qaysi tizim uchun qaysi fayl](docs/uz/platforms.md), [tezlik va xotira](docs/comparison.html),
[tuzilishi](docs/architecture.html), [oʻzgarishlar tarixi](CHANGELOG.md).

## Holati

Versiya 0.16. Har kuni haqiqiy 1C loyihalarida ishlatiladi; konvertor natijasi bir nechta konfiguratsiyada ibcmd va
1C:EDT bilan baytma-bayt solishtiriladi. 1C bazalariga aniq «Bazaga yuklash» buyrugʻisiz hech narsa yozilmaydi;
`ibases.v8i` faqat buyruq bilan oʻzgaradi (`.bak` bilan); releases.1c.ru paroli tizimning parollar omborida saqlanadi.

## Hissa qoʻshish

Muammo xabarlari va pull request lar mamnuniyat bilan qabul qilinadi: [CONTRIBUTING.md](CONTRIBUTING.md). Zaifliklar
haqida: [SECURITY.md](SECURITY.md).

## Litsenziya

[MIT](LICENSE); `crates/bsl-check` — LGPL-3.0-or-later; boshqa qismlar oʻz litsenziyalari ostida — [NOTICE.md](NOTICE.md).
1C va 1C:Enterprise — «1C» MChJ ning tovar belgilari; loyiha mustaqil va «1C» firmasi bilan bogʻliq emas.
