#!/usr/bin/env bash
# **La salle refuse l'ancien code : reste-t-on dehors ?** (🐞 402, fiche 582) Deux vrais Glucose dans un canevas partagé. A l'administre,
# puis le quitte. Le relais perd ses salles, et B, qui n'a que le code « écrire », remplit la salle vide : elle n'a plus d'administrateur,
# et refuse le code de A (403). A rejoint avec le code « écrire » que B lui donne : son ancien code, plus fort, se présente d'abord, est
# refusé, et le donné sert. Chacun reçoit ce que l'autre a écrit, dans le document d'avant.
#
#   GLUCOSE_EXE=<binaire> bash outils/pilote/essai_code_refuse_582.sh <dossier>
#
# `SEUL=oui` (🐞 408) : A n'a pas quitté, il ferme Glucose et le rouvre, et personne ne lui redonne de code. Son code d'administrateur
# contient pourtant celui qui ouvrirait : reste-t-il dehors, et que lui dit l'écran ?
#
# Lance son relais local (`PORT`, 8871). Regarder `a-*.png`.
set -u
D=$1; ICI=$(cd "$(dirname "$0")" && pwd); PORT=${PORT:-8871}; RELAIS=http://127.0.0.1:$PORT
EX=${EXEMPLES:-$ICI/../../target/debug/examples}; export GLUCOSE_EXE
rm -rf "$D"; mkdir -p "$D"
A() { PILOTE_ETAT=/tmp/glucose-pilote-refus-$PORT-a bash "$ICI/piloter.sh" "$@"; }
B() { PILOTE_ETAT=/tmp/glucose-pilote-refus-$PORT-b bash "$ICI/piloter.sh" "$@"; }
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 24); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
porte() { cp "$(ls -t "$D/${1,,}"/state/glucose/brouillons/*.glucose | head -1)" "$D/$1.copie"; "$EX/dire_les_noeuds" "$D/$1.copie" | grep -q "$2"; }
vit() { local c; c=$(cat "/tmp/glucose-pilote-refus-$PORT-${1,,}/compo") && [ -S "$c/glucose-agents.sock" ] && "$1" porte lire >/dev/null 2>&1; }
collaborer() { "$1" ctrlmaj p; sleep 0.8; "$1" taper collaborer; sleep 0.8; "$1" touche Return; sleep 1.5
  for _ in $(seq 1 "$2"); do "$1" touche Tab; sleep 0.3; done; }
demarrer() { "$1" demarrer "$D/${1,,}" "$D/$2" GLUCOSE_RELAIS="$RELAIS" DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part >/dev/null; }
naitre() { demarrer "$1" "${1,,}0"; sleep 4; "$1" touche t; sleep 0.4; "$1" clic 1790 250; sleep 0.8; "$1" taper ne; sleep 0.4
  "$1" touche Escape; sleep 2; "$1" arreter; demarrer "$1" "${1,,}1"; attendre vit "$1" >/dev/null; }
relais() { setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --inspector-port "$(($3 + 1000))" --persist-to "$4"' \
    _ "$D/relais.pid" "$ICI/../porte" "$PORT" "$D/$1" > "$D/relais-$1.txt" 2>&1 &
  for _ in $(seq 60); do curl -s -m1 -o /dev/null "$RELAIS" && break; sleep 0.5; done; }
trap 'exit 143' TERM INT
trap 'A arreter; B arreter; pkill -s "$(cat "$D/relais.pid")"' EXIT
relais salle & naitre A & p=$!; naitre B & wait $p $!; sleep 1
A porte poser-texte publique >/dev/null
collaborer A 0; A touche Return; sleep 1.5; A touche Return; sleep 3; A presse-lire > "$D/code.txt"; A touche Escape
B presse-ecrire "$(cat "$D/code.txt")"
collaborer B 1; B touche Return; sleep 1.5; B touche Return; sleep 1.5; B touche Return; sleep 1.5; B touche Tab; sleep 0.3; B touche Return; sleep 3
B touche Escape; juge "$(attendre porte B publique)" "B a rejoint, avec le code « $(cut -d- -f2 "$D/code.txt") »"

if [ -z "${SEUL:-}" ]; then
  collaborer A "${RANG:-6}"; A capture "$D/a-avant-quitter.png" moitie; A touche Return; sleep 1.5; A capture "$D/a-quitte.png" moitie; A touche Escape
else
  A arreter # avant que la salle ne se vide : resté là, c'est lui qui la remplirait.
fi
[ -n "${VOIR:-}" ] && exit 0
B arreter; pkill -s "$(cat "$D/relais.pid")"; sleep 1; relais salle-neuve
demarrer B b2; attendre vit B >/dev/null; sleep 2; B porte poser-texte deb >/dev/null
if [ -n "${SEUL:-}" ]; then
  demarrer A a2; attendre vit A >/dev/null; A porte poser-texte dea >/dev/null; sleep 6
  A capture "$D/a-seul.png" moitie; collaborer A 0; A capture "$D/a-seul-collaborer.png" moitie; A touche Escape
else
  A porte poser-texte dea >/dev/null; A presse-ecrire "$(cat "$D/code.txt")"
  collaborer A 1; A touche Return; sleep 1.5; A touche Return; sleep 1.5; A capture "$D/a-question.png" moitie; A touche Return; sleep 4; A capture "$D/a-revenu.png" moitie; A touche Escape
fi
juge "$(attendre porte A deb)" "A a ce que B écrit"; juge "$(attendre porte B dea)" "B a ce que A écrit"
juge "$(ls "$D/a/state/glucose/brouillons" | grep -c 'glucose$' | grep -qx 1 && echo oui)" "A n'a qu'un document"
juge "$(grep -h 'canevas partagé' "$D"/a[12]/sortie.txt | grep -q 403 && echo oui)" "la salle a bien refusé son ancien code"
grep -h "canevas partagé" "$D"/a[12]/sortie.txt | tail -8 | cut -c1-200; python3 -I - "$D/a/state/glucose/canevas-partages.json" <<'P'
import re, sys
print("A retient un code :", re.findall(r"glucose-(\w+)-", open(sys.argv[1]).read()))
P
grep -h "panicked" "$D"/*[0-9]/sortie.txt | head -5; exit $faux
