#!/usr/bin/env bash
# **Refusé, on reprend la salle** (🐞 398, fiche 616) : deux vrais Glucose dans un canevas partagé, et une salle qui, une fois B
# entré, refuse tout ce qu'il écrit alors que son code le permet (une copie de `outils/porte`, changée d'une ligne). B écrit
# « refuse » ; il disparaît de chez lui, l'écran le dit, sa Time Machine le garde ; A continue d'écrire, et B le reçoit.
# Regarder les captures.
#
#   GLUCOSE_EXE=<binaire> DIRE=<dossier des exemples compilés> bash outils/pilote/essai_refus_398.sh <dossier neuf>
#
# `PORTS=8931` : à côté d'un autre essai.
set -u
D=$(realpath -m "$1"); ICI=$(cd "$(dirname "$0")" && pwd); [ -e "$D" ] && { echo "$D existe déjà : un dossier neuf" >&2; exit 2; }
mkdir -p "$D"; export GLUCOSE_EXE
PORT=${PORTS:-8891}; RELAIS=http://127.0.0.1:$PORT
A() { PILOTE_ETAT=/tmp/glucose-pilote-398-$PORT-a bash "$ICI/piloter.sh" "$@"; }
B() { PILOTE_ETAT=/tmp/glucose-pilote-398-$PORT-b bash "$ICI/piloter.sh" "$@"; }
DIRE=${DIRE:-$ICI/../../target/debug/examples}
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 24); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
collaborer() { "$1" ctrlmaj p; sleep 0.8; "$1" taper collaborer; sleep 0.8; "$1" touche Return; sleep 1.5
  for _ in $(seq 1 "$2"); do "$1" touche Tab; sleep 0.3; done; "$1" touche Return; }
demarrer() { "$1" demarrer "$D/${1,,}" "$D/${1,,}1" GLUCOSE_RELAIS="$RELAIS" DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part \
  > /dev/null 2>&1; sleep 4; }
noeuds() { local c="$D/$1.copie"; cp "$(ls -t "$D/${1,,}"/state/glucose/brouillons/*.glucose | head -1)" "$c" && "$DIRE/dire_les_noeuds" "$c" ${2:-}; }
porte_les() { noeuds "$1" 2>/dev/null | grep -q "$2"; }
n_a_pas() { ! porte_les "$1" "$2"; }
textes() { noeuds "$1" 2>/dev/null | grep -oE '(id: "[^"]*"|text: (Some\()?"[^"]*")' | sort; }
pareils() { [ "$(textes A)" = "$(textes B)" ]; }
curl -s -m1 -o /dev/null "$RELAIS" && { echo "le port $PORT est pris" >&2; exit 2; }
cp -r "$ICI/../porte" "$D/porte"
sed -i 's/if (!ecrivain) return dire(/if (!ecrivain || !ws.deserializeAttachment()?.admin) return dire(/' "$D/porte/src/salle.js"
cmp -s "$ICI/../porte/src/salle.js" "$D/porte/src/salle.js" && { echo "la salle n'a pas changé : revoir la ligne" >&2; exit 2; }
trap 'exit 143' TERM INT
trap 'A arreter; B arreter; pkill -s "$(cat "$D/relais.pid")"' EXIT
setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --inspector-port "$(($3 + 1000))" --persist-to "$4"' \
  _ "$D/relais.pid" "$D/porte" "$PORT" "$D/salle" > "$D/relais.txt" 2>&1 &
for _ in $(seq 60); do curl -s -m1 -o /dev/null "$RELAIS" && break; sleep 0.5; done
demarrer A & a=$!; demarrer B & wait $a $!

