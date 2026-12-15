# start | Nimadan boşlaş
1C Studio bitta oynada 1C bazalarini işga tuşiriş, relizlarni yuklab oliş, manba kodini konvertatsiya qiliş, bazalarni 1C siz öqiş va kodni tekşirişni birlaştiradi. Fayllarni özgartiradigan har bir amal avval söraydi; bazalar faqat öqiş uçun oçiladi.
## Oyna
- Çapdagi menyu: 1C Studio belgisini bossangiz, u faqat belgilargaça yiğiladi va qayta oçiladi. Holati eslab qolinadi.
- «Sozlamalar» menyuning pastida: barça bölimlarning sozlamalari, «Bazani öqiş» kod muharriri ham şu yerda.
- Menyu pastidagi «Mavzu» tugmasi: katalog uslubi, qoronği yoki yoruğ köriniş, Minimal rejimi.
## Til
- Rus, ingliz va özbek tili (yangi lotin yozuvi: ö, ğ, ş, ç). «Sozlamalar» → «Til» bölimida almaştiriladi, tanlov saqlanadi.
## Buyruq satri
- `1C_Studio <fayl>` .1CD, .cf, .cfe, .epf, .erf yoki manba kodi jildini «Bazani öqiş» bölimida oçadi.
- `--section bases|releases|convert|reader|check|guide|settings` bölimni oçadi.

# bases | Bazalar
Axborot bazalari röyxati, 1C işga tuşirgiçidagi kabi: ayni ibases.v8i fayli, ayni guruhlar va işga tuşiriş parametrlari.
## Işga tuşiriş
- «1C:Korxona» — bazada körsatilgan mijoz (bazani ikki marta bosiş ham şu).
- «Yupqa mijoz» — doim 1cv8c. Tanlangan platformada u bölmasa, xabar çiqadi; uning örniga qalin mijoz işga tuşirilmaydi.
- «Konfigurator» — DESIGNER rejimi.
- «1C:EDT» — topilgan eng yangi 1C:EDT ni şu bazaning işçi sohasi bilan oçadi. Birinçi marta işçi sohani röyxatdan tanlang yoki jildini körsating; u eslab qolinadi, xoç belgisi bilan unutiş mumkin.
## Boşqa
- «Bazani öqişda oçiş» — fayl bazasining jadvallari va kodi, 1C siz.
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

# reader | Bazani öqiş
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
- «Magic», «Tekislaş» va tuzatişlardan keyin tekşiruv qayta işlaydi, izohlarning satr raqamlari yangilanadi.
- `//@strict-types` li modullarda tavsiflar tekşiriladi: parametrlar va qaytariladigan qiymat turi.

# check | Kodni tekşiriş
.bsl fayllar va butun loyihalarni edtconv check qoidalari bilan tekşiradi: xatolar va ogohlantirişlar, HTML hisobot.
## Qanday tekşiriladi
- Fayl, XML eksport jildi yoki EDT loyihasini körsating va «Tekşiriş» ni bosing. Tekşiruv vaqti oldindan baholanadi.
- Izohlar qoidalar böyiça guruhlanadi; bosilsa fayl kerakli satrda oçiladi.
## Qoidalar
- Öz qoidalaringiz loyihaning .edtconv/rules jildida (JSON) turadi va avtomatik olinadi.
- Qatʼiy turlaş (`//@strict-types`): metod tavsiflari va parametr turlari tekşiriladi; EDT dagi kabi ifoda turlarini çiqariş hozirça yöq.

# settings | Sozlamalar
Ilovaning barça sozlamalari bir joyda; özgarişlar darhol qöllanadi va saqlanadi.
## Sozlamalar bölimlari
- «Til» — rus, ingliz, özbek.
- «Bezak» — mavzu, qoronği yoki yoruğ köriniş.
- «1C ni işga tuşiriş» — foydalanuvçi, 1C oynasi rejimi, Linux da 1C uçun içki kutubxonalar.
- «Bazalar va platformalar» — bazalar röyxati fayli va platforma jildlari.
- «Kod muharriri («Bazani öqiş»)» — şrift, satr uzunligi, avtomatik tekşiruv.
- «Relizlar», «Köçma rejim», «Dastur haqida».
