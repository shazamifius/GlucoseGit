#!/usr/bin/env bash
# **Ce que les autres ont posé pendant une absence se voit au retour** (🐞 419) : deux vrais Glucose dans un canevas partagé.
# B ferme ; A pose cinq textes au milieu de l'écran, un par un ; B revient, et ne touche à rien. Chaque texte est-il peint chez B ?
# Avant le correctif, il n'en restait que la lueur, jusqu'à la première modification du document.
#
#   GLUCOSE_EXE=<binaire> bash outils/pilote/essai_invisible_419.sh <dossier>
#
# Lance son relais local (`PORT`, 8861). Chaque image est jugée aux pixels clairs des mots, à la place de chaque bloc.
set -u
D=$1; ICI=$(cd "$(dirname "$0")" && pwd); PORT=${PORT:-8861}; RELAIS=http://127.0.0.1:$PORT; LENTE=http://127.0.0.1:$((PORT + 1))
EX=${EXEMPLES:-$ICI/../../target/debug/examples}; export GLUCOSE_EXE
rm -rf "$D"; mkdir -p "$D"
A() { GLUCOSE_EXE=${ANCIEN:-$GLUCOSE_EXE} PILOTE_ETAT=/tmp/glucose-pilote-419-$PORT-a bash "$ICI/piloter.sh" "$@"; }
B() { PILOTE_ETAT=/tmp/glucose-pilote-419-$PORT-b bash "$ICI/piloter.sh" "$@"; }
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 24); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
copie() { cp "$(ls -t "$D/${1,,}"/state/glucose/brouillons/*.glucose | head -1)" "$D/$1.copie"; }
gestes() { copie "$1" && "$EX/dire_les_gestes" "$D/$1.copie"; }
porte() { copie "$1" && "$EX/dire_les_noeuds" "$D/$1.copie" | grep -q "$2"; }
memes() { copie A; copie B; diff <("$EX/dire_les_noeuds" "$D/A.copie") <("$EX/dire_les_noeuds" "$D/B.copie") > "$D/ecart.txt" && echo oui; }
manque() { ! porte "$@"; }
vit() { local c; c=$(cat "/tmp/glucose-pilote-419-$PORT-${1,,}/compo") && [ -S "$c/glucose-agents.sock" ] && "$1" porte lire >/dev/null 2>&1; }
collaborer() { "$1" ctrlmaj p; sleep 0.8; "$1" taper collaborer; sleep 0.8; "$1" touche Return; sleep 1.5
  for _ in $(seq 1 "$2"); do "$1" touche Tab; sleep 0.3; done; "$1" touche Return; }
demarrer() { local r=$RELAIS; [ "$1" = B ] && r=$LENTE
  "$1" demarrer "$D/${1,,}" "$D/$2" GLUCOSE_RELAIS="$r" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part >/dev/null; }
naitre() { demarrer "$1" "${1,,}0"; sleep 4; "$1" touche t; sleep 0.4; "$1" clic 1790 250; sleep 0.8; "$1" taper ne; sleep 0.4
  "$1" touche Escape; sleep 2; "$1" arreter; demarrer "$1" "${1,,}1"; attendre vit "$1" >/dev/null; }
trap 'exit 143' TERM INT
trap 'A arreter; B arreter; pkill -s "$(cat "$D/relais.pid")"; kill "$TARD"' EXIT
setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --inspector-port "$(($3 + 1000))" --persist-to "$4"' \
  _ "$D/relais.pid" "$ICI/../porte" "$PORT" "$D/salle" > "$D/relais.txt" 2>&1 &
for _ in $(seq 60); do curl -s -m1 -o /dev/null "$RELAIS" && break; sleep 0.5; done
echo 0 > "$D/retard"; python3 -I "$ICI/mandataire_tard.py" $((PORT + 1)) "$PORT" "$D/retard" & TARD=$!
naitre A & p=$!; naitre B & wait $p $!; sleep 1
A porte poser-texte publique >/dev/null
collaborer A 0; sleep 1.5; A touche Return; sleep 3; A presse-lire > "$D/code.txt"; A touche Escape
B presse-ecrire "$(cat "$D/code.txt")"
collaborer B 1; sleep 1.5; B touche Return; sleep 1.5; B touche Return; sleep 1.5; B touche Tab; sleep 0.3; B touche Return; sleep 4
B touche Escape; juge "$(attendre porte B publique)" "B a rejoint"; sleep 2

B arreter
for k in 1 2 3 4 5; do A porte poser-texte id="abs$k" x=$((k * 260)) y=520 largeur=220 "pendant$k" >/dev/null; sleep 1.2; done
# Le pilote cadre tout à la 3e seconde : pas ici, les blocs se jugent à leur place.
export PILOTE_SCENARIO="1200 quitter\\n"; demarrer B b2; juge "$(attendre porte B pendant5)" "B revient et reçoit les cinq textes"; sleep 2
B capture "$D/b-retour.png"; A capture "$D/a.png"
# Un bloc qu'on ouvre, sans rien y changer, fait relire les lueurs dans le document : sans le correctif, elles viennent sans leur bloc.
B double 1560 600; sleep 1.5; B capture "$D/b-lueurs.png"
A porte lire tableau=board-main niveau=complet > "$D/a.json" 2>/dev/null || A porte lire niveau=complet > "$D/a.json"
B porte lire > "$D/b.json"
for vue in b-retour b-lueurs a; do for k in 1 2 3 4 5; do
  juge "$(python3 -I "$ICI/mots_a_l_ecran.py" "$D/$vue.png" $((330 + (k - 1) * 211)) 895 170 36)" "$vue : les mots de pendant$k se lisent"
done; done
echo "captures : $D/b-retour.png, $D/b-lueurs.png, $D/a.png"; exit $faux
