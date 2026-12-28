# **Deux vrais Glucose devant le même storyboard** : quatre images, un mot dans chaque case, la même vue chez les deux, chacun derrière un
# réseau qu'on retient. À lire (`source`) par un essai, qui a reçu son dossier neuf en premier argument : `GLUCOSE_EXE`, `DIRE`, et au
# besoin `EXE_A`, `EXE_B`, `PORT`. `TROIS=oui` : un troisième, C, les rejoint.
set -u
D=$1; ICI=$(cd "$(dirname "$0")" && pwd); PORT=${PORT:-8985}; N=/tmp/glucose-pilote-385-$PORT
EXE_A=${EXE_A:-$GLUCOSE_EXE}; EXE_B=${EXE_B:-$GLUCOSE_EXE}; EXE_C=${EXE_C:-$GLUCOSE_EXE}; TOUS="A B${TROIS:+ C}"
[ -e "$D" ] && { echo "$D existe déjà : donner un dossier neuf" >&2; exit 2; }
mkdir -p "$D"
A() { GLUCOSE_EXE=$EXE_A PILOTE_ETAT=$N-a bash "$ICI/piloter.sh" "$@"; }
B() { GLUCOSE_EXE=$EXE_B PILOTE_ETAT=$N-b bash "$ICI/piloter.sh" "$@"; }
C() { GLUCOSE_EXE=$EXE_C PILOTE_ETAT=$N-c bash "$ICI/piloter.sh" "$@"; }
palette() { "$1" ctrlmaj p; sleep 0.8; "$1" taper "$2"; sleep 0.8; "$1" touche Return; sleep 1.5; }
reseau() { case $1 in A) echo $((PORT + 1)) ;; B) echo $((PORT + 2)) ;; C) echo $((PORT + 3)) ;; esac; }
demarrer() { "$1" demarrer "$D/$1" "$D/$2" GLUCOSE_RELAIS="http://127.0.0.1:$(reseau "$1")" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > /dev/null; }
retenir() { kill -STOP "$(cat "$D/reseau-$1.pid")"; }
rendre() { kill -CONT "$(cat "$D/reseau-$1.pid")"; }
cases() { cp "$(ls -t "$D/$1"/state/glucose/brouillons/*.glucose | head -1)" "$D/$1.copie" && "$DIRE" "$D/$1.copie" > "$D/$1.noeuds"; }
setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --inspector-port "$(($3 + 1000))" --persist-to "$4"' \
  _ "$D/relais.pid" "$ICI/../porte" "$PORT" "$D/salle" > "$D/relais.txt" 2>&1 &
for q in $TOUS; do python3 -I "$ICI/mandataire_compteur.py" "$(reseau $q)" "$PORT" "$D/total-$q" > "$D/reseau-$q.txt" 2>&1 & echo $! > "$D/reseau-$q.pid"; done
# Où est, à l'écran de chacun, la bande sous sa case de rang `k`, ou le bout de la rangée : par sa caméra, et par ses cases telles que le
# disque les dit. Rouvert, Glucose ne montre pas la même vue ; et une version d'avant peut décaler la rangée entière.
ou() { local q=$1 x; x=$(suite "$q" | cut -d' ' -f2 | sort -n | head -1)
  x=$(python3 -I -c 'import sys; o, k = float(sys.argv[1]), sys.argv[2]; print(o + {"debut": -60, "fin": 1130}.get(k) if k in ("debut", "fin") else o + 304 * (int(k) - 1) + 140)' "$x" "$2")
  python3 -I "$ICI/viser.py" "$(cat "$N-${q,}/sortie")/sortie.txt" "$x" 207 0 0 nw; }
ecrire() { "$1" double $(ou "$1" "$2"); sleep 0.8; "$1" ctrl a; "$1" taper "$3"; sleep 0.3; "$1" touche Return; sleep 0.7; }
prendre() { local de; de=$(ou "$1" "$2"); "$1" aller $de; "$1" presser; sleep 0.2; "$1" glisser $de $(ou "$1" "$3") 400 120; sleep 0.8; "$1" relacher; sleep 0.8; }
# Rang, place et mot de chaque case ; « seule » : aucune n'est sur une autre.
suite() { grep StoryboardPanel "$D/$1.noeuds" | sed -E 's/.*order: ([0-9]+), description: "([^"]*)", x: ([-0-9.]+).*/\1 \3 \2/' | sort; }
faux=0
# Tous ont la même suite, d'après leur disque.
pareils() { local q; for q in $TOUS; do cases "$q"; done; for q in $TOUS; do [ "$(suite A)" = "$(suite "$q")" ] || return 1; done; }
# Les écrans ont vingt secondes pour se rejoindre ; au-delà de deux, l'essai dit le retard.
juger() { sleep 2; local a q t=$SECONDS pareils=oui; until pareils; do [ $((SECONDS - t)) -ge 20 ] && { pareils=; break; }; sleep 1; done
  a=$(suite A); t=$((SECONDS - t + 2))
  [ -n "$pareils" ] && echo "OUI  $1 : les écrans pareils, en $t s au plus" || { echo "NON  $1 : les écrans pareils"; faux=1; }
  [ "$(cut -d' ' -f2 <<< "$a" | sort -u | wc -l)" = 4 ] && echo "OUI  $1 : chaque case a sa place" || { echo "NON  $1 : chaque case a sa place"; faux=1; }
  [ "$(cut -d' ' -f1 <<< "$a" | sort -u | wc -l)" = 4 ] && echo "OUI  $1 : chaque case a son numéro" || { echo "NON  $1 : chaque case a son numéro"; faux=1; }
  for q in $TOUS; do suite $q | grep -qF "$2" && echo "OUI  $1 : « $2 » est là chez $q" || { echo "NON  $1 : « $2 » est là chez $q"; faux=1; }; done
  [ -z "${VOIR:-}" ] || for q in $TOUS; do suite "$q" | tr '\n' '|'; echo; done; }
