#!/usr/bin/env bash
# **« Ouvrir avec Glucose », et un partage que l'arrêt de Glucose a coupé** (🐞 470), au téléphone virtuel. Glucose est déjà installé.
# **Efface les données de Glucose sur ce téléphone.** Les captures se regardent.
#
#   GLUCOSE_TELEPHONE=… bash outils/android/essai_ouvrir_470.sh <dossier> <document.glucose>
set -u
[ $# -eq 2 ] && [ -n "${GLUCOSE_TELEPHONE:-}" ] || { sed -n '2,5p' "$0"; exit 2; }
D=$1; DOC=$2; mkdir -p "$D"; ICI=$(cd "$(dirname "$0")" && pwd); A=com.glucose.app; L=/sdcard/Download/lot-ouvrir; faux=0
T() { bash "$ICI/telephone_virtuel.sh" "$@"; }
sh_() { T adb shell "$@" 2> /dev/null | tr -d '\r'; }
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
ranges() { sh_ "run-as $A find . -path '*documents/*.glucose' | sed 's|.*/||' | sort" | paste -sd'|'; }
attendre() { for _ in $(seq 20); do [ "$(ranges)" = "$1" ] && { echo oui; return; }; sleep 0.5; done; echo "non : $(ranges)" >&2; echo non; }
DOCS=content://com.android.externalstorage.documents/document/primary%3ADownload%2Flot-ouvrir

sh_ "rm -rf $L; mkdir -p $L"; T adb push "$DOC" "$L/Carnet.glucose" > /dev/null; sh_ pm clear $A > /dev/null
# Qui sait ouvrir un fichier sans type connu, et un fichier d'un type connu.
sait() { sh_ "cmd package query-activities --brief -a android.intent.action.VIEW -t $1 -d content://essai/un" | grep -q "$A/" && echo oui || echo non; }
juge "$(sait application/octet-stream)" "Glucose se propose pour un .glucose"
juge "$([ "$(sait application/pdf)" = non ] && echo oui || echo non)" "et pas pour un PDF"
# Le fichier touché dans Fichiers.
sh_ "am start -a android.intent.action.VIEW -t vnd.android.document/directory -d $DOCS" > /dev/null; sleep 2
p=$(sh_ 'uiautomator dump /sdcard/vue.xml > /dev/null; cat /sdcard/vue.xml' | python3 -I -c '
import re, sys
for n in re.findall(r"<node [^>]*>", sys.stdin.read()):
    if "text=\"Carnet.glucose\"" in n:
        a, b, c, d = map(int, re.search(r"bounds=\"\[(\d+),(\d+)\]\[(\d+),(\d+)\]", n).groups())
        print((a + c) // 2, (b + d) // 2); break')
sh_ input tap $p; sleep 5; T capture "$D/1-ouvrir-avec.png"
juge "$(attendre 'Carnet.glucose')" "touché dans Fichiers, il est rangé"
# Un partage rejoué depuis les applications récentes : rien, sauf si le premier n'était pas arrivé.
rejouer() { sh_ "am start -f 0x00100000 -n $A/.MainActivity -a android.intent.action.SEND -t text/plain --es android.intent.extra.TEXT $1" > /dev/null; sleep 5; }
sh_ am force-stop $A; rejouer deja-pose; T capture "$D/2-deja-pose.png"
sh_ am force-stop $A; sh_ "run-as $A touch no_backup/partage-en-cours"; rejouer coupe; T capture "$D/3-coupe.png"
juge "$([ -z "$(sh_ "run-as $A ls no_backup/partage-en-cours")" ] && echo oui || echo non)" "le partage coupé est reçu, et sa marque partie"
echo "à regarder : « deja-pose » absent de 2-deja-pose.png, « coupe » présent dans 3-coupe.png"
exit $faux
