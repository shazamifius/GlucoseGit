#!/usr/bin/env bash
# **Deux personnes récrivent le même texte sans se voir** (🐞 566) : deux vrais Glucose dans un canevas partagé. A perd le réseau et
# écrit dans « t » ; B, relié, y écrit plus tard ; A revient. Aucune des deux versions ne doit avoir disparu de l'écran, chez aucun.
#
#   GLUCOSE_EXE=<binaire> [MODE=ouvert|ferme] bash outils/pilote/essai_deux_textes_566.sh <dossier neuf>
#
# `ouvert` : A garde Glucose ouvert pendant la coupure ; `ferme` : A le ferme et le rouvre sans réseau avant d'écrire. `PORTS=8961` :
# les deux à côté l'un de l'autre. `DIRE` : le dossier de l'exemple `dire_les_noeuds` compilé. Regarder les captures : ce que chacun lit.
set -u
D=$(realpath -m "$1"); ICI=$(cd "$(dirname "$0")" && pwd); [ -e "$D" ] && { echo "$D existe déjà : un dossier neuf" >&2; exit 2; }
mkdir -p "$D"; export GLUCOSE_EXE
PORT=${PORTS:-8961}; RELAIS=http://127.0.0.1:$PORT; LIGNE=$((PORT + 1))
A() { PILOTE_ETAT=/tmp/glucose-pilote-566-$PORT-a bash "$ICI/piloter.sh" "$@"; }
B() { PILOTE_ETAT=/tmp/glucose-pilote-566-$PORT-b bash "$ICI/piloter.sh" "$@"; }
DIRE=${DIRE:-$ICI/../../target/debug/examples}
faux=0; LA=
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 40); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
collaborer() { "$1" ctrlmaj p; sleep 0.8; "$1" taper collaborer; sleep 0.8; "$1" touche Return; sleep 1.5
  for _ in $(seq 1 "$2"); do "$1" touche Tab; sleep 0.3; done; "$1" touche Return; }
demarrer() { local r=$RELAIS; [ "$1" = A ] && r=http://127.0.0.1:$LIGNE   # A passe par une ligne qui se coupe.
  "$1" demarrer "$D/${1,,}" "$D/$2" GLUCOSE_RELAIS="$r" DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > /dev/null 2>&1; sleep 4; }
ligne() { echo 0 > "$D/ligne"; python3 -I "$ICI/mandataire_tard.py" "$LIGNE" "$PORT" "$D/ligne" & LA=$!; }
noeuds() { local c="$D/$1.copie"; cp "$(ls -t "$D/${1,,}"/state/glucose/brouillons/*.glucose | head -1)" "$c" && "$DIRE/dire_les_noeuds" "$c"; }
porte_les() { noeuds "$1" 2>/dev/null | grep -q "$2"; }
textes() { noeuds "$1" 2>/dev/null | grep -oE '(id: "[^"]*"|text: (Some\()?"[^"]*")' | sort; }
pareils() { [ -n "$(textes A)" ] && [ "$(textes A)" = "$(textes B)" ]; }
curl -s -m1 -o /dev/null "$RELAIS" && { echo "le port $PORT est pris" >&2; exit 2; }
trap 'exit 143' TERM INT
trap 'A arreter; B arreter; pkill -s "$(cat "$D/relais.pid")"; kill $LA' EXIT
setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --inspector-port "$(($3 + 1000))" --persist-to "$4"' \
  _ "$D/relais.pid" "$ICI/../porte" "$PORT" "$D/salle" > "$D/relais.txt" 2>&1 &
for _ in $(seq 60); do curl -s -m1 -o /dev/null "$RELAIS" && break; sleep 0.5; done
ligne; demarrer A a1 & a=$!; demarrer B b1 & wait $a $!

A aller 100 700; A ctrl 0; sleep 0.8
# La question de la porte : Autoriser. Venue seule, elle ne prend « Entrée » qu'après un choix ; une machine occupée la montre plus tard.
for _ in $(seq 10); do A porte lire > /dev/null 2>&1 && break; sleep 1; A touche Tab; sleep 0.3; A touche Return; sleep 1; done
BIENVENUE=$(A porte lire | python3 -I -c 'import json,sys; print(json.load(sys.stdin)["noeuds"][0]["id"])')
A porte retirer ids="$BIENVENUE" > /dev/null
A porte poser-texte id=t x=0 y=0 texte="avant" > /dev/null; sleep 0.6
collaborer A 0; sleep 1.5; A touche Return
code() { A presse-lire > "$D/code.txt" 2>/dev/null; [ -s "$D/code.txt" ]; }
juge "$(attendre code)" "A partage, et copie le code"; A touche Escape
B presse-ecrire "$(cat "$D/code.txt")"
collaborer B 1; sleep 1.5; B touche Return; sleep 1.5; B touche Return; sleep 4; B touche Escape; B aller 100 700; sleep 0.3; B ctrl 0; sleep 0.8
juge "$(attendre porte_les B '"avant"')" "B a rejoint"; sleep 4

ecrit() { "$1" ctrl a; sleep 0.4; "$1" touche Return; sleep 0.6; "$1" ctrl End; sleep 0.2; "$1" taper "$2"; sleep 0.4; "$1" touche Escape; sleep 0.4; "$1" touche Escape; }
if [ "${MODE:-ouvert}" = ferme ]; then A arreter; sleep 1; fi
kill "$LA"; wait "$LA" 2>/dev/null
[ "${MODE:-ouvert}" = ferme ] && { demarrer A a2; A aller 100 700; A ctrl 0; sleep 0.8; }
ecrit A " puis A"; juge "$(attendre porte_les A 'avant puis A')" "A, sans réseau, a écrit"; A capture "$D/a-coupe.png" moitie
ecrit B " puis B"; juge "$(attendre porte_les B 'avant puis B')" "B, relié, a écrit plus tard"
ligne
for _ in $(seq 60); do porte_les B 'puis A' && break; sleep 0.5; done; sleep 1.5
A capture "$D/a-apres.png" moitie; B capture "$D/b-apres.png" moitie
juge "$(attendre pareils)" "les deux documents sont pareils"
for q in A B; do for t in "puis A" "puis B"; do juge "$(porte_les "$q" "$t" && echo oui || echo non)" "chez $q, « avant $t » est à l'écran"; done; done
grep -h "panicked" "$D"/*[12]/sortie.txt | head -5
exit $faux
