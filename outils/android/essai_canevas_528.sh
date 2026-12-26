#!/usr/bin/env bash
# **Le nom validé par Entrée, le canevas rejoint, l'endroit regardé, au téléphone virtuel** (fiche 528, 🐞 262, 263, 266).
# La touche Entrée du clavier garde le nom proposé ; un canevas partagé sans rien y écrire, tué, revient dans sa salle ;
# le même, rejoint par son code, aussi ; tué derrière une autre application, il se rouvre là où on le regardait.
# Lance et coupe lui-même une salle locale (`npx wrangler dev`, port 8793, ou SALLE_PORT). Efface les données de Glucose sur ce téléphone.
# Une application publiée ne prend pas de réglage au lancement : `EN_LIGNE=1` l'essaie par le vrai relais, dans une salle neuve.
#
#   GLUCOSE_TELEPHONE=… [GLUCOSE_ANDROID=…] bash outils/android/essai_canevas_528.sh <dossier>
set -u
[ $# -eq 1 ] && [ -n "${GLUCOSE_TELEPHONE:-}" ] || { sed -n '2,9p' "$0"; exit 2; }
D=$1; mkdir -p "$D/salle"; ICI=$(cd "$(dirname "$0")" && pwd); PORT=${SALLE_PORT:-8793}; A=com.glucose.app
T() { bash "$ICI/telephone_virtuel.sh" "$@"; }
sh_() { T adb shell "$@" 2>/dev/null | tr -d '\r'; }
F=/data/data/$A/files/glucose
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 30); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
dit() { T adb logcat -d -s Glucose 2>/dev/null | grep -q "$1"; }
nomme() { sh_ cat $F/identite.txt | grep -q choisie; }
lance() { T adb logcat -c; sh_ am start -n $A/.MainActivity > /dev/null; attendre dit 'fenetre :' > /dev/null; sleep 2; }
tuer() { sh_ am force-stop $A; }
# Par le clavier (Ctrl+Maj+P) : la place de la palette dans le menu change avec lui.
collaborer() { sh_ input keycombination 113 59 44; sleep 1.2; sh_ input text collaborer; sleep 1.2; sh_ input keyevent 66; sleep 1.8; }
entree() { sh_ input tap 985 2220; }

if [ -z "${EN_LIGNE:-}" ]; then
# Dans sa propre session : la couper ne touche qu'elle.
setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --inspector-port "$(($3 + 1000))" --persist-to "$4"' \
  _ "$D/relais.pid" "$ICI/../porte" "$PORT" "$D/salle" > "$D/relais.txt" 2>&1 &
fi
# Le réglage du lancement s'efface aussi : resté sur le téléphone, il fait planter en boucle l'application publiée.
trap '[ -n "${EN_LIGNE:-}" ] || pkill -s "$(cat "$D/relais.pid")"; sh_ "setprop wrap.$A \"\""' EXIT
[ -n "${EN_LIGNE:-}" ] || for _ in $(seq 60); do curl -s -m1 -o /dev/null http://127.0.0.1:$PORT && break; sleep 0.5; done
[ -n "${EN_LIGNE:-}" ] || curl -s -m1 -o /dev/null http://127.0.0.1:$PORT || { echo "la salle locale ne répond pas : $D/relais.txt"; exit 2; }
T adb root > /dev/null; sleep 3; T adb wait-for-device
tuer; sh_ pm clear $A > /dev/null
# Une salle sans https ne se rejoint que sur son propre appareil : son port se prête au téléphone.
[ -n "${EN_LIGNE:-}" ] || { T adb reverse tcp:$PORT tcp:$PORT > /dev/null; sh_ "setprop wrap.$A 'GLUCOSE_RELAIS=http://127.0.0.1:$PORT'"; }
lance; sh_ input tap 540 1665; sleep 1

collaborer; sh_ input tap 540 1232; sleep 2.5; T capture "$D/nom.png"; entree
juge "$(attendre nomme)" "Entrée garde le nom proposé"
sleep 4; tuer; lance
juge "$(attendre dit 'revient dans sa salle')" "partagé, rien d'écrit, tué : il revient dans sa salle"

tuer; sh_ rm -rf $F/brouillons $F/canevas-partages.json; lance
collaborer; sh_ input tap 540 1358; sleep 2.5; entree; sleep 4; tuer; lance
juge "$(attendre dit 'revient dans sa salle')" "rejoint, rien d'écrit, tué : il revient dans sa salle"
juge "$(attendre dit 'revenu au n')" "la salle l'a repris"

sh_ input swipe 540 1500 300 900 400; sleep 2; T capture "$D/avant.png"
sh_ input keyevent 3; sleep 2; sh_ am kill $A; sleep 1; lance; attendre dit 'revenu au n' > /dev/null; sleep 9
T capture "$D/apres.png"
echo "À regarder : avant.png et apres.png montrent le même endroit"
exit $faux
