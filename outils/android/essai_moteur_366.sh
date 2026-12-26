#!/usr/bin/env bash
# **Demander OpenGL à un téléphone qui ne sait pas** (🐞 366) : celui-ci, virtuel, passe par ANGLE, qui refuse les listes de nos
# dessins. Glucose le dit, garde Vulkan, et ne retient rien à la relance. Le moteur se lit au journal (« [Glucose] carte : … ») ;
# la phrase, à l'œil, sur la capture. Efface les données de Glucose sur ce téléphone. Une minute environ.
#
#   bash outils/android/essai_moteur_366.sh <dossier>
#   bash outils/android/essai_moteur_366.sh <dossier> accepte   # un Glucose dont les listes vont par seize, qu'ANGLE accepte
#                                                              (`refs/sauvegarde/moteur-366-listes`) : l'aller, le retour, l'aller
set -u
[ $# -ge 1 ] || { sed -n '2,9p' "$0"; exit 2; }
D=$1; mkdir -p "$D"; ICI=$(cd "$(dirname "$0")" && pwd); A=com.glucose.app; faux=0
T() { bash "$ICI/telephone_virtuel.sh" "$@"; }
sh_() { T adb shell "$@" 2>/dev/null | tr -d '\r'; }
moteur() { T adb logcat -d -s Glucose 2>/dev/null | grep -F '[Glucose] carte : ' | tail -1 | grep -oE 'Vulkan|Gl\b' | tail -1 | grep . || echo aucun; }  # le nom de la carte peut dire « Vulkan »
dire() { if [ "$2" = "$3" ]; then echo "OUI  $1 : $2"; else echo "NON  $1 : $2, attendu $3"; faux=1; fi; }
bouton() { for _ in $(seq "$1"); do sh_ input keyevent 19; sleep 0.3; done; sh_ input keyevent 66; sleep 4; }
reglages() { sh_ input keycombination 113 59 44; sleep 1.2; sh_ input text reglages; sleep 1.2; sh_ input keyevent 66; sleep 1.8; }
changer() { reglages; T capture "$D/$1.png"; bouton 2; }
ouvrir() { T adb logcat -c; sh_ am start -n $A/.MainActivity > /dev/null; sleep 6; }
couper() { sh_ input keyevent 111; sleep 1; sh_ am force-stop $A; sleep 1; ouvrir; }
sh_ am force-stop $A; sh_ pm clear $A > /dev/null; ouvrir
sh_ input tap 540 1665; sleep 1; T capture "$D/1-avant.png"
dire "au départ" "$(moteur)" Vulkan
if [ "${2:-}" = accepte ]; then   # sans fermer Glucose, sur la même fenêtre
  sh_ pidof $A > "$D/avant.pid"
  n=2; for vers in Gl Vulkan Gl; do
    changer $n-reglages; dire "sans fermer Glucose, $n" "$(moteur)" $vers; sh_ input keyevent 111; sleep 1.5
    T capture "$D/$n-dessin-$vers.png"; n=$((n + 1))
  done
  dire "le même Glucose" "$(sh_ pidof $A)" "$(cat "$D/avant.pid")"
  couper; dire "relancé sans l'avoir gardé" "$(moteur)" Vulkan; T capture "$D/5-relance.png"
  T adb logcat -d -s Glucose > "$D/journal.txt" 2>&1; exit "$faux"
fi
changer 2-reglages; T capture "$D/3-ne-sait-pas.png"
T adb logcat -d -s Glucose 2>/dev/null | grep -F 'ne sait pas tout dessiner' || { echo "NON  le refus ne se dit pas"; faux=1; }
sh_ input keyevent 111; sleep 1.5; T capture "$D/4-toujours-la.png"
couper; dire "relancé" "$(moteur)" Vulkan; T capture "$D/5-relance.png"
T adb logcat -d -s Glucose > "$D/journal.txt" 2>&1
exit "$faux"
