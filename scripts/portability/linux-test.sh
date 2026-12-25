#!/usr/bin/env bash
# 1C_Studio smoke test in clean Linux containers (no 1C, no owner's home): CLI conversions, BSL check,
# the window in Xvfb with a screenshot. Results: reports/1C_Studio/portability/<image>/ + summary.md.
#
#   scripts/portability/linux-test.sh [image …]     # default: ubuntu:22.04 ubuntu:24.04 debian:12 fedora:41
#   DEMO=<xml dump> SMALL=<xml dump>                   # samples (default: tmp/st25)
set -uo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
CC=$(cd "$ROOT/../.." && pwd)
OUT=$CC/reports/1C_Studio/portability
DEMO=${DEMO:-$CC/tmp/st25/demo8/a}
SMALL=${SMALL:-$CC/tmp/st25/s22-small/a}
E=${ENGINE:-podman}
IMAGES=("$@"); [ ${#IMAGES[@]} = 0 ] && M=public.ecr.aws/docker/library; IMAGES=($M/ubuntu:22.04 $M/ubuntu:24.04 $M/debian:12 $M/fedora:41)
mkdir -p "$OUT"
inner='
set -u
case "$(. /etc/os-release; echo $ID)" in
  ubuntu|debian) export DEBIAN_FRONTEND=noninteractive
    apt-get update -qq >/dev/null && apt-get install -y -qq xvfb x11-apps imagemagick libgl1 libegl1 libxkbcommon-x11-0 libxcursor1 libxrandr2 libxi6 fontconfig fonts-dejavu-core >/dev/null 2>&1 ;;
  fedora) dnf install -y -q xorg-x11-server-Xvfb xwd ImageMagick mesa-libGL mesa-libEGL mesa-dri-drivers libxkbcommon-x11 libXcursor libXrandr libXi fontconfig dejavu-sans-fonts >/dev/null 2>&1 ;;
esac
. /etc/os-release; echo "$PRETTY_NAME" > /out/os.txt; ldd --version | head -1 >> /out/os.txt
R=/out/results.tsv; : > $R
step() { n=$1; shift; s=$(date +%s%N); "$@" > /out/$n.log 2>&1; c=$?; echo -e "$n\t$c\t$(( ($(date +%s%N)-s)/1000000 ))" >> $R; }
C=/dist/1C_Studio_cli-linux-x86_64
step version $C --version
step xml2cf-small $C convert xml2cf /samples/small /tmp/s.cf
step cf2xml-small $C convert cf2xml /tmp/s.cf /tmp/s-back
step xml2cf-demo $C convert xml2cf /samples/demo /tmp/d.cf
step cf2xml-demo $C convert cf2xml /tmp/d.cf /tmp/d-back
step xml2edt-demo $C convert xml2edt /samples/demo /tmp/d-edt
step edt2cf-demo $C convert edt2cf /tmp/d-edt /tmp/de.cf
step check-demo $C check /samples/demo
n=$(cd /samples/demo && find . -type f ! -name ConfigDumpInfo.xml | wc -l)
if [ -d /tmp/d-back ]; then
  d=$(diff -rq --strip-trailing-cr /samples/demo /tmp/d-back 2>/dev/null | grep -vc ConfigDumpInfo)
  echo "demo round trip: files=$n differ=$d" > /out/roundtrip.txt
else echo "demo round trip: не выполнено" > /out/roundtrip.txt; fi
export DISPLAY=:77 LIBGL_ALWAYS_SOFTWARE=1 STUDIO_CONFIG=/tmp/cfg HOME=/tmp/home XDG_RUNTIME_DIR=/tmp
mkdir -p /tmp/home
Xvfb :77 -screen 0 1440x900x24 -nolisten tcp >/out/xvfb.log 2>&1 & sleep 2
/dist/1C_Studio-linux-x86_64 >/out/gui.log 2>&1 & G=$!
sleep 12
xwd -root -silent | convert xwd:- /out/gui.png 2>/out/shot.log
if kill -0 $G 2>/dev/null; then echo -e "gui\trunning\t12000" >> $R; kill $G; else wait $G; echo -e "gui\t$?\t-" >> $R; fi
'
for img in "${IMAGES[@]}"; do
  o=$OUT/${img//[:\/]/-}; rm -rf "${o:?}"; mkdir -p "$o"
  echo "== $img"
  $E run --rm --network host --security-opt label=disable -v "$ROOT/dist:/dist:ro" -v "$DEMO:/samples/demo:ro" -v "$SMALL:/samples/small:ro" \
    -v "$o:/out" -w / "$img" bash -c "$inner" || echo "контейнер $img: ошибка $?"
  column -t "$o/results.tsv" 2>/dev/null; cat "$o/roundtrip.txt" 2>/dev/null
done
{
  echo "# 1C_Studio — проверка в Linux-контейнерах ($(date +%d.%m.%Y), версия $("$ROOT/dist/1C_Studio_cli-linux-x86_64" --version | awk '{print $2}'))"
  echo; echo "| Система | glibc | шаги с кодом 0 | окно | демо cf→XML |"; echo "|---|---|---|---|---|"
  for img in "${IMAGES[@]}"; do
    o=$OUT/${img//[:\/]/-}
    ok=$(awk -F'\t' '$1!="gui" && $2==0' "$o/results.tsv" 2>/dev/null | wc -l); all=$(grep -vc '^gui' "$o/results.tsv" 2>/dev/null)
    gui=$(awk -F'\t' '$1=="gui"{print $2}' "$o/results.tsv" 2>/dev/null)
    echo "| $(head -1 "$o/os.txt" 2>/dev/null) | $(sed -n 2p "$o/os.txt" 2>/dev/null | grep -o '[0-9.]*$') | $ok из $all | $gui | $(cut -d' ' -f4- "$o/roundtrip.txt" 2>/dev/null) |"
  done
} > "$OUT/summary.md"
cat "$OUT/summary.md"
