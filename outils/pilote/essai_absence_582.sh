#!/usr/bin/env bash
# **Ce qu'une absence laisse dans la Time Machine** (fiche 582, 🐞 399) : deux vrais Glucose dans un canevas partagé.
# B ferme ; A pose cinq textes, un par un ; B revient. Combien de gestes l'histoire de B a-t-elle gagnés, et de qui ?
# Puis B supprime un onglet où A écrit (son envoi traîne : le texte de A est numéroté d'abord), ferme Glucose, revient,
# remonte dans sa Time Machine : l'onglet y porte-t-il le texte de A ?
#
#   GLUCOSE_EXE=<binaire> bash outils/pilote/essai_absence_582.sh <dossier>
#
# `ANCIEN=<binaire>` : A est une version d'avant, dans la même salle. À la fin, les deux documents portent-ils les mêmes nœuds ?
# Lance son relais local (`PORT`, 8851 ; 8852, la ligne lente de B). Rien d'autre ne calcule pendant l'essai.
set -u
D=$1; ICI=$(cd "$(dirname "$0")" && pwd); PORT=${PORT:-8851}; RELAIS=http://127.0.0.1:$PORT; LENTE=http://127.0.0.1:$((PORT + 1))
EX=${EXEMPLES:-$ICI/../../target/debug/examples}; export GLUCOSE_EXE
rm -rf "$D"; mkdir -p "$D"
A() { GLUCOSE_EXE=${ANCIEN:-$GLUCOSE_EXE} PILOTE_ETAT=/tmp/glucose-pilote-582-$PORT-a bash "$ICI/piloter.sh" "$@"; }
B() { PILOTE_ETAT=/tmp/glucose-pilote-582-$PORT-b bash "$ICI/piloter.sh" "$@"; }
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 24); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
copie() { cp "$(ls -t "$D/${1,,}"/state/glucose/brouillons/*.glucose | head -1)" "$D/$1.copie"; }
gestes() { copie "$1" && "$EX/dire_les_gestes" "$D/$1.copie"; }
porte() { copie "$1" && "$EX/dire_les_noeuds" "$D/$1.copie" | grep -q "$2"; }
memes() { copie A; copie B; diff <("$EX/dire_les_noeuds" "$D/A.copie") <("$EX/dire_les_noeuds" "$D/B.copie") > "$D/ecart.txt" && echo oui; }
manque() { ! porte "$@"; }
vit() { local c; c=$(cat "/tmp/glucose-pilote-582-$PORT-${1,,}/compo") && [ -S "$c/glucose-agents.sock" ] && "$1" porte lire >/dev/null 2>&1; }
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

B arreter; gestes B > "$D/b-avant.txt"; gestes A > "$D/a-avant.txt"
for k in 1 2 3 4 5; do A porte poser-texte id="abs$k" "pendant$k" >/dev/null; sleep 1.2; done
demarrer B b2; juge "$(attendre porte B pendant5)" "B revient et reçoit les cinq textes"; sleep 2
juge "$(memes)" "les mêmes nœuds chez les deux"
gestes A > "$D/a-apres.txt"; gestes B > "$D/b-apres.txt"; n=$(wc -l < "$D/b-avant.txt")
echo "gestes gagnés pendant l'absence : A $(($(wc -l < "$D/a-apres.txt") - $(wc -l < "$D/a-avant.txt"))), B $(($(wc -l < "$D/b-apres.txt") - n))"
tail -n +"$((n + 1))" "$D/b-apres.txt" | sed 's/^/     chez B : /'
B touche Escape; B ctrl h; sleep 1.5; B capture "$D/b-machine.png" moitie; B ctrl h; sleep 0.8

A porte ouvrir-tableau nom=Neuf > "$D/neuf.json"; T=$(grep -oE 'board-[A-Za-z0-9-]+' "$D/neuf.json" | head -1)
A porte poser-texte tableau="$T" id=deja textdeja >/dev/null
juge "$(attendre porte B textdeja)" "B reçoit l'onglet"; sleep 1
B clic 184 61; sleep 1; B capture "$D/b-onglet.png" moitie
echo 5 > "$D/retard"; B clic 208 61; sleep 0.6; A porte poser-texte tableau="$T" id=tard texttard >/dev/null; sleep 8
juge "$(attendre manque A texttard)" "l'onglet part chez A aussi"; juge "$(attendre manque B textdeja)" "et chez B"
echo 0 > "$D/retard"; B arreter; demarrer B b3; attendre vit B >/dev/null; sleep 4
gestes B > "$D/b-fin.txt"; tail -4 "$D/b-fin.txt" | sed 's/^/     chez B : /'
B ctrl h; sleep 1.5; B capture "$D/b-399-0.png" moitie
# L’avant-dernier geste : l’onglet, complet. « Restaurer cet état », et le fichier porte les deux textes.
B clic 276 143; sleep 1; B clic 206 185; sleep 2; B clic 184 61; sleep 1; B capture "$D/b-399-1.png" moitie
juge "$(attendre porte B textdeja)" "rendu par la Time Machine, l’onglet porte ce que B connaissait"
juge "$(attendre porte B texttard)" "et les derniers mots de A"
grep -h "panicked" "$D"/*[0-9]/sortie.txt | head -5; exit $faux
