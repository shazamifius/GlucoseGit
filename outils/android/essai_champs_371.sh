#!/usr/bin/env bash
# **Rouvrir un champ déjà rempli et valider ne le vide pas** (🐞 371, fiche 590 § 17), au téléphone virtuel, un clavier branché. Un texte
# reçoit une date et une case de storyboard un mot ; chaque question se rouvre et Entrée valide sans rien changer : la question
# se ferme, et le mot reste, lu dans le fichier du téléphone. Le clavier de l'écran est Gboard, qui vide ce qui est choisi ; un autre pourrait ne rien
# montrer. Le document à la case se prépare au pilote. Glucose est déjà installé ; ses données s'effacent. Une minute.
#
#   GLUCOSE_TELEPHONE=… GLUCOSE_EXE=<binaire> bash outils/android/essai_champs_371.sh <dossier>
set -u
[ $# -eq 1 ] && [ -n "${GLUCOSE_TELEPHONE:-}" ] && [ -n "${GLUCOSE_EXE:-}" ] || { sed -n '2,8p' "$0"; exit 2; }
D=$(realpath -m "$1"); mkdir -p "$D"; ICI=$(cd "$(dirname "$0")" && pwd); A=com.glucose.app; F=/data/data/$A/files/glucose
GBOARD=com.google.android.inputmethod.latin/com.android.inputmethod.latin.LatinIME
export PILOTE_ETAT=$D/etat; P() { bash "$ICI/../pilote/piloter.sh" "$@"; }
T() { bash "$ICI/telephone_virtuel.sh" "$@"; }
sh_() { T adb shell "$@" 2>/dev/null | tr -d '\r'; }
faux=0; juge() { if [ "$1" = "$2" ]; then echo "OUI  $3"; else echo "NON  $3 : « $1 », voulu « $2 »"; faux=1; fi; }
palette() { sh_ input keycombination 113 59 44; sleep 1; sh_ input text "$1"; sleep 0.8; sh_ input keyevent 66; sleep 1.5; }
# La valeur d'une clé dans tout le document : la première qui n'est pas vide.
lire() { sleep 2; T adb pull "$(sh_ "ls -t $F/brouillons/*.glucose" | head -1)" "$D/lu.glucose" > /dev/null 2>&1; python3 -I "$ICI/../format/lire_glucose.py" "$D/lu.glucose" | python3 -I -c '
import json, sys
def suivre(x):
    if isinstance(x, dict):
        if x.get(sys.argv[1]): yield x[sys.argv[1]]
        x = list(x.values())
    if isinstance(x, list):
        for y in x: yield from suivre(y)
print(next((json.dumps(v, ensure_ascii=False) for v in suivre(json.load(sys.stdin))), "rien"))' "$1"; }
palette_p() { P ctrlmaj p; sleep 0.8; P taper "$1"; sleep 0.6; P touche Return; sleep 1; }
if [ ! -s "$D/depart.glucose" ]; then
  python3 -I -c 'import struct, sys, zlib
m = lambda t, o: struct.pack(">I", len(o)) + t + o + struct.pack(">I", zlib.crc32(t + o))
open(sys.argv[1], "wb").write(b"\x89PNG\r\n\x1a\n" + m(b"IHDR", struct.pack(">IIBBBBB", 900, 600, 8, 2, 0, 0, 0)) + m(b"IDAT", zlib.compress((b"\0" + b"\x20\x60\x20" * 900) * 600)) + m(b"IEND", b""))' "$D/image.png"
  rm -rf "$D/maison"; P demarrer "$D/maison" "$D/sortie" GLUCOSE_EXE="$GLUCOSE_EXE" > /dev/null 2>&1; sleep 5
  P touche Escape; P ctrl a; sleep 0.4; P touche Delete; sleep 0.6; P presse-image "$D/image.png"; sleep 0.5; P ctrl v; sleep 2
  palette_p "Storyboard de la"; sleep 2; P arreter > /dev/null 2>&1; cp "$(ls -t "$D"/maison/state/glucose/brouillons/*.glucose | head -1)" "$D/depart.glucose"
fi
grep -q '"storyboard": "' <(python3 -I "$ICI/../format/lire_glucose.py" "$D/depart.glucose") || { echo "Pas joué : aucune case dans le document"; exit 2; }
T adb root > /dev/null; sleep 2; T adb wait-for-device; sh_ svc wifi disable; sh_ svc data disable
avant=$(sh_ settings get secure default_input_method); sh_ "ime enable $GBOARD; ime set $GBOARD" > /dev/null
[ "$(sh_ settings get secure default_input_method)" = $GBOARD ] || { echo "Pas joué : Gboard n'est pas là"; exit 2; }
trap 'sh_ am force-stop $A; sh_ "ime set $avant" > /dev/null; sh_ svc wifi enable; sh_ svc data enable' EXIT
sh_ am force-stop $A; sh_ pm clear $A > /dev/null; sh_ am start -n $A/.MainActivity > /dev/null; sleep 5; sh_ input tap 540 1665; sleep 1
sh_ input keyevent 48; sleep 0.5; sh_ input tap 300 1500; sleep 1.5; sh_ input text repere; sleep 0.8; sh_ input keyevent 111; sleep 0.8
palette dater; T capture "$D/1-question.png"; sh_ input text 1789; sleep 0.8; sh_ input keyevent 66; sleep 1; date=$(lire date); echo "date posée : $date"
[ "$date" != rien ] || { echo "Pas joué : aucune date posée"; exit 2; }
palette dater; T capture "$D/2-rouverte.png"; sh_ input keyevent 66; sleep 1.5; T capture "$D/3-validee.png"
# Un champ vidé ne retire pas la date : la question se repose, et prendrait celle-ci.
sh_ input text 1800; sleep 0.8; sh_ input keyevent 66; sleep 1; juge "$(lire date)" "$date" "la date rouverte se valide du premier coup"
# La case : le document prend la place du brouillon ; « Tout cadrer » la met sous le double toucher.
sh_ input keyevent 3; sleep 2; sh_ am force-stop $A; nom=$(sh_ "ls -t $F/brouillons/*.glucose" | head -1)
T adb push "$D/depart.glucose" /data/local/tmp/d.glucose > /dev/null 2>&1; sh_ "cat /data/local/tmp/d.glucose > '$nom'"
sh_ am start -n $A/.MainActivity > /dev/null; sleep 5; palette "Tout%scadrer"
case_() { sh_ "input tap 640 1530; input tap 640 1530"; sleep 2; }
case_; sh_ input text lune; sleep 0.8; T capture "$D/4-case.png"; sh_ input keyevent 66; sleep 1; mot=$(lire description); echo "mot posé : $mot"
[ "$mot" = '"lune"' ] || { echo "Pas joué : la case n'a pas reçu le mot"; exit 2; }
case_; T capture "$D/5-rouverte.png"; sh_ input keyevent 66; sleep 1.5; T capture "$D/6-validee.png"; juge "$(lire description)" "$mot" "la case rouverte et validée garde son mot"
exit $faux
