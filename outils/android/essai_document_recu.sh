#!/usr/bin/env bash
# **Un document `.glucose` partagé vers Glucose, au téléphone virtuel** : choisi dans Fichiers, partagé, Glucose fermé puis ouvert. Il se
# range, la question paraît, « L'ouvrir » l'ouvre. Partagé une seconde fois, il prend un autre nom.
# Glucose est déjà installé. **Efface les données de Glucose sur ce téléphone.** Les captures se regardent.
#
#   GLUCOSE_TELEPHONE=… bash outils/android/essai_document_recu.sh <dossier> <document.glucose> [autre.glucose]…
#
# Les autres se partagent ensuite, un par un, et doivent arriver entiers : un de plus de 256 Mo, un que son auteur partageait.
set -u
[ $# -ge 2 ] && [ -n "${GLUCOSE_TELEPHONE:-}" ] || { sed -n '2,8p' "$0"; exit 2; }
D=$1; DOC=$2; shift 2; mkdir -p "$D"; ICI=$(cd "$(dirname "$0")" && pwd); A=com.glucose.app; L=/sdcard/Download/lot-document; faux=0
T() { bash "$ICI/telephone_virtuel.sh" "$@"; }
sh_() { T adb shell "$@" 2> /dev/null | tr -d '\r'; }
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
# Le centre de ce qui porte ce texte, sur l'écran du système ; rien s'il n'y est pas.
ou() { sh_ 'uiautomator dump /sdcard/vue.xml > /dev/null; cat /sdcard/vue.xml' | python3 -I -c '
import re, sys
for n in re.findall(r"<node [^>]*>", sys.stdin.read()):
    if any(re.fullmatch(sys.argv[1], d) for d in re.findall(r"(?:text|content-desc)=\"([^\"]*)\"", n)):
        a, b, c, d = map(int, re.search(r"bounds=\"\[(\d+),(\d+)\]\[(\d+),(\d+)\]", n).groups())
        print((a + c) // 2, (b + d) // 2); break' "$1"; }
toucher() { local p; for _ in $(seq 8); do p=$(ou "$1"); [ -n "$p" ] && { sh_ input tap $p; sleep 0.7; return 0; }; sleep 0.4; done; echo "introuvable à l'écran : $1" >&2; T capture "$D/introuvable.png"; return 1; }
presser() { local p; for _ in $(seq 8); do p=$(ou "$1"); [ -n "$p" ] && { sh_ input swipe $p $p 900; sleep 0.7; return 0; }; sleep 0.4; done; echo "introuvable à l'écran : $1" >&2; return 1; }
ranges() { sh_ "run-as $A find . -path '*documents/*.glucose' | sed 's|.*/||' | sort" | paste -sd'|'; }
attendre() { for _ in $(seq 20); do [ "$(ranges)" = "$1" ] && { echo oui; return; }; sleep 0.5; done; echo "non : $(ranges)" >&2; echo non; }
partager() { # <nom, sans son extension>
  sh_ input keyevent HOME; sh_ "am force-stop com.google.android.documentsui; am force-stop com.android.documentsui"
  sh_ "am start -a android.intent.action.VIEW -t vnd.android.document/directory -d content://com.android.externalstorage.documents/document/primary%3ADownload%2Flot-document" > /dev/null; sleep 1.5
  presser "$1\.glucose" && toucher 'Share|Partager' && sleep 1.5
  for _ in 1 2 3; do [ -n "$(ou Glucose)" ] && break; sh_ input swipe 540 1900 540 700 300; sleep 0.8; done; toucher Glucose; sleep 4; }

sh_ "rm -rf $L; mkdir -p $L"; T adb push "$DOC" "$L/Carnet.glucose" > /dev/null
sh_ pm clear $A > /dev/null; T adb logcat -c
partager Carnet; T capture "$D/1-ferme.png"; juge "$(attendre 'Carnet.glucose')" "Glucose fermé : le document est rangé"
partager Carnet; T capture "$D/2-ouvert.png"; juge "$(attendre 'Carnet 2.glucose|Carnet.glucose')" "Glucose ouvert : il prend un autre nom"
n=2
for autre in "$@"; do
  n=$((n + 1)); nom=$(basename "$autre" .glucose); sh_ "rm -f $L/*"; T adb push "$autre" "$L/$nom.glucose" > /dev/null
  sh_ input keyevent HOME; partager "$nom"; for _ in $(seq 40); do [ "$(sh_ "run-as $A find . -path '*documents/$nom.glucose' -size +0")" ] && break; sleep 0.5; done
  T capture "$D/$n-$nom.png"; la=$(sh_ "run-as $A find . -path '*documents/$nom.glucose' | head -1 | tr '\n' '\0' | xargs -0 run-as $A sha256sum" | cut -c1-64)
  juge "$([ "$la" = "$(sha256sum "$autre" | cut -c1-64)" ] && echo oui || echo non)" "$nom est arrivé entier"
done
# « L'ouvrir » se touche à la main d'après `2-ouvert.png` : Glucose dessine sa question, le système ne la nomme pas.
if [ -n "${OUVRIR:-}" ]; then sh_ input tap $OUVRIR; sleep 3; T capture "$D/3-document.png"; fi
exit $faux
