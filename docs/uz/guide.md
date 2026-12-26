# start | Nimadan boşlaş
1Studio bitta oynada 1C bazalarini işga tuşiriş, relizlarni yuklab oliş, manba kodini konvertatsiya qiliş, bazalarni 1C siz öqiş va kodni tekşirişni birlaştiradi. Fayllarni özgartiradigan har bir amal avval söraydi; bazalar faqat öqiş uçun oçiladi.
## Oyna
- Çapdagi menyu: 1Studio belgisini bossangiz, u faqat belgilargaça yiğiladi va qayta oçiladi. Holati eslab qolinadi.
- «Sozlamalar» menyuning pastida: barça bölimlarning sozlamalari, «Baza öqiş» kod muharriri ham şu yerda.
- Menyu pastidagi «Mavzu» tugmasi: katalog uslubi, qoronği yoki yoruğ köriniş, Minimal rejimi.
## Til
- Rus, ingliz va özbek tili (yangi lotin yozuvi: ö, ğ, ş, ç). «Sozlamalar» → «Til» bölimida almaştiriladi, tanlov saqlanadi.
## Buyruq satri
- `1studio <fayl>` .1CD, .cf, .cfe, .epf, .erf yoki manba kodi jildini «Baza öqiş» bölimida oçadi.
- `--section bases|releases|convert|reader|check|guide|settings` bölimni oçadi.
## AI agentlar uçun MCP
- `1studio-cli mcp` — butun dastur uçun bitta MCP server (stdio): bazalar va ularni işga tuşiriş, konfiguratsiya çiqarmalari (metamaʼlumotlar, modullar, formalar, kod böyiça qidiruv), BSL tekşiruvi, konvertor, .1CD bazalari va relizlar.
- Öqiş vositalari heç narsani özgartirmaydi. Yozadigan vositalar (`convert`, `onecd_save_cf`, `onecd_export_table`) faqat foydalanuvçi aytgan yangi absolyut yölga yozadi va heç narsani ustidan yozmaydi; .1CD faylining özi heç qaçon özgarmaydi.
- Relizlar keşdan va şu kompyuterdan öqiladi: saytdan qayta öqiş va yuklab oliş — `1studio-cli release` orqali, u yerda portalga kiriş kerak.

# bases | Bazalar
Axborot bazalari röyxati, 1C işga tuşirgiçidagi kabi: ayni ibases.v8i fayli, ayni guruhlar va işga tuşiriş parametrlari.
## Işga tuşiriş
- «1C:Korxona» — bazada körsatilgan mijoz (bazani ikki marta bosiş ham şu).
- «Yupqa mijoz» — doim 1cv8c. Tanlangan platformada u bölmasa, xabar çiqadi; uning örniga qalin mijoz işga tuşirilmaydi.
- «Konfigurator» — DESIGNER rejimi.
- «1C:EDT» — topilgan eng yangi 1C:EDT ni şu bazaning işçi sohasi bilan oçadi. Birinçi marta işçi sohani röyxatdan tanlang yoki jildini körsating; u eslab qolinadi, xoç belgisi bilan unutiş mumkin.
## Boşqa
- «Baza öqişda oçiş» — fayl bazasining jadvallari va kodi, 1C siz.
- «Yangi baza» mavjud bazani qöşadi yoki böş fayl bazasini yaratadi.
- «Röyxatdan olib taşlaş» baza fayllariga tegmaydi.

# releases | Yuklab oliş
releases.1c.ru dagi relizlar: platforma, 1C:EDT, konfiguratsiyalar. Katalog keşdan olinadi, saytga faqat tugma bosilganda murojaat qilinadi.
## Katalog daraxti
- Tur → oila → mahsulot → versiyalar. Mahsulotni bossangiz versiyalari oçiladi, versiyani bossangiz fayllari öngda körinadi.
- Qidiruv butun daraxtni oçadi; qidiruv yonidagi tugma uni yiğadi.
- Mahsulot ostidagi «Saytdan versiyalar» uning versiyalarini yangilaydi.
## Versiya fayllari
- Fayllarni belgilang va «Yuklab oliş» ni bosing: yuklaş uzilgan joyidan davom etadi (.part) va uni töxtatiş mumkin.
- Konfiguratsiyani «Şablonlarga örnatiş» mumkin — 1cv8.efd 1C şablonlari jildiga oçiladi.
- Saytga kiriş — «Kiriş» tugmasi; parol faqat «eslab qoliş» belgilansa saqlanadi.