# Ce mot est dans une case, chez les deux.
la() { for q in $TOUS; do suite $q | grep -qF "$1" && echo "OUI  « $1 » est là chez $q" || { echo "NON  « $1 » est là chez $q"; faux=1; }; done; }
# Fermé comme par une relance (SIGTERM, à lui seul), puis rouvert sur le même dossier, avec ce binaire et le réseau rendu.
rouvrir() { local p v=EXE_$1; for p in $(pgrep -f -- "^${!v}( |\$)"); do
  tr '\0' '\n' < "/proc/$p/environ" 2>/dev/null | grep -qx "HOME=$D/$1" && kill -TERM "$p"; done; sleep 2; "$1" arreter
  printf -v "$v" %s "$2"; rendre "$1"; demarrer "$1" "s$1-$RANDOM"; sleep 6; }
finir() { local q; for q in $TOUS; do rendre $q; $q arreter; kill "$(cat "$D/reseau-$q.pid")"; done; pkill -s "$(cat "$D/relais.pid")"; }
[ -n "${GARDER:-}" ] || trap finir EXIT
for _ in $(seq 60); do curl -s -m1 -o /dev/null "http://127.0.0.1:$PORT" && break; sleep 0.5; done
demarrer A sA & demarrer B sB1 & { [ -z "${TROIS:-}" ] || demarrer C sC & } ; sleep 6
(A porte lire > /dev/null 2>&1 &); sleep 3; A touche Tab; sleep 0.2; A touche Return; sleep 1
palette A collaborer; A touche Return; sleep 1.5; A touche Return; sleep 1.5; A touche Escape
# Le code pour administrer, dans la maison de l'essai : l'IA de B n'attend alors aucun accord de A.
souvenir=$D/A/state/glucose/canevas-partages.json; for _ in $(seq 20); do [ -s "$souvenir" ] && break; sleep 0.5; done
grep -oE 'glucose-admin-[A-Za-z0-9_-]+' "$souvenir" | head -1 > "$D/code.txt"
[ -s "$D/code.txt" ] || { A capture "$D/pas-partage.png"; echo "Pas joué : A n'a pas de code"; exit 2; }
for q in B ${TROIS:+C}; do $q presse-ecrire "$(cat "$D/code.txt")"
  palette $q collaborer; $q touche Tab; sleep 0.3; $q touche Return; sleep 1.5; $q touche Return; sleep 1.5; $q touche Return; sleep 4; $q touche Escape; done

# Quatre images, leur storyboard, un mot dans chaque case ; la même vue chez les deux.
A porte retirer ids=welcome-card > /dev/null; A clic 960 560
for c in f00 0f0 00f fa0; do python3 -I -c '
import struct, sys, zlib
c = bytes(int(d * 2, 16) for d in sys.argv[2]); L, H = 320, 180
b = lambda t, d: struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))
open(sys.argv[1], "wb").write(b"\x89PNG\r\n\x1a\n" + b(b"IHDR", struct.pack(">IIBBBBB", L, H, 8, 2, 0, 0, 0)) + b(b"IDAT", zlib.compress((b"\0" + c * L) * H)) + b(b"IEND", b""))' "$D/$c.png" $c; done
A presse-fichiers "$D/f00.png" "$D/0f0.png" "$D/00f.png" "$D/fa0.png"; A ctrl v; sleep 2; A ctrl a; sleep 0.5; palette A "Storyboard de la"; sleep 1
for q in $TOUS; do $q clic 1700 160; $q aller 960 560; $q molette 6 300; done; sleep 1.5
for q in $TOUS; do cases $q; done; k=0; for mot in un deux trois quatre; do k=$((k + 1)); ecrire A $k $mot; done; sleep 1.5
cases A; [ "$(suite A | wc -l)" = 4 ] && [ "$(suite A | cut -d' ' -f3 | tr '\n' ' ')" = "un deux trois quatre " ] || { A capture "$D/pas-pose.png" moitie; suite A; echo "Pas joué : les cases ne sont pas posées"; exit 2; }
