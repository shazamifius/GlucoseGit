#!/usr/bin/env bash
# **Écrire dans une case pendant qu'un autre en glisse une** (🐞 385) : deux vrais Glucose dans un canevas partagé, chacun derrière un
# réseau qu'on retient. Le premier numéroté est choisi : son geste part, puis celui de l'autre, qui n'avait encore rien reçu.
# À chaque tour, chaque case porte son mot, une seule fois, et sa place à elle ; les deux écrans disent pareil. Deux minutes.
#
#   GLUCOSE_EXE=<binaire> DIRE=<l'exemple dire_les_noeuds de glucose-core> [EXE_B=<binaire>] [PORT=8985] bash outils/pilote/essai_case_385.sh <dossier neuf>
set -u
D=$1; ICI=$(cd "$(dirname "$0")" && pwd); PORT=${PORT:-8985}; N=/tmp/glucose-pilote-385-$PORT
EXE_A=$GLUCOSE_EXE; EXE_B=${EXE_B:-$GLUCOSE_EXE}
[ -e "$D" ] && { echo "$D existe déjà : donner un dossier neuf" >&2; exit 2; }
mkdir -p "$D"
A() { GLUCOSE_EXE=$EXE_A PILOTE_ETAT=$N-a bash "$ICI/piloter.sh" "$@"; }
B() { GLUCOSE_EXE=$EXE_B PILOTE_ETAT=$N-b bash "$ICI/piloter.sh" "$@"; }
palette() { "$1" ctrlmaj p; sleep 0.8; "$1" taper "$2"; sleep 0.8; "$1" touche Return; sleep 1.5; }
reseau() { local k; k=$([ "$1" = A ] && echo 1 || echo 2); echo $((PORT + k)); }
demarrer() { "$1" demarrer "$D/$1" "$D/$2" GLUCOSE_RELAIS="http://127.0.0.1:$(reseau "$1")" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > /dev/null; }
retenir() { kill -STOP "$(cat "$D/reseau-$1.pid")"; }
rendre() { kill -CONT "$(cat "$D/reseau-$1.pid")"; }
cases() { cp "$(ls -t "$D/$1"/state/glucose/brouillons/*.glucose | head -1)" "$D/$1.copie" && "$DIRE" "$D/$1.copie" > "$D/$1.noeuds"; }
setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --inspector-port "$(($3 + 1000))" --persist-to "$4"' \
  _ "$D/relais.pid" "$ICI/../porte" "$PORT" "$D/salle" > "$D/relais.txt" 2>&1 &
for q in A B; do python3 -I "$ICI/mandataire_compteur.py" "$(reseau $q)" "$PORT" "$D/total-$q" > "$D/reseau-$q.txt" 2>&1 & echo $! > "$D/reseau-$q.pid"; done
X=(0 944 1194 1445 1695); BANDE=634
ecrire() { "$1" double "${X[$2]}" $BANDE; sleep 0.8; "$1" ctrl a; "$1" taper "$3"; sleep 0.3; "$1" touche Return; sleep 0.7; }
prendre() { "$1" aller "${X[$2]}" $BANDE; "$1" presser; sleep 0.2; "$1" glisser "${X[$2]}" $BANDE "$3" $BANDE 400 120; sleep 0.8; "$1" relacher; sleep 0.8; }
# Rang, place et mot de chaque case ; « seule » : aucune n'est sur une autre.
suite() { grep StoryboardPanel "$D/$1.noeuds" | sed -E 's/.*order: ([0-9]+), description: "([^"]*)", x: ([-0-9.]+).*/\1 \3 \2/' | sort; }
faux=0
juger() { sleep 2; cases A; cases B; local a b; a=$(suite A); b=$(suite B)
  [ "$a" = "$b" ] && echo "OUI  $1 : les deux écrans pareils" || { echo "NON  $1 : les deux écrans pareils"; faux=1; }
  [ "$(cut -d' ' -f2 <<< "$a" | sort -u | wc -l)" = 4 ] && echo "OUI  $1 : chaque case a sa place" || { echo "NON  $1 : chaque case a sa place"; faux=1; }
  for q in A B; do suite $q | grep -qF "$2" && echo "OUI  $1 : « $2 » est là chez $q" || { echo "NON  $1 : « $2 » est là chez $q"; faux=1; }; done
  [ -z "${VOIR:-}" ] || paste -d'|' <(echo "$a") <(echo "$b"); }
