# 1Studio «Muharrir» bölimi — qöllanma

[English](../en/editor.md) · [Русский](../ru/editor.md) · Özbekça

«Muharrir» bölimi 1C manba fayllari bilan işlaydi — XML çiqarmasi (Konfigurator, ibcmd, `edtconv cf2xml`) yoki
1C:EDT loyihasi — Konfigurator va EDT siz: modul va formalarni tahrirlaş, yangi obyektlar, sörovlar, git, hamda
`.cf`/`.cfe`/`.epf` ni bizning konvertor bilan yiğiş. Qöllanma 0.16 versiyasi böyiça. Rasmlar — virtual ekrandagi
oyna, namunaviy loyihalarda.

## 1. Loyihalar va modullar

Çapda — iş maydonidagi loyihalar (daraxt ustidagi tugmalar: papkani oçiş, EDT iş maydoni, yangilaş) va qidiruvli
obyektlar daraxti (Ctrl+P). Modul alohida varaqda oçiladi; öngda — loyiha haqida maʼlumot, yiğiş (Ctrl+B,
«Loyihani yiğiş») va modul tuzilmasi. Pastda — «Muammolar»: har bir özgarişda BSL tekşiruvi.

![Obyekt moduli](../img/editor/02-module.png)

## 2. Avtomatik töldiriş

Nuqta va ikki harfdan keyin (yoki Ctrl+Space) özi çiqadi: modulning protsedura va özgaruvçilari, loyihaning umumiy
modullari va ularning eksport metodlari, metamaʼlumot obyektlari, platforma metodlari. Çaqiruv içida — parametrlar
böyiça maslahat, F1 — maʼlumotnoma maqolasi. Maʼlumotnoma örnatilgan 1C platformasidan olinadi (`shcntx_ru.hbk`);
1Studio uni özi bilan olib kelmaydi.

![Avtomatik töldiriş](../img/editor/12-complete.png)
![Çaqiruv parametrlari](../img/editor/13-params.png)

Maslahatlar obyekt rekvizitlarini biladi: tur zanjir böyiça kuzatiladi (`Документы.X.СоздатьДокумент()`, `.Ссылка`,
havola-rekvizit, `.ТЧ.Добавить()`), özgaruvçilar va `Для Каждого … Из` orqali ham; forma modulida — `Объект.`,
obyekt modulida — `ЭтотОбъект.`.

![Hujjat rekvizitlari maslahatda](../img/editor/28-attrs-document.png)

## 3. Formalar

Forma modulidagi «Forma» varaği: elementlar daraxti, forma eskizi va tanlangan elementning turi böyiça xossalari.
«＋ Maydon» — forma va obyekt rekvizitlaridan (Mantiqiy tur — belgilaş katagi), «＋ Tugma» — buyruq uçun; «Hodisalar»
varağida — «＋ yaratmoq» (formadagi hodisa va modulda direktiva va parametrlari bilan protsedura tayyorlamasi).

![Forma elementi xossalari](../img/editor/16-form-props.png)

Rekvizitlarni daraxt ostidagi röyxatdan eskizga yoki daraxtga sudrab taşlaş mumkin; jadval qismi barça ustunlari
bilan jadval bölib tuşadi. EDT loyihalarining formalari (`Form.form`) ham xuddi şunday tahrirlanadi va qaytib
yoziladi; tahrir bölmasa, fayl özgarmaydi.

![Rekvizitni sudrab taşlaş](../img/editor/30-form-drag.png)
![EDT loyihasi formasi](../img/editor/32-edt-form.png)

## 4. Özgarişlar — git

«Özgarişlar» tugmasi (loyiha gitda bölsa): özgargan fayllar, oxirgi fiksatsiya bilan soliştiriş (qatorga bosiş —
modulning öşa qatoriga), belgilangan fayllarni fiksatsiya qiliş, tasdiq bilan «Faylni qaytarmoq», oxirgi
fiksatsiyalar. Dastur heç qaçon push qilmaydi.

![Özgarişlar](../img/editor/19-git-diff.png)

## 5. Sörov konstruktori

Ctrl+Shift+Q yoki matn ustidagi tugma. Konfiguratsiya jadvallari maydon va turlari bilan (registrlarning virtual
jadvallari ham); ikki marta bosiş — jadval yoki maydon sörovga qöşiladi; ikkinçi jadval havola maydoni böyiça
özi boğlanadi. «Boğlanişlar», «Şartlar», «Tartib», «Matn» varaqlari; «Modulga qöymoq» eski matn örniga yoki
butun körsatma sifatida. Konstruktor körsata olmaydigan sörov (paket, ОБЪЕДИНИТЬ, ИТОГИ…) tuşuntiriş bilan
özgarişsiz qoladi.

![Sörov konstruktori](../img/editor/22-query-builder.png)

## 6. Yangi obyektlar va özlaştiriş

Daraxt ustidagi «＋» tugmasi (Ctrl+Shift+N). «Yaratiş» — 9 tur (umumiy modul, konstanta, maʼlumotnoma, hujjat,
sanoq, hisobot, işlov beriş, maʼlumot va jamğariş registrlari); nom tekşiriladi, sinonim nomdan yasaladi.
Kengaytmada — «Konfiguratsiyadan özlaştiriş»: nom va tur böyiça qidiruv, özlaştirilganlari kulrang. Buyruqlar
qatoridan ham xuddi şunday: `edtconv object list|new|adopt <loyiha> [Tur] [Nom]`.

![Yangi obyekt](../img/editor/33-new-object.png)
![Özlaştiriş](../img/editor/35-adopt.png)

## 7. Yiğiş va bazaga yuklaş

«Loyihani yiğiş» (Ctrl+B) `.cf`, `.cfe` yoki `.epf` ni bizning konvertor bilan yozadi — platforma va Java kerak emas.
«Bazaga yuklaş…» yiğilgan faylni «Bazalar» röyxatidagi fayl bazasiga örnatilgan platformaning ibcmd orqali qöyadi
(`config load` + `config apply`): tasdiq oynasi fayl, baza, platforma va nima özgarişini aytadi, oldindan
`1Cv8.1CD` nusxasini yoniga oladi. Server bazalari taklif qilinmaydi.

## 8. Buyruqlar qatori

«Muharrir» fayllar bilan qiladigan hamma iş `edtconv` da ham bor — skriptlar va CI uçun: `cf2xml`, `xml2cf`,
`xml2cfe`, `xml2epf`, `xml2edt`, `edt2xml`, `edt2cf`, `edt2cfe`, `object`, `check`. ibcmd va 1C:EDT bilan tezlik va
xotira soliştiruvi — [comparison.html](../comparison.html).
