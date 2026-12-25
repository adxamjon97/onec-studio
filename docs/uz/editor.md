# 1C Studio «Muharrir» boʻlimi — qoʻllanma

[English](../en/editor.md) · [Русский](../ru/editor.md) · Oʻzbekcha

«Muharrir» boʻlimi 1C manba fayllari bilan ishlaydi — XML chiqarmasi (Konfigurator, ibcmd, `edtconv cf2xml`) yoki
1C:EDT loyihasi — Konfigurator va EDT siz: modul va formalarni tahrirlash, yangi obyektlar, soʻrovlar, git, hamda
`.cf`/`.cfe`/`.epf` ni bizning konvertor bilan yigʻish. Qoʻllanma 0.16 versiyasi boʻyicha. Rasmlar — virtual ekrandagi
oyna, namunaviy loyihalarda.

## 1. Loyihalar va modullar

Chapda — ish maydonidagi loyihalar (daraxt ustidagi tugmalar: papkani ochish, EDT ish maydoni, yangilash) va qidiruvli
obyektlar daraxti (Ctrl+P). Modul alohida varaqda ochiladi; oʻngda — loyiha haqida maʼlumot, yigʻish (Ctrl+B,
«Loyihani yigʻish») va modul tuzilmasi. Pastda — «Muammolar»: har bir oʻzgarishda BSL tekshiruvi.

![Obyekt moduli](../img/editor/02-module.png)

## 2. Avtomatik toʻldirish

Nuqta va ikki harfdan keyin (yoki Ctrl+Space) oʻzi chiqadi: modulning protsedura va oʻzgaruvchilari, loyihaning umumiy
modullari va ularning eksport metodlari, metamaʼlumot obyektlari, platforma metodlari. Chaqiruv ichida — parametrlar
boʻyicha maslahat, F1 — maʼlumotnoma maqolasi. Maʼlumotnoma oʻrnatilgan 1C platformasidan olinadi (`shcntx_ru.hbk`);
1C Studio uni oʻzi bilan olib kelmaydi.

![Avtomatik toʻldirish](../img/editor/12-complete.png)
![Chaqiruv parametrlari](../img/editor/13-params.png)

Maslahatlar obyekt rekvizitlarini biladi: tur zanjir boʻyicha kuzatiladi (`Документы.X.СоздатьДокумент()`, `.Ссылка`,
havola-rekvizit, `.ТЧ.Добавить()`), oʻzgaruvchilar va `Для Каждого … Из` orqali ham; forma modulida — `Объект.`,
obyekt modulida — `ЭтотОбъект.`.

![Hujjat rekvizitlari maslahatda](../img/editor/28-attrs-document.png)

## 3. Formalar

Forma modulidagi «Forma» varagʻi: elementlar daraxti, forma eskizi va tanlangan elementning turi boʻyicha xossalari.
«＋ Maydon» — forma va obyekt rekvizitlaridan (Mantiqiy tur — belgilash katagi), «＋ Tugma» — buyruq uchun; «Hodisalar»
varagʻida — «＋ yaratish» (formadagi hodisa va modulda direktiva va parametrlari bilan protsedura tayyorlamasi).

![Forma elementi xossalari](../img/editor/16-form-props.png)

Rekvizitlarni daraxt ostidagi roʻyxatdan eskizga yoki daraxtga sudrab tashlash mumkin; jadval qismi barcha ustunlari
bilan jadval boʻlib tushadi. EDT loyihalarining formalari (`Form.form`) ham xuddi shunday tahrirlanadi va qaytib
yoziladi; tahrir boʻlmasa, fayl oʻzgarmaydi.

![Rekvizitni sudrab tashlash](../img/editor/30-form-drag.png)
![EDT loyihasi formasi](../img/editor/32-edt-form.png)

## 4. Oʻzgarishlar — git

«Oʻzgarishlar» tugmasi (loyiha gitda boʻlsa): oʻzgargan fayllar, oxirgi fiksatsiya bilan solishtirish (qatorga bosish —
modulning oʻsha qatoriga), belgilangan fayllarni fiksatsiya qilish, tasdiq bilan «Faylni qaytarish», oxirgi
fiksatsiyalar. Dastur hech qachon push qilmaydi.

![Oʻzgarishlar](../img/editor/19-git-diff.png)

## 5. Soʻrov konstruktori

Ctrl+Shift+Q yoki matn ustidagi tugma. Konfiguratsiya jadvallari maydon va turlari bilan (registrlarning virtual
jadvallari ham); ikki marta bosish — jadval yoki maydon soʻrovga qoʻshiladi; ikkinchi jadval havola maydoni boʻyicha
oʻzi bogʻlanadi. «Bogʻlanishlar», «Shartlar», «Tartib», «Matn» varaqlari; «Modulga qoʻyish» eski matn oʻrniga yoki
butun koʻrsatma sifatida. Konstruktor koʻrsata olmaydigan soʻrov (paket, ОБЪЕДИНИТЬ, ИТОГИ…) tushuntirish bilan
oʻzgarishsiz qoladi.

![Soʻrov konstruktori](../img/editor/22-query-builder.png)

## 6. Yangi obyektlar va oʻzlashtirish

Daraxt ustidagi «＋» tugmasi (Ctrl+Shift+N). «Yaratish» — 9 tur (umumiy modul, konstanta, maʼlumotnoma, hujjat,
sanoq, hisobot, ishlov berish, maʼlumot va jamgʻarish registrlari); nom tekshiriladi, sinonim nomdan yasaladi.
Kengaytmada — «Konfiguratsiyadan oʻzlashtirish»: nom va tur boʻyicha qidiruv, oʻzlashtirilganlari kulrang. Buyruqlar
qatoridan ham xuddi shunday: `edtconv object list|new|adopt <loyiha> [Tur] [Nom]`.

![Yangi obyekt](../img/editor/33-new-object.png)
![Oʻzlashtirish](../img/editor/35-adopt.png)

## 7. Yigʻish va bazaga yuklash

«Loyihani yigʻish» (Ctrl+B) `.cf`, `.cfe` yoki `.epf` ni bizning konvertor bilan yozadi — platforma va Java kerak emas.
«Bazaga yuklash…» yigʻilgan faylni «Bazalar» roʻyxatidagi fayl bazasiga oʻrnatilgan platformaning ibcmd orqali qoʻyadi
(`config load` + `config apply`): tasdiq oynasi fayl, baza, platforma va nima oʻzgarishini aytadi, oldindan
`1Cv8.1CD` nusxasini yoniga oladi. Server bazalari taklif qilinmaydi.

## 8. Buyruqlar qatori

«Muharrir» fayllar bilan qiladigan hamma ish `edtconv` da ham bor — skriptlar va CI uchun: `cf2xml`, `xml2cf`,
`xml2cfe`, `xml2epf`, `xml2edt`, `edt2xml`, `edt2cf`, `edt2cfe`, `object`, `check`. ibcmd va 1C:EDT bilan tezlik va
xotira solishtiruvi — [comparison.html](../comparison.html).