# convert | Konvertatsiya
1C manba kodini bir körinişdan boşqasiga 1C siz va 1C:EDT siz ötkazadi (öz konverterimiz edtconv bilan).
## Yönalişni tanlaş
- Yuqorida «Nimadan»: format kartoçkalari (.cf, .cfe, .epf, .erf, XML eksport, EDT loyihasi).
- Pastda «Nimaga»: faqat konverter qila oladigan yönalişlar. Hali işlab çiqilayotganlari «tez orada» deb belgilangan.
- Yuqoridagi polosa tanlovni körsatadi: [nimadan] → [nimaga].
## Işga tuşiriş
- Manba fayl yoki jildni va natija jildini körsating, «Konvertatsiya qiliş» ni bosing. Iş fonda boradi, oyna qotib qolmaydi.

# reader | Baza öqiş
1C ni 1C siz, faqat öqiş uçun köriş: .1CD fayl bazalari, şuningdek .cf, .cfe, .epf, .erf, XML eksport (Configuration.xml) va 1C:EDT loyihasi.
## Nimani oçiş mumkin
- «Faylni oçiş…» — .1CD, .cf, .cfe, .epf, .erf. Konteynerlar avval XML ga oçiladi (foydalanuvçi keşiga), asl fayl özgarmaydi.
- «Jildni oçiş…» — XML eksport yoki EDT loyihasi. Manba kodida jadvallar yöq: darhol kod oçiladi.
## Konfiguratsiya kodi
- Daraxt konfiguratordagi kabi: barça obyektlar, jumladan rollar, quyi tizimlar, umumiy rekvizitlar, reglament vazifalari; har bir sinfning öz belgisi bor.
- Quyi tizim böyiça saralaş: daraxt ustidagi röyxat yoki daraxtdagi quyi tizimni bosiş. Quyi tizimga va uning ostidagilarga kirganlar körsatiladi.
- Modulni bossangiz u oçiladi va sohalari hamda metodlari körinadi; strelka ularni yiğadi. Daraxtda yiğilgan metod matnda ham yiğiladi. «Barça protsedura va funksiyalarni yiğiş» va «Hammasini oçiş» tugmalari matn ustida.
## Tekşiruv
- Kod öz qoidalarimiz bilan tekşiriladi (bsl-check, edtconv check dagi qoidalar), Java va taşqi BSL LS siz.
- AI agentlar uçun MCP server (`1studio-cli mcp`, `check_code` vositasi) ham şu tekşiruvni işlatadi; BSL LS (Java) faqat `bsl_ls: true` bilan, uning izohlari bizniklariga qöşiladi.
- «Magic», «Tekislaş» va tuzatişlardan keyin tekşiruv qayta işlaydi, izohlarning satr raqamlari yangilanadi.
- `//@strict-types` li modullarda tavsiflar tekşiriladi: parametrlar va qaytariladigan qiymat turi.

