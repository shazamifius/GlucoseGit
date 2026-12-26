#!/usr/bin/env bash
# **L'essai du 🐞 378 à deux** : B est entré dans une membrane minimisée d'un canevas partagé ; A, resté dehors, la supprime, puis la
# rend. À l'écran de B, les deux nœuds restent au même point sur les captures 1 à 3 : seul le cadre change. Deux minutes environ.
# A ou B dans une autre version : GLUCOSE_EXE_A, GLUCOSE_EXE_B.
#   GLUCOSE_EXE=<binaire> [PORT=8895] bash outils/pilote/essai_minimisee_partagee_378.sh <dossier neuf>
set -u
D=$1; ICI=$(cd "$(dirname "$0")" && pwd); PORT=${PORT:-8895}; RELAIS=http://127.0.0.1:$PORT; N=/tmp/glucose-pilote-378p-$PORT
[ -e "$D" ] && { echo "$D existe déjà : donner un dossier neuf" >&2; exit 2; }
mkdir -p "$D"
A() { PILOTE_ETAT=$N-a bash "$ICI/piloter.sh" "$@"; }
B() { PILOTE_ETAT=$N-b bash "$ICI/piloter.sh" "$@"; }
palette() { "$1" ctrlmaj p; sleep 0.8; "$1" taper "$2"; sleep 0.8; "$1" touche Return; sleep 1.5; }
choisir() { "$1" ctrl f; sleep 0.8; "$1" taper Cachette; sleep 1; "$1" touche Return; sleep 1.5; }
demarrer() { local v=GLUCOSE_EXE_$1; "$1" demarrer "$D/$1" "$D/s$1" GLUCOSE_EXE="${!v:-$GLUCOSE_EXE}" GLUCOSE_RELAIS="$RELAIS" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > /dev/null; }
setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --inspector-port "$(($3 + 1000))" --persist-to "$4"' \
  _ "$D/relais.pid" "$ICI/../porte" "$PORT" "$D/salle" > "$D/relais.txt" 2>&1 &
trap 'A arreter; B arreter; pkill -s "$(cat "$D/relais.pid")"' EXIT
for _ in $(seq 60); do curl -s -m1 -o /dev/null "$RELAIS" && break; sleep 0.5; done
demarrer A & demarrer B & sleep 6
(A porte lire > /dev/null 2>&1 &); sleep 3; A clic 960 604; sleep 2 # la première demande d'une IA pose sa question : un clic l'accorde
A porte poser-membrane id=m titre=Cachette x=4200 y=300 largeur=1500 hauteur=1200
A porte poser-texte id=a dans=m x=4400 y=600 "Premier nœud, il ne saute pas"
A porte poser-texte id=b dans=m x=5000 y=1000 "Second nœud, lui non plus"
choisir A; palette A "Entrer dans la membrane"; A languette minimiser; sleep 0.4; A presser; A relacher; sleep 1
A porte poser-membrane id=m largeur=500 hauteur=400; A touche Escape; sleep 1; A touche Escape; sleep 0.5
palette A collaborer; A touche Return; sleep 1.5; A touche Return; sleep 3
A presse-lire > "$D/code.txt" 2>/dev/null; A touche Escape
[ -s "$D/code.txt" ] || { A capture "$D/pas-partage.png"; echo "Pas joué : A n'a pas de code"; exit 2; }
B presse-ecrire "$(cat "$D/code.txt")"
palette B collaborer; B touche Tab; sleep 0.3; B touche Return; sleep 1.5; B touche Return; sleep 1.5; B touche Return; sleep 5; B touche Escape; sleep 1
choisir B; palette B "Entrer dans la membrane"; B aller 20 1000; sleep 2; B capture "$D/1-dedans.png"
choisir A; A capture "$D/a-choisie.png"; A touche Delete; sleep 4; A capture "$D/a-supprimee.png"; B capture "$D/2-supprimee.png"
A ctrl z; sleep 4; B capture "$D/3-rendue.png"