finir() { rendre A; rendre B; A arreter; B arreter; kill "$(cat "$D/reseau-A.pid")" "$(cat "$D/reseau-B.pid")"; pkill -s "$(cat "$D/relais.pid")"; }
[ -n "${GARDER:-}" ] || trap finir EXIT
for _ in $(seq 60); do curl -s -m1 -o /dev/null "http://127.0.0.1:$PORT" && break; sleep 0.5; done
demarrer A sA & demarrer B sB1 & sleep 6
(A porte lire > /dev/null 2>&1 &); sleep 3; A touche Return; sleep 1
palette A collaborer; A touche Return; sleep 1.5; A touche Return; sleep 3
A presse-lire > "$D/code.txt" 2>/dev/null; A touche Escape
[ -s "$D/code.txt" ] || { A capture "$D/pas-partage.png"; echo "Pas joué : A n'a pas de code"; exit 2; }
B presse-ecrire "$(cat "$D/code.txt")"
palette B collaborer; B touche Tab; sleep 0.3; B touche Return; sleep 1.5; B touche Return; sleep 1.5; B touche Return; sleep 4; B touche Escape

# Quatre images, leur storyboard, un mot dans chaque case ; la même vue chez les deux.
A porte retirer ids=welcome-card > /dev/null; A clic 960 560
for c in f00 0f0 00f fa0; do python3 -I -c '
import struct, sys, zlib
c = bytes(int(d * 2, 16) for d in sys.argv[2]); L, H = 320, 180
b = lambda t, d: struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))
open(sys.argv[1], "wb").write(b"\x89PNG\r\n\x1a\n" + b(b"IHDR", struct.pack(">IIBBBBB", L, H, 8, 2, 0, 0, 0)) + b(b"IDAT", zlib.compress((b"\0" + c * L) * H)) + b(b"IEND", b""))' "$D/$c.png" $c; done
A presse-fichiers "$D/f00.png" "$D/0f0.png" "$D/00f.png" "$D/fa0.png"; A ctrl v; sleep 2; A ctrl a; sleep 0.5; palette A "Storyboard de la"; sleep 1
for q in A B; do $q clic 1700 160; $q aller 960 560; $q molette 6 300; done; sleep 1.5
k=0; for mot in un deux trois quatre; do k=$((k + 1)); ecrire A $k $mot; done; sleep 1.5
cases A; [ "$(suite A | wc -l)" = 4 ] && [ "$(suite A | cut -d' ' -f3 | tr '\n' ' ')" = "un deux trois quatre " ] || { A capture "$D/pas-pose.png" moitie; suite A; echo "Pas joué : les cases ne sont pas posées"; exit 2; }

retenir B; ecrire A 3 "ecrit par A"; prendre B 1 1760; rendre B; juger "le mot d'abord, le glisser ensuite" "ecrit par A"
retenir A; prendre B 1 1760; ecrire A 3 "encore par A"; rendre A; juger "le glisser d'abord, le mot ensuite" "encore par A"
retenir B; prendre A 1 1760; ecrire B 3 "ecrit par B"; rendre B; juger "B écrit, A glisse d'abord" "ecrit par B"
retenir A; ecrire B 2 "encore par B"; prendre A 1 1760; rendre A; juger "B écrit d'abord, A glisse" "encore par B"
A capture "$D/A.png" moitie; B capture "$D/B.png" moitie; exit $faux