# editor | Muharrir
1C:EDT kabi işçi maydon: loyihalar papkasi, ular manba sifatida tahrirlanadi va bizning konverter bilan .cf, .cfe, .epf va .erf ga yiğiladi — 1C platformasi, ibcmd va Java kerak emas.
## Loyihalar
- Loyiha — işçi maydon papkasi: Konfigurator XML yuklamasi (konfiguratsiya, kengaytma, taşqi işlov yoki hisobot) yoki 1C:EDT loyihasi. `v8project.yaml` (source-set) papkalari ham loyiha bölib çiqadi.
- Işçi maydon odatda `~/1c-workspace`; boşqa papka — daraxt ustidagi papka tugmasi.
- «Fayldan loyiha yaratiş» (daraxt ustidagi tugma yoki «Baza öqiş»dagi «Loyiha yaratiş») .cf, .cfe, .epf yoki .erf ni işçi maydonning yangi papkasiga oçadi.
## Tahrirlaş
- Modulni bossangiz, u varaqda oçiladi. Ctrl+S — manbalarga yoziş (BOM va qator oxirlari saqlanadi), Ctrl+W — varaqni yopiş, Ctrl+Z / Ctrl+Y — bekor qiliş va qaytariş.
- Ctrl+F — qidiriş va almaştiriş (registrni hisobga olib yoki olmasdan), Ctrl+P — obyekt va modullar böyiça qidiriş.
- Siz yozayotganda modul tekşiriladi (bsl-check): izohlar pastda, ularning qatorlari tagiga çizilgan; izohni bossangiz — öşa qatorga. Öngda — modulning protsedura va funksiyalari.
## Takliflar va yordam
- Takliflar röyxati nuqtadan va ikki harfdan keyin özi oçiladi yoki Ctrl+Space bilan: modul özgaruvçilari va protseduralari, loyihaning umumiy modullari va ularning eksport metodlari, metamaʼlumot obyektlari (`Справочники.` — loyiha spravoçniklari, `Справочники.Товары.` — menejer metodlari), `= Новый Тип` özgaruvçisi uçun tur metodlari va xossalari, global kontekst va kalit sözlar. ↑↓ — tanlaş, Enter yoki Tab — qöyiş, Esc — yopiş. Platformaning inglizça nomlari ham topiladi (`StrTe` → `StrTemplate`).
- Obyekt rekvizitlari: loyiha obyekti qiymatidan keyin röyxatda uning rekvizitlari turlari bilan va jadval qismlari (avval ular, keyin platforma metodlari). Tur zanjir va özgaruvçilar orqali kuzatiladi: `Заказ = Документы.Заказ.СоздатьДокумент();` → `Заказ.` (rekvizitlar, `Товары`, `Записать`…), `Заказ.Контрагент.` (spravoçnik rekvizitlari), `Стр = Заказ.Товары.Добавить();` va `Для Каждого Стр Из Заказ.Товары Цикл` → `Стр.` (jadval qismi ustunlari). Forma modulida — `Объект.`, obyekt modulida — `ЭтотОбъект.` va nuqtasiz rekvizitlar. Rekvizitlar XML yuklamasidan va EDT dan (`.mdo`) öqiladi.
- Çaqiruv qavslari içida qator ustida parametrlar taklifi körinadi: hozir qaysi parametr va u nima.
- Söz ustida F1: öz protsedurasi — unga ötiş (umumiy modulda ham), platforma metodi yoki turi — yordam oynasi (sintaksis, parametrlar, tavsif).
- Yordam örnatilgan 1C platformasidan olinadi (eng yangi `shcntx_ru.hbk`); 1Studio bilan birga berilmaydi. Platforma bölmasa, takliflar faqat modul va loyihadan.
## «Baza öqiş»dagi kabi
- Öşa ranglar («Öquvçi», «Konfigurator», «Yorqin», «Öz» sxemalari), qavslar va çekinişlar kamalagi, böşliqlar nuqta va tabulyatsiya strelka bilan — hammasi «Sozlamalar»da yoqiladi (matn ustidagi slayderli tugma u yerga olib boradi).
- Qator raqamlari çapidagi strelkalar protsedura, funksiya, soha, şart va sikllarni yiğadi; qatordan keyingi «⋯ N» — neçta qator yaşirinligi, bossangiz oçiladi. Matn ustidagi tugmalar barça protseduralarni yiğadi va hammasini oçadi. Bloklar yiğilganda tahrir faqat körinib turganini özgartiradi: yaşirin blokni faqat uning qatorini butunlay belgilab öçiriş mumkin.
- «Tekislaş» (sehrli tayoqça) çekiniş va böşliqlarni sozlamalardagi qoidalar böyiça qöyadi; Ctrl+Z avvalgi holiga qaytaradi.
## Forma
- Forma moduli matni ustida «Modul» va «Forma» bor. «Forma» Form.xml elementlarini daraxt va forma eskizi qilib körsatadi, «Baza öqiş»dagi kabi.
- Tanlangan elementning sarlavhasi va körinişini özgartiriş mumkin. Daraxt ustidagi tugmalar uni qöşnilari orasida yuqoriga va pastga suradi, undan keyin yozuv yoki guruh qöşadi va uni içidagi hamma narsa bilan öçiradi; Ctrl+Z / Ctrl+Y — bekor qiliş va qaytariş.
- «＋ Maydon» — formada hali yöq forma va obyekt rekvizitlari: Bulevo bayroqçaga, qolgani kiritiş maydoniga aylanadi; maʼlumot yöli, kontekst menyusi va izoh özi qöyiladi. «＋ Tugma» — forma buyruği uçun tugma.
- Daraxt ostidagi «Rekvizitlar» röyxati: rekvizitni eskizga (körsatkiç ostidagi elementdan keyin turadi, u ajratib körsatiladi) yoki daraxt qatoriga sudrang; bosilsa — tanlangan elementdan keyin. Obyektning jadval qismi va formaning qiymatlar jadvali barça ustunlari bilan jadvalga aylanadi; mavjud jadval uçun yetişmagan ustunlar taklif qilinadi va ular uning içiga tuşadi (`ТоварыЦена`).
- EDT loyihalari formalari (`Form.form`) ham şunday tahrirlanadi: yozişda forma bizning konverter bilan Form.form ga qaytariladi; tahrirsiz fayl özgarmaydi.
- Tanlangan elementning «Xossalari» — uning turiga qarab (faqat köriş, kenglik, sarlavha joyi, guruhlaş…); «×» asl qiymatga qaytaradi.
- «Hodisalar»: elementniki va (heç narsa tanlanmaganda) formaniki. «kodga →» — protseduraga ötiş, «＋ yaratmoq» — formada hodisa va modul oxirida protsedura tayyorlamasi (&НаКлиенте yoki &НаСервере, hodisa parametrlari bilan).
- Forma «Buyruqlari»: «kodga →», buyruq uçun tugma, moduldagi protsedurasi bilan yangi buyruq.
- Ctrl+S modulni ham, formani ham (Form.xml yoki Form.form) yozadi; «Loyihani yiğiş» yangi forma bilan yiğadi.
## Sörov konstruktori
- Ctrl+Shift+Q (yoki matn ustidagi jadval tugmasi): kursor sörov matnida bölsa — öşa sörov oçiladi, böş qatorda — yangisi.
- Çapda — konfiguratsiya jadvallari (maʼlumotnomalar, hujjatlar va ularning jadval qismlari, registrlar va virtual jadvallari) maydon va turlari bilan; işlov uçun — iş maydonidagi konfiguratsiya jadvallari. Jadvalni ikki marta bosiş — sörovga, maydonni — maydon sörovga. Ikkinçi jadval unga havola qiluvçi maydon böyiça çap ulaniş bilan qöşiladi.
- Maydonlarga jami (Yiğindi, Soni…) va nom beriladi; «СГРУППИРОВАТЬ ПО» özi yiğiladi. Boğlanişlar, şartlar, tartib va matn — öz yorliqlarida; matn darhol özgaradi.
- «Modulga qöymoq» matnni eskisining örniga qöyadi («|» bilan), böş qatorda — butun körsatma bilan. Paket, ПОМЕСТИТЬ, ОБЪЕДИНИТЬ, ИТОГИ, ИМЕЮЩИЕ va içki sörovlarni konstruktor oçmaydi — ular matnda tahrirlanadi.
## Özgarişlar (git)
- Loyiha git repozitoriysida bölsa, sarlavhada «Özgarişlar N» bor: oxirgi qayddan beri özgargan fayllar (M — özgargan, A — yangi, D — öçirilgan), daraxtda loyiha yonida nuqta.
- Faylni bosiş — oxirgi qayd bilan soliştiriş: eski va yangi qator raqamlari, qöşilgani yaşil, öçirilgani qizil; modul qatorini yoki «modulga →» ni bosiş modulni öşa qatorda oçadi.
- Bayroqçalar — qaydga nima kiradi; «Qayd etmoq» tavsif bilan git add va git commit qiladi. «Faylni qaytarmoq» (tasdiq bilan) faylni oxirgi qayddagidek qiladi. Serverga yuborişni dastur qilmaydi.
## Yiğiş
- «Loyihani yiğiş» (Ctrl+B) avval loyihaning özgargan modullarini yozadi, keyin faylni `<işçi maydon>/build/<loyiha papkasi>` ga yiğadi.
- «Bazaga yuklaş…» — yiğilgan .cf yoki .cfe ni «Bazalar» röyxatidagi fayl bazasiga Konfiguratorsiz yuklaydi (platformaning ibcmd i). Oyna bazani, platformani va nima özgarişini aytadi: konfiguratsiya bazaning konfiguratsiyasini almaştiradi, kengaytma — öşa nomli kengaytmani (yöq bölsa qöşiladi); keyin maʼlumotlar bazasi yangilanadi. Odatda avval `1Cv8.1CD` nusxasi yonida olinadi (`1Cv8.1CD.<sana-vaqt>.bak`) — bu orqaga yöl. Baza 1C da yopiq bölişi kerak. Server bazalari Konfiguratorda yangilanadi; taşqi işlov yoki hisobot 1C da «Fayl → Oçiş» bilan oçiladi.

