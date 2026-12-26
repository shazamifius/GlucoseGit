#!/usr/bin/env bash
# **Rouvrir un champ déjà rempli et valider ne le vide pas** (🐞 371, fiche 590 § 17), au téléphone virtuel, un clavier branché. Un texte
# reçoit une date, puis « Dater… » se rouvre et Entrée valide sans rien changer : la date doit rester, lue dans le fichier du téléphone.
# Glucose y est déjà installé ; ses données s'effacent. Une demi-minute.
#
#   GLUCOSE_TELEPHONE=… bash outils/android/essai_champs_371.sh <dossier>
set -u
[ $# -eq 1 ] && [ -n "${GLUCOSE_TELEPHONE:-}" ] || { sed -n '2,6p' "$0"; exit 2; }
D=$(realpath -m "$1"); mkdir -p "$D"; ICI=$(cd "$(dirname "$0")" && pwd); A=com.glucose.app; F=/data/data/$A/files/glucose
T() { bash "$ICI/telephone_virtuel.sh" "$@"; }
sh_() { T adb shell "$@" 2>/dev/null | tr -d '\r'; }
faux=0; juge() { if [ "$1" = "$2" ]; then echo "OUI  $3"; else echo "NON  $3 : « $1 », voulu « $2 »"; faux=1; fi; }
palette() { sh_ input keycombination 113 59 44; sleep 1; sh_ input text "$1"; sleep 0.8; sh_ input keyevent 66; sleep 1.5; }
# La valeur d'une clé dans tout le document : la première qui n'est pas vide.
lire() { sleep 2; T adb pull "$(sh_ "ls -t $F/brouillons/*.glucose" | head -1)" "$D/lu.glucose" > /dev/null 2>&1; python3 -I "$ICI/../format/lire_glucose.py" "$D/lu.glucose" | python3 -I -c '
import json, sys
def suivre(x):
    if isinstance(x, dict):
        if x.get("sorte") == "texte" and x.get(sys.argv[1]): yield x[sys.argv[1]]
        x = list(x.values())
    if isinstance(x, list):
        for y in x: yield from suivre(y)
print(next((json.dumps(v, ensure_ascii=False) for v in suivre(json.load(sys.stdin))), "rien"))' "$1"; }
T adb root > /dev/null; sleep 2; T adb wait-for-device; sh_ svc wifi disable; sh_ svc data disable
trap 'sh_ am force-stop $A; sh_ svc wifi enable; sh_ svc data enable' EXIT
sh_ am force-stop $A; sh_ pm clear $A > /dev/null; sh_ am start -n $A/.MainActivity > /dev/null; sleep 5; sh_ input tap 540 1665; sleep 1
sh_ input keyevent 48; sleep 0.5; sh_ input tap 300 1500; sleep 1.5; sh_ input text repere; sleep 0.8; sh_ input keyevent 111; sleep 0.8
palette dater; T capture "$D/1-question.png"; sh_ input text 1789; sleep 0.8; sh_ input keyevent 66; sleep 1; date=$(lire date); echo "date posée : $date"
[ "$date" != rien ] || { echo "Pas joué : aucune date posée"; exit 2; }
palette dater; T capture "$D/2-rouverte.png"; sh_ input keyevent 66; sleep 1.5; T capture "$D/3-validee.png"; juge "$(lire date)" "$date" "la date rouverte et validée reste"
exit $faux
