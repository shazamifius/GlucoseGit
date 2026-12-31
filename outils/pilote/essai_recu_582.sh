#!/usr/bin/env bash
# **Ce qu'un Glucose a reçu n'est jamais pris pour écrit de sa main** (🐞 582, fiche 729) : deux vrais Glucose dans un canevas partagé.
# L'IA d'A écrit « 15 h » dans « c2 » ; B le reçoit, l'écrit dans son fichier, et meurt (`kill -9`) avant d'avoir noté qu'il l'avait :
# son souvenir de la salle est remis à ce qu'il était juste avant. A récrit « 16 h ». B revient : « c2 » n'est qu'une fois, sans copie.
# Avant la réparation, « 15 h » se posait à côté, sous le nom de B : `ATTENDU=copie` le juge ainsi.
#
# `DERRIERE=1` : rien n'est remis. B est seulement laissé sans rien faire après la lettre ; son souvenir doit l'avoir notée de lui-même.
#
#   GLUCOSE_EXE=<binaire> bash outils/pilote/essai_recu_582.sh <dossier neuf>
#
# `DIRE` : le dossier de l'exemple `dire_les_noeuds` compilé. `PORTS=8951` : à côté d'un autre essai.
set -u
D=$(realpath -m "$1"); ICI=$(cd "$(dirname "$0")" && pwd); [ -e "$D" ] && { echo "$D existe déjà : un dossier neuf" >&2; exit 2; }
mkdir -p "$D"; export GLUCOSE_EXE
PORT=${PORTS:-8951}; RELAIS=http://127.0.0.1:$PORT
A() { PILOTE_ETAT=/tmp/glucose-pilote-582-$PORT-a bash "$ICI/piloter.sh" "$@"; }
B() { PILOTE_ETAT=/tmp/glucose-pilote-582-$PORT-b bash "$ICI/piloter.sh" "$@"; }
DIRE=${DIRE:-$ICI/../../target/debug/examples}
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 40); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
collaborer() { "$1" ctrlmaj p; sleep 0.8; "$1" taper collaborer; sleep 0.8; "$1" touche Return; sleep 1.5
  for _ in $(seq 1 "$2"); do "$1" touche Tab; sleep 0.3; done; "$1" touche Return; }
demarrer() { "$1" demarrer "$D/${1,,}" "$D/$2" GLUCOSE_RELAIS="$RELAIS" DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > /dev/null 2>&1; sleep 4; }
noeuds() { local c="$D/$1.copie"; cp "$(ls -t "$D/${1,,}"/state/glucose/brouillons/*.glucose | head -1)" "$c" && "$DIRE/dire_les_noeuds" "$c"; }
porte_les() { noeuds "$1" 2>/dev/null | grep -q "$2"; }
textes() { noeuds "$1" 2>/dev/null | grep -oE 'text: (Some\()?"[^"]*"' | sort; }
pareils() { [ -n "$(textes A)" ] && [ "$(textes A)" = "$(textes B)" ]; }
curl -s -m1 -o /dev/null "$RELAIS" && { echo "le port $PORT est pris" >&2; exit 2; }
trap 'exit 143' TERM INT
trap 'A arreter; B arreter; pkill -s "$(cat "$D/relais.pid")"' EXIT
setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --inspector-port "$(($3 + 1000))" --persist-to "$4"' \
  _ "$D/relais.pid" "$ICI/../porte" "$PORT" "$D/salle" > "$D/relais.txt" 2>&1 &
for _ in $(seq 60); do curl -s -m1 -o /dev/null "$RELAIS" && break; sleep 0.5; done
demarrer A a1 & a=$!; demarrer B b1 & wait $a $!

A aller 100 700; A ctrl 0; sleep 0.8
for _ in $(seq 10); do A porte lire > /dev/null 2>&1 && break; sleep 1; A touche Tab; sleep 0.3; A touche Return; sleep 1; done
BIENVENUE=$(A porte lire | python3 -I -c 'import json,sys; print(json.load(sys.stdin)["noeuds"][0]["id"])')
A porte retirer ids="$BIENVENUE" > /dev/null
A porte poser-texte id=c2 x=0 y=0 texte="14 h" > /dev/null; sleep 0.6
collaborer A 0; sleep 1.5; A touche Return
code() { A presse-lire > "$D/code.txt" 2>/dev/null; [ -s "$D/code.txt" ]; }
juge "$(attendre code)" "A partage, et copie le code"; A touche Escape
B presse-ecrire "$(cat "$D/code.txt")"
collaborer B 1; sleep 1.5; B touche Return; sleep 1.5; B touche Return; sleep 4; B touche Escape
juge "$(attendre porte_les B '"14 h"')" "B a rejoint"; sleep 4

SOUVENIR=$D/b/state/glucose/canevas-partages.json; cp "$SOUVENIR" "$D/avant.json"
A porte ecrire id=c2 texte="15 h" > /dev/null
juge "$(attendre porte_les B '"15 h"')" "B a reçu « 15 h », et son fichier l'a"; sleep 3
juge "$(cmp -s "$SOUVENIR" "$D/avant.json" && echo non || echo oui)" "B l'a noté sans qu'on y touche"
cp "$SOUVENIR" "$D/apres.json"
P=$(pgrep -f "^$GLUCOSE_EXE" | while read -r p; do tr '\0' '\n' < "/proc/$p/environ" 2>/dev/null | grep -q "$D/b/" && echo "$p"; done | head -1)
kill -9 "$P"; sleep 1; B arreter > /dev/null 2>&1
[ -n "${DERRIERE:-}" ] || cp "$D/avant.json" "$SOUVENIR"
A porte ecrire id=c2 texte="16 h" > /dev/null; sleep 1
demarrer B b2; juge "$(attendre porte_les B '"16 h"')" "B est revenu dans la salle"
sleep 3; juge "$(attendre pareils)" "les deux documents sont pareils"
B capture "$D/b-apres.png" moitie
copie=$(porte_les A '"15 h"' && echo oui || echo non)
if [ "${ATTENDU:-une}" = copie ]; then juge "$copie" "« 15 h » est posé à côté"
else juge "$([ "$copie" = non ] && echo oui || echo non)" "aucune copie de « 15 h »"; fi
textes A; grep -h "panicked" "$D"/*[12]/sortie.txt | head -5
exit $faux
