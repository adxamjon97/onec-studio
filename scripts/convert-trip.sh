#!/usr/bin/env bash
# Обратный путь конвертера на своих образцах: bin → XML → EDT → XML и XML → bin → XML, сравнение деревьев
# (BOM, CRLF и пробелы в конце строк не считаются). Образцы — локальный список, в git не входит (там бывают чужие
# конфигурации): строки «имя|путь к .cf/.cfe/.epf/.erf».
#
#   scripts/convert-trip.sh <список> <рабочая папка> [edtconv]
#
# Итог — таблица: образец, шаг, код выхода, файлов отличается (ConfigDumpInfo.xml EDT не хранит и не должен);
# подробности — <папка>/<образец>/*.diff.
set -u
LIST=$1; W=$2; E=${3:-edtconv}
mkdir -p "$W"
norm() { find "$1" -type f | sort | while read -r f; do printf '%s\n' "${f#$1/}"; done; }
cmp_tree() { # a b → число отличающихся файлов, подробности в $3
  local a=$1 b=$2 out=$3 n=0
  : > "$out"
  while read -r rel; do
    if [ ! -f "$b/$rel" ]; then echo "ONLY-A $rel" >> "$out"; n=$((n+1)); continue; fi
    if ! diff -q <(sed 's/^\xEF\xBB\xBF//; s/\r$//; s/[ \t]*$//' "$a/$rel") <(sed 's/^\xEF\xBB\xBF//; s/\r$//; s/[ \t]*$//' "$b/$rel") >/dev/null; then
      echo "DIFF $rel" >> "$out"; diff <(sed 's/^\xEF\xBB\xBF//; s/\r$//; s/[ \t]*$//' "$a/$rel") <(sed 's/^\xEF\xBB\xBF//; s/\r$//; s/[ \t]*$//' "$b/$rel") | head -20 >> "$out"; n=$((n+1))
    fi
  done < <(norm "$a")
  while read -r rel; do [ -f "$a/$rel" ] || { echo "ONLY-B $rel" >> "$out"; n=$((n+1)); }; done < <(norm "$b")
  echo $n
}
printf 'образец\tшаг\tкод\tотличий\n'
while IFS='|' read -r n f; do
  [ -z "$n" ] || [ "${n#\#}" != "$n" ] && continue
  [ -f "$f" ] || { printf '%s\tнет файла\t-\t-\n' "$n"; continue; }
  ext=${f##*.}; d=$W/$n; rm -rf "$d"; mkdir -p "$d"
  "$E" ${ext}2xml "$f" "$d/xml" > "$d/unpack.log" 2>&1; printf '%s\t%s\t%s\t\n' "$n" "${ext}2xml" $?
  "$E" xml2edt "$d/xml" "$d/edt" > "$d/xml2edt.log" 2>&1; printf '%s\t%s\t%s\t\n' "$n" xml2edt $?
  "$E" edt2xml "$d/edt" "$d/xml2" > "$d/edt2xml.log" 2>&1; rc=$?
  printf '%s\t%s\t%s\t%s\n' "$n" "xml→edt→xml" $rc "$(cmp_tree "$d/xml" "$d/xml2" "$d/edt-trip.diff")"
  # the same without .xml-keep: what the rules alone give back
  "$E" xml2edt "$d/xml" "$d/edt-nk" --no-keep > "$d/xml2edt-nk.log" 2>&1
  "$E" edt2xml "$d/edt-nk" "$d/xml2-nk" > "$d/edt2xml-nk.log" 2>&1; rc=$?
  printf '%s\t%s\t%s\t%s\n' "$n" "без .xml-keep" $rc "$(cmp_tree "$d/xml" "$d/xml2-nk" "$d/edt-trip-nk.diff")"
  "$E" xml2${ext} "$d/xml" "$d/pack.$ext" > "$d/pack.log" 2>&1; rc=$?
  if [ $rc -le 3 ] && [ -f "$d/pack.$ext" ]; then
    "$E" ${ext}2xml "$d/pack.$ext" "$d/xml3" > "$d/reunpack.log" 2>&1
    printf '%s\t%s\t%s\t%s\n' "$n" "xml→bin→xml" $rc "$(cmp_tree "$d/xml" "$d/xml3" "$d/bin-trip.diff")"
  else
    printf '%s\t%s\t%s\t-\n' "$n" "xml→bin" $rc
  fi
done < "$LIST"
