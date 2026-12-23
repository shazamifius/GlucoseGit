#!/usr/bin/env bash
# **Rejoindre un canevas, n'y rien écrire, être tué** (fiche 528, 🐞 263) : deux vrais Glucose au bureau. A partage un document où
# rien n'est écrit, B le rejoint par le code. Tués net tous les deux, ils doivent revenir dans la salle. Avant, ils l'oubliaient.
#
#   GLUCOSE_EXE=<binaire> bash outils/pilote/essai_rejoint_528.sh <dossier>
#
# Lance et coupe lui-même une salle locale (`npx wrangler dev`, port 8795). Regarder `b-rejoint.png` et `b-revenu.png`.
set -u
D=$1; ICI=$(cd "$(dirname "$0")" && pwd); PORT=8795; RELAIS=http://127.0.0.1:$PORT
export GLUCOSE_EXE
rm -rf "$D"; mkdir -p "$D"
A() { PILOTE_ETAT=/tmp/glucose-pilote-rejoint-a bash "$ICI/piloter.sh" "$@"; }
B() { PILOTE_ETAT=/tmp/glucose-pilote-rejoint-b bash "$ICI/piloter.sh" "$@"; }
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 40); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
revenu() { grep -q "canevas partagé : revenu" "$D/$1/sortie.txt"; }
demarrer() { "$1" demarrer "$D/${1,,}" "$D/$2" GLUCOSE_RELAIS="$RELAIS" GLUCOSE_PERF=1 > /dev/null; sleep 4; }
collaborer() { "$1" ctrlmaj p; sleep 0.8; "$1" taper collaborer; sleep 0.8; "$1" touche Return; sleep 1.5
  for _ in $(seq 1 "$2"); do "$1" touche Tab; sleep 0.3; done; "$1" touche Return; }
# SIGKILL, au seul Glucose de cette maison, par son numéro ; puis son compositeur.
tuer() { local p; for p in $(pgrep -f -- "^$GLUCOSE_EXE( |\$)"); do
  tr '\0' '\n' < "/proc/$p/environ" 2>/dev/null | grep -qx "HOME=$D/${1,,}" && kill -KILL "$p"; done; sleep 1; "$1" arreter; }
setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --inspector-port "$(($3 + 1000))" --persist-to "$4"' \
  _ "$D/relais.pid" "$ICI/../porte" "$PORT" "$D/salle" > "$D/relais.txt" 2>&1 &
trap 'A arreter; B arreter; pkill -s "$(cat "$D/relais.pid")"' EXIT
for _ in $(seq 60); do curl -s -m1 -o /dev/null "$RELAIS" && break; sleep 0.5; done
curl -s -m1 -o /dev/null "$RELAIS" || { echo "la salle locale ne répond pas : $D/relais.txt"; exit 2; }

demarrer A a1 & a=$!; demarrer B b1 & wait $a $!
collaborer A 0; sleep 1.5; A touche Return; sleep 3; A presse-lire > "$D/code.txt"; A capture "$D/a-partage.png"
B presse-ecrire "$(cat "$D/code.txt")"
collaborer B 1; sleep 1.5; B touche Return; sleep 1.5; B touche Return; sleep 4; B touche Escape; sleep 1; B capture "$D/b-rejoint.png"
tuer A 2> /dev/null & a=$!; tuer B 2> /dev/null & wait $a $!
demarrer A a2 & a=$!; demarrer B b2 & wait $a $!
juge "$(attendre revenu a2)" "A, qui a partagé sans rien écrire, tué net, revient dans la salle"
juge "$(attendre revenu b2)" "B, qui a rejoint sans rien écrire, tué net, revient dans la salle"
B capture "$D/b-revenu.png"
exit $faux