A aller 100 700; A ctrl 0; sleep 0.8
A porte lire > /dev/null 2>&1; sleep 1; A touche Return; sleep 1   # la question de la porte : Autoriser
BIENVENUE=$(A porte lire | python3 -I -c 'import json,sys; print(json.load(sys.stdin)["noeuds"][0]["id"])')
A porte retirer ids="$BIENVENUE" > /dev/null
for i in 1 2; do A porte poser-texte id=c$i x=0 y=$((i * 300)) texte="avant$i" > /dev/null; done; sleep 0.6
collaborer A 0; sleep 1.5; A touche Return; sleep 3; A presse-lire > "$D/code.txt"; A touche Escape
B presse-ecrire "$(cat "$D/code.txt")"
collaborer B 1; sleep 1.5; B touche Return; sleep 1.5; B touche Return; sleep 4; B touche Escape; B aller 100 700; sleep 0.3; B ctrl 0; sleep 0.8
juge "$(attendre porte_les B '"avant2"')" "B a rejoint"
B capture "$D/b-0.png" moitie
# Dans un bloc qui existe : poser un bloc neuf suffit à se faire refuser, encore vide, et les lettres arrivent après.
B double 245 855; sleep 0.5; B ctrl a; sleep 0.2; B taper refuse; B touche Escape
for i in 1 2 3 4 5 6; do sleep 0.7; B capture "$D/b-refus-$i.png" moitie; done
juge "$(grep -q 'la salle refuse : ce code ne fait que lire' "$D/b1/sortie.txt" && echo oui || echo non)" "la salle a refusé"
juge "$(attendre n_a_pas B '"refuse"')" "ce que la salle a refusé n'est plus chez B"
juge "$(n_a_pas A '"refuse"' && echo oui || echo non)" "ni chez A"
A porte poser-texte id=c5 x=0 y=1500 texte="apres le refus" > /dev/null
juge "$(attendre porte_les B 'apres le refus')" "B reçoit encore ce que A écrit"
B touche t; sleep 0.4; B clic 1500 500; sleep 1; B taper encore; B touche Escape; sleep 1.5; B capture "$D/b-encore.png" moitie
juge "$(n_a_pas B '"encore"' && echo oui || echo non)" "B ne fait plus que regarder"
juge "$(attendre pareils)" "les deux documents sont pareils"
juge "$(for r in $(seq 1 40); do noeuds B "$r" 2>/dev/null | grep -q '"refuse"' && { echo oui; break; }; done | grep . || echo non)" "la Time Machine de B garde ses mots"
# Il reprend ses mots, sans rien rendre aux autres : ce moment-là sur la réglette, le nœud, copier, un document à lui, coller.
noeuds B > /dev/null; TOTAL=$("$DIRE/dire_les_gestes" "$D/B.copie" | wc -l); RANG=0
for r in $(seq 1 "$TOTAL"); do noeuds B "$r" 2>/dev/null | grep -q '"refuse"' && RANG=$r; done
B presse-ecrire rien
B ctrl h; sleep 1.5; B clic $((14 + 296 * RANG / TOTAL)) 152; sleep 1.2; B capture "$D/b-passe.png" moitie
B clic 245 855; sleep 0.8; B ctrl c; sleep 0.8; B capture "$D/b-copie.png" moitie
juge "$(B presse-lire | grep -q refuse && echo oui || echo non)" "B a copié ses mots depuis le passé (geste $RANG sur $TOTAL)"
B touche Escape; sleep 0.8; B ctrl h; sleep 0.8; B ctrl n; sleep 1.5
B touche Tab; sleep 0.3; B touche Return; sleep 2   # Glucose demande d'abord : « Ne pas enregistrer »
B clic 900 500; sleep 0.4; B ctrl v; sleep 2.5; B capture "$D/b-document-a-lui.png" moitie
juge "$(attendre porte_les B 'refuse')" "et les a collés dans un document à lui"
juge "$(n_a_pas A '"refuse"' && echo oui || echo non)" "rien n'en est parti chez A"
textes A > "$D/a-textes.txt"; textes B > "$D/b-textes.txt"
grep -h "panicked" "$D"/*1/sortie.txt | head -5
exit $faux
