#!/usr/bin/env bash
# **Un téléphone dont la puce se fige par Vulkan** (🐞 483), joué au téléphone virtuel : `GLUCOSE_PUCE` lui donne le nom d'une BXM. Un
# Glucose qui dessinait par Vulkan passe tout seul à autre chose à l'ouverture suivante, et ce qu'on y avait écrit est là. OpenGL y est
# refusé (ANGLE, fiche 591 § 8) : c'est donc le processeur. « Réglages » dit le risque ; Vulkan demandé attend
# l'ouverture suivante (la fenêtre est au processeur), et s'oublie à celle d'après.
# Efface les données de Glucose sur ce téléphone. Trois minutes environ.
#
#   bash outils/android/essai_puce_483.sh <dossier>
set -u
[ $# -ge 1 ] || { sed -n '2,8p' "$0"; exit 2; }
D=$1; mkdir -p "$D"; ICI=$(cd "$(dirname "$0")" && pwd); A=com.glucose.app; faux=0
T() { bash "$ICI/telephone_virtuel.sh" "$@"; }
sh_() { T adb shell "$@" 2>/dev/null | tr -d '\r'; }
journal() { T adb logcat -d -s Glucose 2>/dev/null; }
# La dernière présentation que le journal nomme.
moteur() { journal | grep -oE '\[Glucose\] (carte : .*)|présentation par le processeur' | tail -1 | grep -oE 'Vulkan|Gl\b|processeur' | tail -1 | grep . || echo aucun; }
dire() { if [ "$2" = "$3" ]; then echo "OUI  $1 : $2"; else echo "NON  $1 : $2, attendu $3"; faux=1; fi; }
bouton() { for _ in $(seq "$1"); do sh_ input keyevent 19; sleep 0.3; done; sh_ input keyevent 66; sleep 4; }
reglages() { sh_ input keycombination 113 59 44; sleep 1.2; sh_ input text reglages; sleep 1.2; sh_ input keyevent 66; sleep 1.8; }
ouvrir() { T adb logcat -c; sh_ am start -n $A/.MainActivity > /dev/null; sleep 7; }
couper() { sh_ input keyevent 111; sleep 2; sh_ am force-stop $A; sleep 1; ouvrir; }
T adb root > /dev/null; sleep 2; T adb wait-for-device  # sans quoi `wrap` se refuse
trap 'sh_ "setprop wrap.$A \"\""; sh_ am force-stop $A' EXIT
sh_ "setprop wrap.$A \"\""; sh_ am force-stop $A; sh_ pm clear $A > /dev/null; ouvrir
sh_ input tap 540 1665; sleep 1.5; T capture "$D/1-avant.png"; dire "une autre puce" "$(moteur)" Vulkan
sh_ "setprop wrap.$A 'GLUCOSE_PUCE=PowerVR-B-Series-BXM-8-256'"; couper
dire "la BXM, sans rien toucher" "$(moteur)" processeur; T capture "$D/2-bxm.png"
journal | grep -m1 -F "peut figer l'appareil" || { echo "NON  le refus ne se dit pas"; faux=1; }
avant=$(sh_ pidof $A)
reglages; T capture "$D/3-reglages.png"; bouton 2; T capture "$D/4-promis.png"
dire "Vulkan demandé attend la prochaine ouverture" "$(moteur)" processeur; dire "Glucose n'est pas mort" "$(sh_ pidof $A)" "$avant"
journal > "$D/journal-1.txt"
couper; dire "à l'essai" "$(moteur)" Vulkan; T capture "$D/5-essai.png"; journal > "$D/journal-2.txt"
couper; dire "relancé sans l'avoir gardé" "$(moteur)" processeur; T capture "$D/6-relance.png"
reglages; bouton 2; couper; dire "redemandé" "$(moteur)" Vulkan; avant=$(sh_ pidof $A)
reglages; T capture "$D/7-reglages-essai.png"; bouton 2; dire "« Dessiner comme avant », sans fermer" "$(moteur)" processeur
dire "Glucose est toujours là" "$(sh_ pidof $A)" "$avant"; T capture "$D/8-comme-avant.png"; journal > "$D/journal-3.txt"
exit "$faux"