# check | Kodni tekşiriş
.bsl fayllar va butun loyihalarni edtconv check qoidalari bilan tekşiradi: xatolar va ogohlantirişlar, HTML hisobot.
## Qanday tekşiriladi
- Fayl, XML eksport jildi yoki EDT loyihasini körsating va «Tekşiriş» ni bosing. Tekşiruv vaqti oldindan baholanadi.
- Yuqorida uçta hisoblagiç: «Xatolar», «Ogohlantirişlar», «Uslub va maslahatlar»; hisoblagiç bosilsa faqat uning eslatmalari qoladi, yana bosilsa hammasi körinadi. Pastda bitta filtrning uçta yorliği:
  - «Qoidalar böyiça» (birinçi oçiladi): qoida, muhimlik, eslatmalar soni, uluşi va modullar soni; qoida bosilsa uning eslatmalari; «JSON ga çiqariş» jadvalni faylga saqlaydi;
  - «Modullar böyiça»: har bir modul va uning xatolari, ogohlantirişlari, uslubi; bosilsa modul eslatmalari;
  - «Eslatmalar»: fayl, qoida va matn böyiça qidiruv, qoida tanlaş, quyi tizim tanlaş (quyi tizimlari bor yuklama yoki EDT loyihasi uçun; quyi tizim içidagi quyi tizimlarni ham öz içiga oladi), modullar böyiça guruhlangan eslatmalar 200 talik sahifalarda (pastda öngda 100 yoki 500). Yoqilgan filtrlar röyxat ustida körinadi; «×» bittasini, «Hammasini tozalaş» hammasini olib taşlaydi.
