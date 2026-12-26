#!/usr/bin/env bash
# Synthetic data for scripts/frames-test.sh: nothing of a real computer, only neutral made-up names.
#
#   scripts/frames/gen.sh <folder>      # makes <folder>/ibases.v8i, <folder>/loader/*.json, <folder>/ws/Big/Module.bsl
#   BASES=150 PRODUCTS=600 VERSIONS=300 PROCS=400 — the sizes
#
# Paths inside the files are those of the container (/data/...), where the folder is mounted.
set -euo pipefail
D=$1
BASES=${BASES:-150} PRODUCTS=${PRODUCTS:-600} VERSIONS=${VERSIONS:-300} PROCS=${PROCS:-400}
mkdir -p "$D/loader" "$D/ws/Big"

# the list of bases: file bases (every third folder exists), server and web bases, in 12 folders
{
  printf '\xef\xbb\xbf'
  for i in $(seq 1 "$BASES"); do
    g=$(( i % 12 ))
    printf '[База %03d]\r\n' "$i"
    case $(( i % 5 )) in
      0) printf 'Connect=Srvr="srv%02d";Ref="base_%03d";\r\n' "$g" "$i" ;;
      1) printf 'Connect=ws="http://web%02d.test/base_%03d";\r\n' "$g" "$i" ;;
      *) printf 'Connect=File="/data/bases/b%03d";\r\n' "$i" ;;
    esac
    printf 'ID=00000000-0000-0000-0000-%012d\r\n' "$i"
    printf 'OrderInList=%d\r\nFolder=%s\r\nOrderInTree=%d\r\nExternal=0\r\nClientConnectionSpeed=Normal\r\nApp=Auto\r\nWA=1\r\nVersion=%s\r\nDefaultApp=ThinClient\r\n' \
      "$i" "$([ $g = 0 ] && echo / || printf '/Группа %02d' "$g")" "$i" "$([ $((i % 2)) = 0 ] && echo 8.5 || echo 8.3)"
  done
} > "$D/ibases.v8i"
mkdir -p "$D/bases"
for i in $(seq 1 3 "$BASES"); do mkdir -p "$D/bases/b$(printf %03d "$i")"; done

# the cache of the release catalog: PRODUCTS products in 60 families, VERSIONS versions of the first one
{
  printf '{"updated":"01.01.2026 10:00","products":['
  for i in $(seq 1 "$PRODUCTS"); do
    f=$(( i % 60 )) r=$(( i % 4 + 1 ))
    case $(( i % 10 )) in
      0) kind=platform name="Технологическая платформа $f.$r" ;;
      1) kind=other name="Пакет Обновлений$f набор $i" ;;
      *) kind=config name="Пример Учёт$f, редакция $r.$i" ;;
    esac
    [ "$i" -gt 1 ] && printf ','
    printf '{"nick":"Product%04d","name":"%s","latest":"%d.%d.%d.%d","date":"01.01.2026","kind":"%s"}' "$i" "$name" "$r" 0 "$i" 1 "$kind"
  done
  printf '],"releases":{"Product0002":{"updated":"01.01.2026 10:00","items":['
  for v in $(seq 1 "$VERSIONS"); do
    [ "$v" -gt 1 ] && printf ','
    printf '{"version":"3.0.%d.%d","date":"%02d.%02d.2025","note":"8.3.24"}' $(( v / 10 )) $(( v % 10 )) $(( v % 28 + 1 )) $(( v % 12 + 1 ))
  done
  printf ']}},"files":{}}\n'
} > "$D/loader/catalog.json"
printf '{"login":"","download_dir":"/data/downloads","standard_roots":false}\n' > "$D/loader/settings.json"
printf '[]\n' > "$D/loader/downloads.json"

# a big module that «Magic» has work in: tabs, extra spaces, keywords in other case
{
  printf '#Область ПрограммныйИнтерфейс\n\n'
  for p in $(seq 1 "$PROCS"); do
    cat <<BSL
// Расчёт номер $p
Функция Расчет$p(Документ, Коэффициент = 1) Экспорт
Итог = 0;
    если Документ = Неопределено тогда
  Возврат 0;
    конецесли;
	Для Каждого Строка Из Документ.Товары Цикл
		Итог=Итог+Строка.Сумма*Коэффициент;
	  Если Строка.Количество > 10 Тогда
	Итог = Итог - 1 ;
	  КонецЕсли;
	КонецЦикла;
	Запрос = Новый Запрос("ВЫБРАТЬ Т.Ссылка ИЗ Справочник.Товары КАК Т ГДЕ Т.Код = &Код");
	Запрос.УстановитьПараметр("Код",$p);
	Возврат Итог;
КонецФункции

BSL
  done
  printf '#КонецОбласти\n'
} > "$D/ws/Big/Module.bsl"
echo "gen: $BASES баз, $PRODUCTS продуктов, $VERSIONS версий, $(wc -l < "$D/ws/Big/Module.bsl") строк модуля -> $D"
