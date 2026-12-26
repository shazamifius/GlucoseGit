#!/usr/bin/env bash
# **Entrée d'un clavier branché valide un champ sans le vider** (🐞 371, fiche 590 § 17), au téléphone virtuel, réseau coupé. « Collaborer »
# demande un nom et en propose un. Trois fois, sur un Glucose neuf : le nom proposé, un nom tapé au clavier branché, un nom que le clavier de
# l'écran compose encore ; puis Entrée. Chaque fois, Glucose retient ce nom-là, entier. Efface les données de Glucose sur ce téléphone.
#
#   GLUCOSE_TELEPHONE=… bash outils/android/essai_entree_371.sh <dossier>       # Glucose est déjà installé ; quarante secondes ; CAS=compose : un seul
set -u
[ $# -eq 1 ] && [ -n "${GLUCOSE_TELEPHONE:-}" ] || { sed -n '2,6p' "$0"; exit 2; }
D=$1; mkdir -p "$D"; ICI=$(cd "$(dirname "$0")" && pwd); A=com.glucose.app
T() { bash "$ICI/telephone_virtuel.sh" "$@"; }
sh_() { T adb shell "$@" 2>/dev/null | tr -d '\r'; }
faux=0
T adb root > /dev/null; sleep 2; T adb wait-for-device
GBOARD=com.google.android.inputmethod.latin/com.android.inputmethod.latin.LatinIME # il vide ce qui est choisi ; un autre pourrait ne rien montrer
avant=$(sh_ settings get secure default_input_method); sh_ "ime enable $GBOARD; ime set $GBOARD" > /dev/null
sh_ settings put secure stylus_handwriting_enabled 0 # sans cela, Gboard se réduit à une barre pour stylet, sans touches
[ "$(sh_ settings get secure default_input_method)" = $GBOARD ] || { echo "Pas joué : Gboard n'est pas là"; exit 2; }
trap 'sh_ am force-stop $A; sh_ "ime set $avant; settings delete secure stylus_handwriting_enabled" > /dev/null; sh_ svc wifi enable; sh_ svc data enable' EXIT
sh_ svc wifi disable; sh_ svc data disable
for cas in ${CAS:-propose tape compose}; do
  sh_ am force-stop $A; sh_ pm clear $A > /dev/null; sh_ am start -n $A/.MainActivity > /dev/null; sleep 5; sh_ input tap 540 1665; sleep 1
  sh_ input keycombination 113 59 44; sleep 1.2; sh_ input text collaborer; sleep 1.2; sh_ input keyevent 66; sleep 2; sh_ input keyevent 66; sleep 2.5
  case $cas in
    tape) sh_ input text zoe;;
    compose) sh_ "input tap 217 2025; input tap 910 1716; input tap 268 1716";; # Gboard, « zoe » sur ses touches
  esac
  sleep 1; T capture "$D/$cas-avant.png"; sh_ input keyevent 66; sleep 2; T capture "$D/$cas-apres.png"
  sh_ cat /data/data/$A/files/glucose/identite.txt > "$D/$cas.txt"
  if ! grep -q choisie "$D/$cas.txt"; then echo "NON  $cas : aucun nom retenu"; faux=1
  elif [ $cas != propose ] && ! grep -qi zoe "$D/$cas.txt"; then echo "NON  $cas : un autre nom"; faux=1
  else echo "OUI  $cas : $(tr '\n' ' ' < "$D/$cas.txt")"; fi
done
exit $faux
