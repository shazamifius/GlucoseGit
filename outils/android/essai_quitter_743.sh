#!/usr/bin/env bash
# **Quitter un travail sans nom au téléphone, et le retrouver** (fiche 743) : on écrit un mot, « Nouveau document », et il est rangé
# sous ce mot, en tête de la liste ; un toucher le rouvre. Un document où rien n'est écrit ne laisse rien.
# Efface les données de Glucose sur ce téléphone. Regarder `liste.png` (« maliste » en tête) et `rouvert.png`.
#
#   GLUCOSE_TELEPHONE=… bash outils/android/essai_quitter_743.sh <dossier>
set -u
[ $# -eq 1 ] && [ -n "${GLUCOSE_TELEPHONE:-}" ] || { sed -n '2,7p' "$0"; exit 2; }
D=$1; mkdir -p "$D"; ICI=$(cd "$(dirname "$0")" && pwd); A=com.glucose.app
T() { bash "$ICI/telephone_virtuel.sh" "$@"; }
sh_() { T adb shell "$@" 2>/dev/null | tr -d '\r'; }
F=/data/data/$A/files/glucose
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 30); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
la() { sh_ "ls '$1' 2>/dev/null" | grep -q .; }
combien() { sh_ "ls $F/$1 2>/dev/null" | grep -c '\.glucose$'; }
# Les raccourcis du bureau marchent au téléphone, et ne dépendent pas de la place du menu. Retour, puis un toucher dans le vide,
# referme la saisie.
ecrire() { sh_ input keyevent 48; sleep 0.5; sh_ input tap 300 1300; sleep 2; sh_ input text "$1"; sleep 1.5; sh_ input keyevent 4; sleep 1; sh_ input tap 540 2000; sleep 1; }
nouveau() { sh_ input keycombination 113 42; sleep 2; T capture "$D/$1.png"; sh_ input keyevent 66; sleep 2; }

T adb root > /dev/null 2>&1; sleep 2; T adb wait-for-device
sh_ am force-stop $A; sh_ pm clear $A > /dev/null; T adb logcat -c
sh_ am start -n $A/.MainActivity > /dev/null; sleep 6
sh_ input tap 540 1665; sleep 1  # « Journal technique ? » : non

ecrire maliste; nouveau nouveau
juge "$(attendre la "$F/documents/maliste.glucose")" "rangé sous son premier mot, tapé jusqu'au bout"
juge "$([ "$(combien brouillons)" = 0 ] && echo oui || echo non)" "aucun brouillon ne reste"
sh_ input keycombination 113 43; sleep 2; T capture "$D/liste.png"
sh_ input keyevent 66; sleep 3; T capture "$D/rouvert.png"
sh_ am force-stop $A; sleep 1; sh_ am start -n $A/.MainActivity > /dev/null; sleep 6; T capture "$D/relance.png"
juge "$([ "$(combien documents)" = 1 ] && echo oui || echo non)" "rouvert et relancé : un seul document"
# Le fichier garde ce qui a changé : la fin du mot est celle de « Nouveau texte ».
juge "$(sh_ "grep -l malis $F/documents/maliste.glucose" | grep -q . && echo oui || echo non)" "et son mot y est"
T adb logcat -d -s Glucose | grep -i panic && faux=1
exit $faux
