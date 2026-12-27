#!/usr/bin/env bash
# **Se reprendre rend ce qu'on a emporté sans le savoir** (🐞 397, fiche 606) : deux vrais Glucose dans un canevas partagé.
# B supprime un onglet ; A y écrivait. L'envoi de B traîne (`mandataire_tard.py`) : le texte de A est numéroté d'abord. B fait `Ctrl+Z`
# après avoir reçu ce texte, puis, une seconde fois, avant. Chaque fois, l'onglet revient avec le texte, chez les deux. Enfin B
# supprime l'onglet sans se reprendre : A retrouve son texte dans sa Time Machine et le rend. La même, A sans réseau quand elle écrit
# et quand l'onglet part : sa ligne est coupée, puis rendue.
#
#   GLUCOSE_EXE=<binaire> bash outils/pilote/essai_emporte_397.sh <dossier>
#
# Lance son relais local (`PORT`, 8831 ; 8832, la ligne lente de B ; 8833, celle de A, qui se coupe).
set -u
D=$1; ICI=$(cd "$(dirname "$0")" && pwd); PORT=${PORT:-8831}; RELAIS=http://127.0.0.1:$PORT
export GLUCOSE_EXE
rm -rf "$D"; mkdir -p "$D"
A() { GLUCOSE_EXE=${EXE_A:-$GLUCOSE_EXE} PILOTE_ETAT=/tmp/glucose-pilote-397-$PORT-a bash "$ICI/piloter.sh" "$@"; }
B() { GLUCOSE_EXE=${EXE_B:-$GLUCOSE_EXE} PILOTE_ETAT=/tmp/glucose-pilote-397-$PORT-b bash "$ICI/piloter.sh" "$@"; }
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 24); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
# Le document et son histoire, tels que son disque les garde.
garde() { grep -aqrs "$2" "$D/${1,,}/state/glucose"; }
lit() { A porte lire cherche="$1" | grep -q "\"passage\""; }
jamais() { garde "$1" "$2" && echo non || echo oui; }
texte() { "$1" touche t; sleep 0.4; "$1" clic "$2" "$3"; sleep 0.8; "$1" taper "$4"; sleep 0.4; "$1" touche Escape; sleep 0.4; }
vit() { local c; c=$(cat "/tmp/glucose-pilote-397-$PORT-${1,,}/compo") && [ -S "$c/glucose-agents.sock" ] && "$1" porte lire >/dev/null 2>&1; }
collaborer() { "$1" ctrlmaj p; sleep 0.8; "$1" taper collaborer; sleep 0.8; "$1" touche Return; sleep 1.5
  for _ in $(seq 1 "$2"); do "$1" touche Tab; sleep 0.3; done; "$1" touche Return; }
demarrer() { local r=http://127.0.0.1:$((PORT + 2)); [ "$1" = B ] && r=http://127.0.0.1:$((PORT + 1))
  "$1" demarrer "$D/${1,,}" "$D/$2" GLUCOSE_RELAIS="$r" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part >/dev/null; }
deux() { "$@" A & local p=$!; "$@" B & wait $p $!; }
trap 'exit 143' TERM INT
trap 'A arreter; B arreter; pkill -s "$(cat "$D/relais.pid")"; kill "$TARD" "$LIGNE"' EXIT
setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --inspector-port "$(($3 + 1000))" --persist-to "$4"' \
  _ "$D/relais.pid" "$ICI/../porte" "$PORT" "$D/salle" > "$D/relais.txt" 2>&1 &
for _ in $(seq 60); do curl -s -m1 -o /dev/null "$RELAIS" && break; sleep 0.5; done
echo 0 > "$D/retard"; python3 -I "$ICI/mandataire_tard.py" $((PORT + 1)) "$PORT" "$D/retard" & TARD=$!
echo 0 > "$D/direct"; ligne() { python3 -I "$ICI/mandataire_tard.py" $((PORT + 2)) "$PORT" "$D/direct" & LIGNE=$!; }; ligne
naitre() { demarrer "$1" "${1,,}0"; sleep 4; texte "$1" 1790 250 ne; sleep 2; "$1" arreter; demarrer "$1" "${1,,}1"; attendre vit "$1" >/dev/null; }
deux naitre; sleep 1
A porte poser-texte publique >/dev/null
collaborer A 0; sleep 1.5; A touche Return; sleep 3
A presse-lire > "$D/code.txt"; A touche Escape
B presse-ecrire "$(cat "$D/code.txt")"
collaborer B 1; sleep 1.5; B touche Return; sleep 1.5; B touche Return; sleep 1.5; B touche Tab; sleep 0.3; B touche Return; sleep 4
B touche Escape; juge "$(attendre garde B publique)" "B a rejoint"

