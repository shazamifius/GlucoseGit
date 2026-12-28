#!/usr/bin/env bash
# **Un autre supprime le texte où l'on tape** (🐞 330) : deux vrais Glucose et une salle locale. A partage un texte, B le rejoint et y
# tape sans valider ; A supprime ce texte. B doit continuer dans une carte neuve, à la même place, et A la recevoir.
#
#   GLUCOSE_EXE=<binaire> bash outils/pilote/essai_delogee_330.sh <dossier neuf>
#
# Lance et coupe lui-même la salle (`npx wrangler dev`, port 8815). Une minute environ. Regarder `b-tape.png` et `b-apres.png`. Zoom 1.
set -u
D=$(realpath -m "$1"); ICI=$(cd "$(dirname "$0")" && pwd); PORT=8815; RELAIS=http://127.0.0.1:$PORT
export GLUCOSE_EXE=$(realpath "${GLUCOSE_EXE:?}")
[ -e "$D" ] && { echo "$D existe déjà : un dossier neuf" >&2; exit 2; }
mkdir -p "$D"
A() { PILOTE_ETAT=$D/etat-a bash "$ICI/piloter.sh" "$@"; }
B() { PILOTE_ETAT=$D/etat-b bash "$ICI/piloter.sh" "$@"; }
demarrer() { "$1" demarrer "$D/${1,,}" "$D/$2" GLUCOSE_RELAIS="$RELAIS" > /dev/null 2>&1; sleep 4; }
collaborer() { "$1" ctrlmaj p; sleep 0.8; "$1" taper collaborer; sleep 0.8; "$1" touche Return; sleep 1.5
  for _ in $(seq 1 "$2"); do "$1" touche Tab; sleep 0.3; done; "$1" touche Return; }
curl -s -m1 -o /dev/null "$RELAIS" && { echo "le port $PORT est pris"; exit 2; }
setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --inspector-port "$(($3 + 1000))" --persist-to "$4"' \
  _ "$D/relais.pid" "$ICI/../porte" "$PORT" "$D/salle" > "$D/relais.txt" 2>&1 &
trap 'A arreter; B arreter; pkill -s "$(cat "$D/relais.pid")"' EXIT
demarrer A a1 & a=$!; demarrer B b1 & wait $a $!
for _ in $(seq 60); do curl -s -m1 -o /dev/null "$RELAIS" && break; sleep 0.5; done
curl -s -m1 -o /dev/null "$RELAIS" || { echo "la salle locale ne répond pas : $D/relais.txt"; exit 2; }

A aller 100 700; A ctrl 0; sleep 0.8
A porte lire > /dev/null 2>&1; sleep 1; A touche Tab; sleep 0.2; A touche Return; sleep 1   # la question de la porte : Autoriser
BIENVENUE=$(A porte lire | python3 -I -c 'import json,sys; print(json.load(sys.stdin)["noeuds"][0]["id"])')
A porte retirer ids="$BIENVENUE" > /dev/null; A porte poser-texte id=c1 x=0 y=0 texte="avant" > /dev/null; sleep 0.6
collaborer A 0; sleep 1.5; A touche Return; sleep 3; A presse-lire > "$D/code.txt"; A touche Escape; A capture "$D/a-partage.png" moitie
B presse-ecrire "$(cat "$D/code.txt")"
collaborer B 1; sleep 1.5; B touche Return; sleep 1.5; B touche Return; sleep 4; B touche Escape; B aller 100 700; sleep 0.3; B ctrl 0; sleep 0.8
read -r x y <<< "${OU:-146 556}"   # le texte, chez B, à 1920 × 1080
B capture "$D/b-rejoint.png" moitie
B double "$x" "$y"; sleep 0.8; B touche End; B taper " dix minutes de note"; sleep 0.8; B capture "$D/b-tape.png" moitie
A porte retirer ids=c1 > "$D/retirer.txt" 2>&1; sleep 2; B capture "$D/b-apres.png" moitie
B taper " et la suite"; sleep 0.6; B touche Escape; sleep 0.5; B touche Escape; sleep 2
A capture "$D/a-apres.png" moitie
A porte lire niveau=complet | python3 -I -c 'import json, sys
t = [n.get("texte", "") for n in json.load(sys.stdin)["noeuds"]]
bon = any("dix minutes de note et la suite" in x for x in t)
print("OUI  le texte de B a survécu, chez A aussi" if bon else "PERDU", t); sys.exit(not bon)'
