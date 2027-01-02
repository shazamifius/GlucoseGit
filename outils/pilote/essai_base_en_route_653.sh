#!/usr/bin/env bash
# **Un partage coupé pendant que son document part** (🐞 653, fiche 760 § 2), à deux vrais Glucose. A partage trois mébioctets, la ligne
# se fige après le premier morceau, A est tué net. B entre, et attend. A revient sur une bonne ligne : B doit recevoir le document entier,
# ce qu'A écrit ensuite aussi, et « Arrêter de partager » doit marcher.
#
#   GLUCOSE_EXE=<binaire> PORTE=<outils/porte> [PORTS=8991] [DIRE=<exemples compilés>] bash outils/pilote/essai_base_en_route_653.sh <dossier neuf>
#
# Témoin : avec un Glucose d'avant la 59, B n'a jamais rien. Une minute environ. Regarder `3-arrete.png` : ce que dit la fenêtre de A.
set -u
D=$(realpath -m "$1"); ICI=$(cd "$(dirname "$0")" && pwd); [ -e "$D" ] && { echo "$D existe déjà : un dossier neuf" >&2; exit 2; }
mkdir -p "$D"; export GLUCOSE_EXE
PORT=${PORTS:-8991}; RELAIS=http://127.0.0.1:$PORT; LIGNE=$((PORT + 1)); DIRE=${DIRE:-$ICI/../../target/debug/examples}; PORTE=${PORTE:-$ICI/../porte}
A() { PILOTE_ETAT=/tmp/glucose-pilote-653-$PORT-a bash "$ICI/piloter.sh" "$@"; }
B() { PILOTE_ETAT=/tmp/glucose-pilote-653-$PORT-b bash "$ICI/piloter.sh" "$@"; }
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 40); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
collaborer() { "$1" ctrlmaj p; sleep 0.8; "$1" taper collaborer; sleep 0.8; "$1" touche Return; sleep 1.5
  for _ in $(seq 1 "$2"); do "$1" touche Tab; sleep 0.3; done; "$1" touche Return; }
accorder() { for _ in $(seq 10); do "$1" porte lire > /dev/null 2>&1 && break; sleep 1; "$1" touche Tab; sleep 0.3; "$1" touche Return; sleep 1; done; }
demarrer() { local r=$RELAIS; [ "$1" = A ] && r=http://127.0.0.1:$LIGNE
  "$1" demarrer "$D/${1,,}" "$D/$2" GLUCOSE_RELAIS="$r" DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > /dev/null 2>&1; sleep 4; }
tuer() { local p; for p in $(pgrep -f glucose); do
  { tr '\0' '\n' < "/proc/$p/environ"; } 2> /dev/null | grep -qx "HOME=$D/$1" && [ "$(readlink "/proc/$p/exe")" = "$(readlink -f "$GLUCOSE_EXE")" ] && kill -9 "$p"; done; }
noeuds() { local c="$D/$1.copie"; cp "$(ls -t "$D/${1,,}"/state/glucose/brouillons/*.glucose | head -1)" "$c" && "$DIRE/dire_les_noeuds" "$c"; }
combien() { noeuds "$1" 2> /dev/null | grep -coE "text: \"$2"; }
a_tout() { [ "$(combien "$1" 'gros[0-9]+ ')" = 30 ]; }
a_le() { [ "$(combien "$1" "$2")" -ge 1 ]; }
curl -s -m1 -o /dev/null "$RELAIS" && { echo "le port $PORT est pris" >&2; exit 2; }
trap 'exit 143' TERM INT; LA=
trap 'A arreter; B arreter; pkill -s "$(cat "$D/relais.pid")"; kill $LA' EXIT
setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --inspector-port "$(($3 + 1000))" --persist-to "$4"' \
  _ "$D/relais.pid" "$PORTE" "$PORT" "$D/salle" > "$D/relais.txt" 2>&1 &
for _ in $(seq 60); do curl -s -m1 -o /dev/null "$RELAIS" && break; sleep 0.5; done
echo passe > "$D/ordre"; python3 -I "$ICI/ligne_qui_fige.py" "$LIGNE" "$PORT" "$D/ordre" > "$D/ligne.txt" 2>&1 & LA=$!
demarrer A a1 & a=$!; demarrer B b1 & wait $a $!

# Trente textes de cent kilooctets, tirés au hasard : ils ne se compriment pas assez pour tenir en un morceau.
A aller 100 700; A ctrl 0; sleep 0.8; accorder A
for k in $(seq 30); do A porte poser-texte id="g$k" x=$((k % 6 * 400)) y=$((k / 6 * 300)) texte="gros$k $(head -c 75000 /dev/urandom | base64 -w0)" > /dev/null; done
juge "$(attendre a_tout A)" "A a son gros document"
echo fige > "$D/ordre"; collaborer A 0; sleep 1.5; A touche Return
code() { A presse-lire > "$D/code.txt" 2> /dev/null; [ -s "$D/code.txt" ]; }
juge "$(attendre code)" "A partage, et copie le code"
figee() { grep -q figée "$D/ligne.txt"; }
juge "$(attendre figee)" "la ligne se fige en plein envoi : $(tail -1 "$D/ligne.txt")"; sleep 1; A capture "$D/1-fige.png" moitie
tuer a; sleep 1; A arreter > /dev/null 2>&1; echo passe > "$D/ordre"

B presse-ecrire "$(cat "$D/code.txt")"; collaborer B 1; sleep 1.5; B touche Return; sleep 1.5; B touche Return; sleep 4; B capture "$D/2-attend.png" moitie
juge "$(a_le B 'gros' && echo non || echo oui)" "B n'a encore rien : la salle n'a que des morceaux"
demarrer A a2
juge "$(attendre a_tout B)" "A revenu, B reçoit le document entier"; juge "$(a_tout A && echo oui || echo non)" "et A a toujours le sien"
A porte poser-texte id=apres x=0 y=-400 texte="ecrit apres" > /dev/null
juge "$(attendre a_le B 'ecrit apres')" "ce qu'A écrit ensuite arrive chez B"
# Rien de choisi ni d'ouvert d'abord : sinon « Entrée » écrit dans le bloc. Et chaque pas se voit.
A touche Escape; sleep 0.5; A touche Escape; sleep 0.5; A capture "$D/3a-avant.png" moitie
A ctrlmaj p; sleep 1.5; A taper collaborer; sleep 1.5; A capture "$D/3b-palette.png" moitie; A touche Return; sleep 2; A capture "$D/3c-fenetre.png" moitie
for _ in 1 2 3 4; do A touche Tab; sleep 0.4; done; A touche Return; sleep 2; A capture "$D/3d-question.png" moitie
A touche Tab; sleep 0.4; A touche Return; sleep 3; A capture "$D/3-arrete.png" moitie
A porte poser-texte id=seul x=0 y=-600 texte="apres larret" > /dev/null; sleep 3
juge "$(a_le B 'apres larret' && echo non || echo oui)" "arrêté, B ne reçoit plus rien"; B capture "$D/3-bob.png" moitie
grep -h "panicked" "$D"/*[12]/sortie.txt | head -5
exit $faux
