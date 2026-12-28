#!/usr/bin/env bash
# **Rouvrir un canevas partagé ne redemande que la suite** : deux vrais Glucose dans un canevas, un mandataire qui compte ce que le
# relais envoie à B. A écrit cent textes ; B ferme, A en écrit un, B rouvre : il reçoit ce texte, pas les cent. Puis sa copie
# des lettres est effacée : B reçoit tout de nouveau, et rien ne manque. Une minute et demie environ.
#
#   GLUCOSE_EXE=<binaire> [PORT=8871] bash outils/pilote/essai_rouvrir_570.sh <dossier neuf>
set -u
D=$1; ICI=$(cd "$(dirname "$0")" && pwd); PORT=${PORT:-8871}; COMPTE=$((PORT + 1)); N=/tmp/glucose-pilote-570-$PORT
export GLUCOSE_EXE
[ -e "$D" ] && { echo "$D existe déjà : donner un dossier neuf" >&2; exit 2; }
mkdir -p "$D"
A() { PILOTE_ETAT=$N-a bash "$ICI/piloter.sh" "$@"; }
B() { PILOTE_ETAT=$N-b bash "$ICI/piloter.sh" "$@"; }
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 40); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
b_a() { grep -aqs "$1" "$D"/B/state/glucose/brouillons/*.glucose; }
palette() { "$1" ctrlmaj p; sleep 0.8; "$1" taper "$2"; sleep 0.8; "$1" touche Return; sleep 1.5; }
demarrer() { "$1" demarrer "$D/$1" "$D/$2" GLUCOSE_RELAIS="http://127.0.0.1:$3" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > /dev/null; }
# Le SIGTERM de la relance, au seul Glucose de B ; puis son compositeur.
arreter_b() { local p; for p in $(pgrep -f -- "^$GLUCOSE_EXE( |\$)"); do
  tr '\0' '\n' < "/proc/$p/environ" 2>/dev/null | grep -qx "HOME=$D/B" && kill -TERM "$p"; done; sleep 2; B arreter; }
recu() { cat "$D/recu.txt"; }
setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --inspector-port "$(($3 + 1000))" --persist-to "$4"' \
  _ "$D/relais.pid" "$ICI/../porte" "$PORT" "$D/salle" > "$D/relais.txt" 2>&1 &
python3 -I "$ICI/mandataire_compteur.py" "$COMPTE" "$PORT" "$D/recu.txt" & compteur=$!
trap 'A arreter; B arreter; kill $compteur; pkill -s "$(cat "$D/relais.pid")"' EXIT
for _ in $(seq 60); do curl -s -m1 -o /dev/null "http://127.0.0.1:$PORT" && break; sleep 0.5; done
demarrer A sA "$PORT" & demarrer B sB1 "$COMPTE" & sleep 6
(A porte lire > /dev/null 2>&1 &); sleep 3; A touche Tab; sleep 0.2; A touche Return; sleep 1   # la question de la porte : Autoriser
A porte poser-texte id=t0 x=0 y=0 "premier" > /dev/null
palette A collaborer; A touche Return; sleep 1.5; A touche Return; sleep 3
A presse-lire > "$D/code.txt" 2>/dev/null; A touche Escape
[ -s "$D/code.txt" ] || { A capture "$D/pas-partage.png"; echo "Pas joué : A n'a pas de code"; exit 2; }
B presse-ecrire "$(cat "$D/code.txt")"
palette B collaborer; B touche Tab; sleep 0.3; B touche Return; sleep 1.5; B touche Return; sleep 1.5; B touche Return; sleep 4; B touche Escape
long=$(python3 -I -c 'import random; r = random.Random(570); print(" ".join("".join(r.choices("abcdefghijklmnopqrstuvwxyz", k=7)) for _ in range(400)))')
for i in $(seq 100); do A porte poser-texte id="t$i" x=$((500 * (i % 10))) y=$((600 + 900 * (i / 10))) "texte$i. $long" > /dev/null; done
juge "$(attendre b_a texte100)" "B a les cent textes"
tout=$(recu); arreter_b
A porte poser-texte id=neuf x=0 y=-900 "ecritpendantlabsence" > /dev/null; sleep 1
avant=$(recu); demarrer B sB2 "$COMPTE"; juge "$(attendre b_a ecritpendantlabsence)" "B rouvre et reçoit ce qu'il a manqué"
sleep 2; suite=$(($(recu) - avant)); arreter_b
copies=$(find "$D/B/cache" -type d -name "lettres-*"); [ -n "$copies" ] && ls -la "$copies" > "$D/copies.txt"
[ -n "$copies" ] && find "$copies" -type f -delete   # la maison de l'essai, jamais la sienne
A porte poser-texte id=neuf2 x=600 y=-900 "ecritapreslaperte" > /dev/null; sleep 1
avant=$(recu); demarrer B sB3 "$COMPTE"; juge "$(attendre b_a ecritapreslaperte)" "sans sa copie, B reçoit aussi ce qu'il a manqué"
sleep 2; entier=$(($(recu) - avant)); B capture "$D/b.png"
echo "reçu par B, en octets : $tout en rejoignant et pendant les cent textes, $suite en rouvrant, $entier sans sa copie"
juge "$([ $((suite * 10)) -lt "$entier" ] && echo oui || echo non)" "rouvrir reçoit moins du dixième de tout"
exit $faux
