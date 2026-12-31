#!/usr/bin/env bash
# **Ce qu'on tape n'attend jamais une photo**, au téléphone virtuel (🐞 562, fiche 721) : cinq photos de 54 Mo partagées vers
# Glucose ouvert, un mot tapé aussitôt, Glucose tué net. Le mot est sur le disque : il n'attend au plus que la photo en train de s'écrire. Dit aussi quand chacun y est arrivé.
# Glucose est déjà installé. **Efface les données de Glucose sur ce téléphone.** Moins d'une minute.
#
#   GLUCOSE_TELEPHONE=… bash outils/android/essai_frappe_562.sh <dossier> [secondes entre la frappe et la mort, 0.3]
set -u
[ $# -ge 1 ] && [ -n "${GLUCOSE_TELEPHONE:-}" ] || { sed -n '2,7p' "$0"; exit 2; }
D=$(realpath -m "$1"); MORT=${2:-0.3}; mkdir -p "$D"; ICI=$(cd "$(dirname "$0")" && pwd); A=com.glucose.app; L=/sdcard/Download/lot562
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
# Du bruit, qui ne se comprime pas, en PNG 16 bits : cinq fois 54 Mo.
if [ "$(sh_ "ls $L 2>/dev/null | wc -l")" != 5 ]; then
  python3 -I - "$D" <<'P'
import os, struct, sys, zlib
morceau = lambda n, c: struct.pack(">I", len(c)) + n + c + struct.pack(">I", zlib.crc32(n + c))
for i in range(1, 6):
    brut = b"".join(b"\0" + os.urandom(18000) for _ in range(3000))
    with open(f"{sys.argv[1]}/photo-{i:02}.png", "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n" + morceau(b"IHDR", struct.pack(">IIBBBBB", 3000, 3000, 16, 2, 0, 0, 0)) + morceau(b"IDAT", zlib.compress(brut, 0)) + morceau(b"IEND", b""))
P
  sh_ "rm -rf $L; mkdir -p $L"; for f in "$D"/photo-0?.png; do T adb push "$f" "$L/" > /dev/null; rm "$f"; done
fi
sh_ pm clear $A > /dev/null; T adb logcat -c
sh_ "monkey -p $A -c android.intent.category.LAUNCHER 1" > /dev/null; sleep 3; sh_ input tap 540 1665; sleep 1  # « Journal technique ? » : non
sh_ "am force-stop com.google.android.documentsui; am start -a android.intent.action.VIEW -t vnd.android.document/directory -d content://com.android.externalstorage.documents/document/primary%3ADownload%2Flot562" > /dev/null; sleep 2
geste long 'photo-01\.png'; geste court 'More options|Plus d.options'; geste court 'Select all|Tout sélectionner'; geste court 'Share|Partager'; sleep 1
for _ in 1 2 3; do [ -n "$(ou Glucose)" ] && break; sh_ input swipe 540 1900 540 700 300; sleep 0.6; done
P=$(ou Glucose); [ -n "$P" ] || { echo "NON  Glucose n'est pas dans le partage"; exit 1; }
# D'un seul appel : le pont adb n'ajoute rien à l'attente. Le vide deux fois, au-dessus du mot d'accueil, puis « Écrire ici ». Tapé avant que
# le clavier ne soit ouvert, le mot n'arrive jamais à Glucose : l'essai accuserait le disque pour rien.
cat > "$D/dedans.sh" <<'DEDANS'
A=com.glucose.app; B=/data/data/$A/files/glucose/brouillons; quand() { date +%s.%N | cut -c7-14; }
( for i in $(seq 120); do echo "$(quand) document : $(stat -c %s $B/*.glucose 2>/dev/null | tr '\n' ' ') mot : $(cat $B/*.saisie 2>/dev/null | grep -c zorglub)"; sleep 0.05; done > /sdcard/tailles.txt ) &
input tap $1 $2
for i in $(seq 200); do logcat -d -s Glucose | grep -q 'partage : ' && break; sleep 0.05; done; echo "$(quand) les photos arrivent"
input tap 700 330; input tap 700 330; sleep 0.4; input tap 130 410
for i in $(seq 100); do logcat -d -s Glucose | grep -q 'clavier [1-9]' && break; sleep 0.05; done; echo "$(quand) le clavier est ouvert"; input text zorglub; echo "$(quand) tape"
sleep $3; kill -9 $(pidof $A); echo "$(quand) tue"; echo "gardes : $(grep -rl zorglub $B | wc -l)"; wait; uniq -f1 /sdcard/tailles.txt
DEDANS
T adb push "$D/dedans.sh" /sdcard/dedans.sh > /dev/null; sh_ "sh /sdcard/dedans.sh $P $MORT" | tee "$D/temps.txt"
grep -q '^gardes : [1-9]' "$D/temps.txt" && { echo "OUI  le mot tapé est sur le disque"; exit 0; }
echo "NON  le mot tapé est perdu"; exit 1
