#!/usr/bin/env bash
# **La frappe ordinaire au téléphone, sans collage** (🐞 334) : écrire dès que le clavier sort, passer d'un nœud à un nœud neuf sans
# cesser de taper, `Ctrl+Z` au milieu d'un mot, un champ d'une ligne. Glucose est installé, et `essai_frappe_334.sh` est passé (il a
# construit le clavier d'essai). **Efface les données de Glucose sur ce téléphone.** Trois captures : ce que Glucose montre.
#
#   GLUCOSE_TELEPHONE=… bash outils/android/essai_saisie_334.sh <dossier>
set -u
[ $# -ge 1 ] && [ -n "${GLUCOSE_TELEPHONE:-}" ] || { sed -n '2,6p' "$0"; exit 2; }
D=$(realpath -m "$1"); mkdir -p "$D"; ICI=$(cd "$(dirname "$0")" && pwd); A=com.glucose.app
T() { bash "$ICI/telephone_virtuel.sh" "$@"; }
sh_() { T adb shell "$@" 2> /dev/null | tr -d '\r'; }
finis() { T adb logcat -d -s ESSAI | grep -c fini; }
attendre() { for _ in $(seq 40); do [ "$(finis)" -ge "$1" ] && return; sleep 0.5; done; echo "la frappe $1 ne finit pas"; }
dire() { sleep 1; sh_ 'am broadcast -a essai.DIS' > /dev/null; sleep 0.5; T adb logcat -d -s ESSAI | tr -d '\r' | grep -a 'tient \[' | tail -1 | sed 's/.*tient \[\(.*\)\]$/\1/'; }
avant=$(sh_ settings get secure default_input_method); trap 'sh_ "ime set $avant" > /dev/null' EXIT
sh_ "ime enable essai.clavier/.Compose; ime set essai.clavier/.Compose; pm clear $A" > /dev/null; T adb logcat -c
sh_ "monkey -p $A -c android.intent.category.LAUNCHER 1" > /dev/null; sleep 4; sh_ input tap 540 1665; sleep 1
tape=$(python3 -I -c 'print("_".join(f"m{i:02}" for i in range(60)))')
sh_ 'input tap 540 1500; input tap 540 1500; sleep 1; input tap 130 208
     until logcat -d -s ESSAI | grep -q champ; do sleep 0.05; done; am broadcast -a essai.TAPE --es t '"$tape"' --ei ms 40; sleep 3
     input tap 300 1150; input tap 300 1150; sleep 0.6; input tap 130 208' > /dev/null
attendre 1; second=$(dire); T capture "$D/1.png"
sh_ 'am broadcast -a essai.TAPE --es t _abc --ei ms 40; sleep 0.4; input keycombination 113 54; sleep 0.3; am broadcast -a essai.TAPE --es t def --ei ms 40' > /dev/null
attendre 3; annule=$(dire); T capture "$D/2.png"
sh_ 'input tap 540 1900; sleep 0.5; input tap 190 175; input tap 190 175; sleep 1; am broadcast -a essai.TAPE --es t Recettes_du_soir --ei ms 40' > /dev/null
attendre 4; champ=$(dire); sh_ input keyevent 66; sleep 1; T capture "$D/3.png"
python3 -I - "$tape" "$second" "$annule" "$champ" <<'P'
import sys
tape, second, annule, champ = sys.argv[1].replace("_", " "), *sys.argv[2:]
dits = {
    # Android relance le clavier à l'ouverture d'un champ : ce qui se tape dans ce dixième de seconde peut tomber.
    f"le nœud neuf tient la fin de la frappe, sans trou ({len(second.strip())} lettres)": len(second) > 40 and tape.endswith(second.strip()),
    "Ctrl+Z défait le mot, et la suite s'écrit": annule == second + " def",
    "le champ d'une ligne tient ce qui s'y tape": champ.endswith("Recettes du soir"),
}
for quoi, vrai in dits.items(): print("oui" if vrai else "NON", quoi)
if not all(dits.values()): print(second, annule, champ, sep="\n")
sys.exit(not all(dits.values()))
P
