#!/usr/bin/env bash
# **Dix images partagées, Glucose tué à chaque étape**, au téléphone virtuel (🐞 554, fiches 719 et 723) : dès que son partage est gardé,
# un instant après, une fois son nœud marqué, une fois son entrée effacée. À la fin, dix images dans le document, chacune une fois, et
# plus rien qui attende. Glucose est déjà installé. **Efface les données de Glucose sur ce téléphone.** Trois minutes environ.
#
#   GLUCOSE_TELEPHONE=… bash outils/android/essai_partages_554.sh <dossier>
set -u
[ $# -ge 1 ] && [ -n "${GLUCOSE_TELEPHONE:-}" ] || { sed -n '2,7p' "$0"; exit 2; }
D=$(realpath -m "$1"); mkdir -p "$D"; ICI=$(cd "$(dirname "$0")" && pwd); A=com.glucose.app; L=/sdcard/Download/lot554
T() { bash "$ICI/telephone_virtuel.sh" "$@"; }
sh_() { T adb shell "$@" 2> /dev/null | tr -d '\r'; }
ou() { sh_ 'uiautomator dump /sdcard/vue.xml > /dev/null; cat /sdcard/vue.xml' | python3 -I -c '
import re, sys
for n in re.findall(r"<node [^>]*>", sys.stdin.read()):
    if any(re.fullmatch(sys.argv[1], d) for d in re.findall(r"(?:text|content-desc)=\"([^\"]*)\"", n)):
        a, b, c, d = map(int, re.search(r"bounds=\"\[(\d+),(\d+)\]\[(\d+),(\d+)\]", n).groups()); print((a+c)//2, (b+d)//2); break' "$1"; }
geste() { local p; for _ in $(seq 8); do p=$(ou "$2"); [ -n "$p" ] && { if [ "$1" = long ]; then sh_ input swipe $p $p 900; else sh_ input tap $p; fi; sleep 0.6; return 0; }; sleep 0.3; done
  echo "NON  introuvable à l'écran : $2"; T capture "$D/introuvable.png"; exit 1; }
T adb root > /dev/null 2>&1; T adb wait-for-device
# Du bruit, qui ne se comprime pas : dix fois 6 Mo, pour que chaque étape dure.
python3 -I - "$D" <<'P'
import os, struct, sys, zlib
morceau = lambda n, c: struct.pack(">I", len(c)) + n + c + struct.pack(">I", zlib.crc32(n + c))
for i in range(1, 11):
    l, h = 1400 + 10 * i, 1400
    brut = b"".join(b"\0" + os.urandom(3 * l) for _ in range(h))
    with open(f"{sys.argv[1]}/photo-{i:02}.png", "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n" + morceau(b"IHDR", struct.pack(">IIBBBBB", l, h, 8, 2, 0, 0, 0)) + morceau(b"IDAT", zlib.compress(brut, 0)) + morceau(b"IEND", b""))
P
# Chacune dans son dossier : la liste n'en montre qu'une, et aucune n'est plus bas que l'écran.
sh_ "rm -rf $L"; for i in $(seq -w 10); do sh_ "mkdir -p $L/$i"; T adb push "$D/photo-$i.png" "$L/$i/" > /dev/null; done
sh_ pm clear $A > /dev/null; T adb logcat -c
sh_ "monkey -p $A -c android.intent.category.LAUNCHER 1" > /dev/null; sleep 5; sh_ input tap 540 1665; sleep 2; T capture "$D/0-depart.png"  # « Journal technique ? » : non
# D'un seul appel : le pont adb n'ajoute rien à l'attente.
cat > "$D/dedans.sh" <<'DEDANS'
A=com.glucose.app; F=/data/data/$A/files; avant=$(find $F -name '*.partage'); neuve=
# L'entrée de ce partage-ci : celles d'avant peuvent attendre encore. Un document neuf n'a aucun dossier.
arrivee() { for e in $(find $F -name '*.partage'); do case "$avant" in *"$e"*) ;; *) neuve=$e; return 0 ;; esac; done; return 1; }
posee() { [ -e "${neuve%.partage}.pose" ] || [ ! -e "$neuve" ]; }
partie() { [ ! -e "$neuve" ]; }
attendre() { for i in $(seq 600); do "$@" && return 0; sleep 0.01; done; echo "  jamais vu : $*"; }
input tap $1 $2
[ "$3" = vit ] && { sleep 6; exit; }
attendre arrivee
case $3 in pose) attendre posee ;; efface) attendre partie ;; esac
sleep $4; kill -9 $(pidof $A); sleep 0.3
echo "  tué : $3 +$4 s ; à l'accueil : $(ls $(dirname "${neuve:-/x/x}") 2> /dev/null | tr '\n' ' ')"
DEDANS
T adb push "$D/dedans.sh" /sdcard/dedans.sh > /dev/null
i=0
# Le premier tombe dans un document neuf, qui n'a pas encore de fichier.
for etape in "pose 0" "garde 0" "garde 0.1" "garde 0.3" "garde 0.6" "pose 0.1" "efface 0" "efface 1" "vit 0" "garde 0"; do
  i=$((i + 1)); nom=$(printf 'photo-%02d' $i)
  sh_ "am force-stop com.google.android.documentsui; am start -a android.intent.action.VIEW -t vnd.android.document/directory -d content://com.android.externalstorage.documents/document/primary%3ADownload%2Flot554%2F${nom#photo-}" > /dev/null; sleep 2
  geste long "$nom\\.png"; geste court 'Share|Partager'; sleep 1
  for _ in 1 2 3; do [ -n "$(ou Glucose)" ] && break; sh_ input swipe 540 1900 540 700 300; sleep 0.6; done
  P=$(ou Glucose); [ -n "$P" ] || { echo "NON  Glucose n'est pas dans le partage"; T capture "$D/introuvable.png"; exit 1; }
  echo "$nom"; sh_ "sh /sdcard/dedans.sh $P $etape"
done
sh_ "monkey -p $A -c android.intent.category.LAUNCHER 1" > /dev/null; sleep 12; T capture "$D/1-fin.png"
sh_ input keyevent HOME; sleep 3
F=$(sh_ "find /data/data/$A/files -name brouillons" | head -1); reste=$(sh_ "ls $F/../accueil | wc -l")
T adb exec-out "cat $F/*.glucose" > "$D/document.bin"; T adb logcat -d -s Glucose > "$D/journal.txt"
python3 -I - "$D" "$reste" <<'P'
import re, sys
d, reste = sys.argv[1], int(sys.argv[2])
doc = open(f"{d}/document.bin", "rb").read(); bon = reste == 0
# Une clé par nœud : deux nœuds de la même image partageraient ses octets, et seules leurs clés le diraient.
cles = set(re.findall(rb"depot:(\d+-\d+)-", doc)); bon &= len(cles) == 10
for i in range(1, 11):
    octets = open(f"{d}/photo-{i:02}.png", "rb").read()
    fois = doc.count(octets); bon &= fois == 1
    print(f"photo-{i:02} : ses octets {fois} fois")
print("nœuds :", len(cles), "; à l'accueil :", reste); print("OUI  dix images, chacune une fois" if bon else "NON"); sys.exit(not bon)
P
