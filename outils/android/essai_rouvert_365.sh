#!/usr/bin/env bash
# **Un document partagé, rouvert ou repris, est dans sa salle, au téléphone virtuel** (fiche 589, 🐞 365). Il partage, ouvre
# un document neuf, rouvre le sien et y écrit ; puis il met Glucose de côté, le reprend, et y écrit encore. Chaque fois, la
# salle confirme : le numéro que le souvenir retient monte. Lance et coupe une salle locale. Efface les données de Glucose
# sur ce téléphone. Une minute environ.
#
#   GLUCOSE_TELEPHONE=… bash outils/android/essai_rouvert_365.sh <dossier>
set -u
[ $# -eq 1 ] && [ -n "${GLUCOSE_TELEPHONE:-}" ] || { sed -n '2,7p' "$0"; exit 2; }
D=$1; mkdir -p "$D/salle"; ICI=$(cd "$(dirname "$0")" && pwd); PORT=${SALLE_PORT:-8793}; A=com.glucose.app
T() { bash "$ICI/telephone_virtuel.sh" "$@"; }
sh_() { T adb shell "$@" 2>/dev/null | tr -d '\r'; }
F=/data/data/$A/files/glucose
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 30); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
dit() { T adb logcat -d -s Glucose 2>/dev/null | grep -q "$1"; }
retenu() { sh_ cat $F/canevas-partages.json | grep -oE '"retenu": ?[0-9]+' | grep -oE '[0-9]+' | sort -n | tail -1; }
monte() { local n; n=$(retenu); [ "${n:-0}" -gt "${1:-0}" ]; }
ecrire() { sh_ "input tap 540 $2; input tap 540 $2"; sleep 1.2; sh_ input tap 150 210; sleep 1; sh_ input text "$1"; sleep 0.8
  sh_ input keyevent 111; sleep 0.6; sh_ input keyevent 111; }

# Dans sa propre session : la couper ne touche qu'elle.
setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --inspector-port "$(($3 + 1000))" --persist-to "$4"' \
  _ "$D/relais.pid" "$ICI/../porte" "$PORT" "$D/salle" > "$D/relais.txt" 2>&1 &
trap 'pkill -s "$(cat "$D/relais.pid")"; sh_ am force-stop $A; sh_ "setprop wrap.$A \"\""' EXIT
for _ in $(seq 60); do curl -s -m1 -o /dev/null http://127.0.0.1:$PORT && break; sleep 0.5; done
curl -s -m1 -o /dev/null http://127.0.0.1:$PORT || { echo "la salle locale ne répond pas : $D/relais.txt"; exit 2; }
T adb root > /dev/null; sleep 2; T adb wait-for-device
sh_ am force-stop $A; sh_ pm clear $A > /dev/null
T adb reverse tcp:$PORT tcp:$PORT > /dev/null; sh_ "setprop wrap.$A 'GLUCOSE_RELAIS=http://127.0.0.1:$PORT'"
T adb logcat -c; sh_ am start -n $A/.MainActivity > /dev/null; attendre dit 'fenetre :' > /dev/null; sleep 2
sh_ input tap 540 1665; sleep 1

sh_ input keycombination 113 59 44; sleep 1.2; sh_ input text collaborer; sleep 1.2; sh_ input keyevent 66; sleep 1.8
sh_ input keyevent 66; sleep 2.5
sh_ input tap 540 1032 # « Garder » : Entrée d'un clavier physique vide le nom proposé.
[ "$(attendre monte 0)" = oui ] || { echo "Pas jouée : rien n'est partagé"; T capture "$D/pas.png"; exit 2; }
sh_ input keyevent 111; sleep 1

sh_ input keycombination 113 42; sleep 1.5; sh_ input keyevent 66; sleep 2; T capture "$D/neuf.png" # « Créer »
sh_ input keycombination 113 43; sleep 1.5; sh_ input keyevent 66 # le seul document de la liste
juge "$(attendre dit 'revenu au n')" "rouvert sans relancer Glucose : il revient dans sa salle"
avant=$(retenu); ecrire revenu 1500
juge "$(attendre monte "$avant")" "la salle reçoit ce qu'il écrit ensuite"; T capture "$D/rouvert.png"

sh_ input keyevent 3; sleep "${COTE:-10}"; sh_ am start -n $A/.MainActivity > /dev/null; sleep 3
avant=$(retenu); ecrire repris 1800
juge "$(attendre monte "$avant")" "mis de côté puis repris : la salle le reçoit encore"; T capture "$D/repris.png"
exit $faux
