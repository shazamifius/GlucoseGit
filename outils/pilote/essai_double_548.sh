#!/usr/bin/env bash
# **Un bloc rangé pendant une absence n'existe qu'une fois** (🐞 548, fiche 716) : deux vrais Glucose dans un canevas partagé. A rouvre
# sans réseau et range « c2 » dans un dossier neuf ; pendant ce temps, B écrit dans « c2 », à la main. Le réseau revient : « c2 » est une
# seule fois chez chacun, dans le dossier, avec les mots de B. Avant la réparation, il y est deux fois : `ATTENDU=double` le juge ainsi.
#
# `INVERSE=1` (🐞 577) : B rouvre sans réseau et écrit ; A, relié, range. Avant la réparation, les mots de B revenaient en copie, dehors.
#
#   GLUCOSE_EXE=<binaire> bash outils/pilote/essai_double_548.sh <dossier neuf>
#
# `DIRE` : le dossier de l'exemple `dire_les_noeuds` compilé. `PORTS=8941` : à côté d'un autre essai. 1920 × 1080.
set -u
D=$(realpath -m "$1"); ICI=$(cd "$(dirname "$0")" && pwd); [ -e "$D" ] && { echo "$D existe déjà : un dossier neuf" >&2; exit 2; }
mkdir -p "$D"; export GLUCOSE_EXE
PORT=${PORTS:-8941}; RELAIS=http://127.0.0.1:$PORT; LIGNE=$((PORT + 1))
A() { PILOTE_ETAT=/tmp/glucose-pilote-548-$PORT-a bash "$ICI/piloter.sh" "$@"; }
B() { PILOTE_ETAT=/tmp/glucose-pilote-548-$PORT-b bash "$ICI/piloter.sh" "$@"; }
DIRE=${DIRE:-$ICI/../../target/debug/examples}
faux=0; LA=; LOIN=${INVERSE:+B}; LOIN=${LOIN:-A}
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 40); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
collaborer() { "$1" ctrlmaj p; sleep 0.8; "$1" taper collaborer; sleep 0.8; "$1" touche Return; sleep 1.5
  for _ in $(seq 1 "$2"); do "$1" touche Tab; sleep 0.3; done; "$1" touche Return; }
demarrer() { local r=$RELAIS; [ "$1" = "$LOIN" ] && r=http://127.0.0.1:$LIGNE   # Lui passe par une ligne qui se coupe.
  "$1" demarrer "$D/${1,,}" "$D/$2" GLUCOSE_RELAIS="$r" DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > /dev/null 2>&1; sleep 4; }
ligne() { echo 0 > "$D/ligne"; python3 -I "$ICI/mandataire_tard.py" "$LIGNE" "$PORT" "$D/ligne" & LA=$!; }
noeuds() { local c="$D/$1.copie"; cp "$(ls -t "$D/${1,,}"/state/glucose/brouillons/*.glucose | head -1)" "$c" && "$DIRE/dire_les_noeuds" "$c"; }
porte_les() { noeuds "$1" 2>/dev/null | grep -q "$2"; }
range_chez() { noeuds "$1" 2>/dev/null | grep -qE '^board-.*id: "c2"'; }   # sur le tableau d'un dossier, plus sur le premier
combien() { noeuds "$1" 2>/dev/null | grep -o 'Text { id: "c2"' | wc -l; }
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
A porte poser-texte id=c2 x=0 y=0 texte="avant" > /dev/null; sleep 0.6
collaborer A 0; sleep 1.5; A touche Return
code() { A presse-lire > "$D/code.txt" 2>/dev/null; [ -s "$D/code.txt" ]; }
juge "$(attendre code)" "A partage, et copie le code"; A touche Escape
B presse-ecrire "$(cat "$D/code.txt")"
collaborer B 1; sleep 1.5; B touche Return; sleep 1.5; B touche Return; sleep 4; B touche Escape; B aller 100 700; sleep 0.3; B ctrl 0; sleep 0.8
juge "$(attendre porte_les B '"avant"')" "B a rejoint"; sleep 4

"$LOIN" arreter; sleep 1; kill "$LA"; wait "$LA" 2>/dev/null
demarrer "$LOIN" "${LOIN,,}2"; [ "$LOIN" = A ] || { B touche Escape; B aller 100 700; sleep 0.3; B ctrl 0; sleep 0.8; }
A porte ranger ids=c2 nouveau=Archive > "$D/ranger.txt" 2>&1; sleep 1.5
juge "$(attendre range_chez A)" "A a rangé le bloc"; A capture "$D/a-range.png" moitie
juge "$(range_chez B && echo non || echo oui)" "B n'en sait rien"
# À la main : dans un canevas partagé, une IA attend l'accord de l'administrateur, absent. « c2 » est seul sur le tableau de B.
B ctrl a; sleep 0.4; B touche Return; sleep 0.6; B ctrl End; sleep 0.2; B taper " puis B"; sleep 0.4; B touche Escape; sleep 0.4; B touche Escape
juge "$(attendre porte_les B 'avant puis B')" "B a écrit dans le bloc"; B capture "$D/b-ecrit.png" moitie
ligne; juge "$(attendre range_chez B)" "le réseau revient : le bloc est dans le dossier chez B aussi"
sleep 3; juge "$(attendre pareils)" "les deux documents sont pareils"
a=$(combien A); b=$(combien B)
if [ "${ATTENDU:-une}" = double ]; then
  juge "$([ "$a$b" = 22 ] && echo oui || echo non)" "le bloc est en double (A $a, B $b)"
else
  juge "$([ "$a$b" = 11 ] && echo oui || echo non)" "le bloc n'est qu'une fois (A $a, B $b)"
  T=$(A porte lire tableau=main | python3 -I -c 'import json,sys; print(next(n["ouvre"] for n in json.load(sys.stdin)["noeuds"] if n["sorte"] == "dossier"))')
  juge "$(A porte lire tableau="$T" ids=c2 | grep -q 'avant puis B' && echo oui || echo non)" "il est dans le dossier, avec les mots de B"
fi
A capture "$D/a-apres.png" moitie; B capture "$D/b-apres.png" moitie
grep -h "panicked" "$D"/*[12]/sortie.txt | head -5
exit $faux