A porte ouvrir-tableau nom=Neuf > "$D/neuf.json"; T=$(grep -oE 'board-[A-Za-z0-9-]+' "$D/neuf.json" | head -1)
A porte poser-membrane tableau="$T" id=porte titre=porte x=100 y=100 largeur=900 hauteur=600 >/dev/null
juge "$(attendre garde B "$T")" "B reçoit l'onglet $T"; sleep 1
# Chez B, un agent n'entre qu'avec l'accord de l'administrateur : on lit chaque document là où il s'écrit.
DIRE=${DIRE:-$ICI/../../target/debug/examples/dire_les_noeuds}
noeuds() { local c="$D/$1.copie"; cp "$(ls -t "$D/${1,,}"/state/glucose/brouillons/*.glucose | head -1)" "$c" && "$DIRE" "$c"; }
combien() { noeuds "$1" | grep -c "^$T .*$2"; }
un_seul() { [ "$(combien A "$1")" = 1 ] && [ "$(combien B "$1")" = 1 ]; }
# La croix du second onglet.
supprimer() { B clic 208 61; sleep 0.6; }
B touche Escape; B clic 184 61; sleep 1; B capture "$D/b-onglet.png" moitie
echo 6 > "$D/retard"; supprimer; B capture "$D/b-supprime.png" moitie
A porte poser-texte tableau="$T" id=recu textrecu > /dev/null; sleep 2; B ctrl z; sleep 1
B capture "$D/b-rendu.png" moitie; sleep 12
juge "$(attendre un_seul textrecu)" "reçu avant le Ctrl+Z de B : l'onglet revient avec le texte de A, une fois, chez les deux"
B clic 184 61; sleep 1; supprimer; B ctrl z; A porte poser-texte tableau="$T" id=apres textapres > /dev/null; sleep 14
juge "$(attendre un_seul textapres)" "reçu après le Ctrl+Z de B : de même"
juge "$(attendre un_seul textrecu)" "le premier texte est toujours là"
A clic 184 61; sleep 1; A capture "$D/a-rendu.png" moitie
B clic 184 61; sleep 1; supprimer; A porte poser-texte tableau="$T" id=seul textseul > /dev/null; sleep 9; echo 0 > "$D/retard"
juge "$([ "$(combien A textseul)" = 0 ] && echo oui || echo non)" "sans Ctrl+Z, l'onglet part chez A aussi"
A capture "$D/a-parti.png" moitie; A ctrl h; sleep 1.5
# Un pas en arrière, l'onglet rouvert dans l'aperçu, puis rendu.
A clic 298 153; sleep 1; A clic 184 61; sleep 1; A capture "$D/a-passe.png" moitie
A clic 220 186; sleep 3; A capture "$D/a-restaure.png" moitie
juge "$(attendre un_seul textseul)" "A le retrouve dans sa Time Machine et le rend aux deux"
# Le panneau, resté ouvert, se referme.
A ctrl h; sleep 1; A capture "$D/a-avant-coupure.png" moitie
kill "$LIGNE"; sleep 2; A porte poser-texte tableau="$T" id=loin textloin > /dev/null; sleep 1
B clic 184 61; sleep 1; supprimer; sleep 4
juge "$([ "$(combien A textloin)" = 1 ] && echo oui || echo non)" "A écrit sans réseau, et l'onglet part chez B"
ligne; parti() { [ "$(combien A textseul)" = 0 ]; }
for _ in 1 2 3 4; do r=$(attendre parti); [ "$r" = oui ] && break; done
juge "$r" "le réseau revenu, l'onglet part chez A"; sleep 2; A capture "$D/a-revenue.png" moitie
A ctrl h; sleep 1.5; A capture "$D/a-loin-ouvre.png" moitie
A clic 298 153; sleep 1; A clic 184 61; sleep 1; A capture "$D/a-loin-passe.png" moitie
A clic 220 186; sleep 3; A capture "$D/a-loin-restaure.png" moitie
juge "$(attendre un_seul textloin)" "A retrouve ce qu'elle a écrit sans réseau, et le rend aux deux"
juge "$(attendre un_seul textseul)" "et ce qui y était déjà"
grep -h "panicked" "$D"/*1/sortie.txt | head -5
exit $faux