- Eslatma bosilsa öngda modul uning qatorida oçiladi; F8 — keyingi eslatma, Shift+F8 — oldingisi; «Muharrirda oçiş» faylni tizim muharririda oçadi. Hisobot oyna oqimidan taşqarida öqiladi va filtrlanadi: katta konfiguratsiyaning 387 000 eslatmasi oynani sekinlaştirmaydi.
## Qoidalar
- Öz qoidalaringiz loyihaning .edtconv/rules jildida (JSON) turadi va avtomatik olinadi.
- Qatʼiy turlaş (`//@strict-types`): ifoda turlari EDT dagi kabi çiqariladi — platforma turlari va funksiyalari (ruscha va inglizça nomlar), konfiguratsiya obyektlari, forma modullari (rekvizitlar, `ЭтаФорма`, `Элементы`, `ЭтаФорма.` siz forma xossalari), sörov ustunlari turlari bilan (paketning vaqtinçalik jadvallari va `ОБЪЕДИНИТЬ`, metodda satr özgaruvçilaridan yiğilgan sörov matni); nomaʼlum turlar tekşirilmaydi. Batafsil: [strict-types.md](../strict-types.md) (rusça).

# settings | Sozlamalar
Ilovaning barça sozlamalari bir joyda; özgarişlar darhol qöllanadi va saqlanadi.
## Sozlamalar bölimlari
- «Til» — rus, ingliz, özbek.
- «Bezak» — mavzu, qoronği yoki yoruğ köriniş.
- «1C ni işga tuşiriş» — foydalanuvçi, 1C oynasi rejimi, Linux da 1C ning qoronği mavzusi.
- «Bazalar va platformalar» — bazalar röyxati fayli va platforma jildlari.
- «Kod muharriri («Baza öqiş»)» — şrift, satr uzunligi, avtomatik tekşiruv.
- «Relizlar», «Köçma rejim», «Dastur haqida».
## Fayllar qayerda saqlanadi
- 1Studio ning barça sozlamalari va maʼlumotlari bitta jildda: Linux `~/.config/1studio`, Windows `%APPDATA%\1studio`, macOS `~/Library/Application Support/1studio`.
- Köçma rejimda — dastur yonidagi `data/1studio` jildi; rejimni `1studio.portable` fayli yoki `data` jildi yoqadi.
- Içida: `settings.json` — oyna; `reader/` — «Baza öqiş»; `data/releases/` — relizlar (kiriş, katalog, yuklanganlar); `data/convert/` — konvertatsiya tezliklari; `cache/` — keş, öçirilsa qayta yaratiladi.
- Birinçi işga tuşirişda oldingi dasturlarning fayllari (`1C_Loader`, `1C_Launcher`, `1C_Reader`, `1C_Converter`, `1C_Studio`) bu jildga bir marta nusxalanadi; eski fayllar özgarmaydi va öçirilmaydi.
