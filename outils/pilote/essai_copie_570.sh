#!/usr/bin/env bash
# **La copie des lettres ne fait rien manquer à personne** : deux vrais Glucose dans un canevas partagé, et la copie de B maltraitée
# pendant qu'il est fermé. À la fin, chacun écrit encore un texte ; A et B doivent porter les mêmes nœuds, mot pour mot.
#
#   GLUCOSE_EXE=<binaire de B> DIRE=<l'exemple dire_les_noeuds de glucose-core> [GLUCOSE_A=<binaire de A>] [PORT=8871] [AUTRE=<copie d'une autre salle>] \
#     bash outils/pilote/essai_copie_570.sh <dossier neuf> <saine|abimee|coupee|vieille|autre>
#
#   saine : rien ne lui arrive (avec GLUCOSE_A d'une version d'avant : les deux se comprennent) ; abimee : un octet changé au
#   milieu ; coupee : la fin perdue ; vieille : celle d'il y a vingt textes ; autre : celle d'une autre salle, sous ce nom-ci.
set -u
D=$1; CAS=$2; ICI=$(cd "$(dirname "$0")" && pwd); PORT=${PORT:-8871}; N=/tmp/glucose-pilote-570c-$PORT
EXE_B=$GLUCOSE_EXE; EXE_A=${GLUCOSE_A:-$GLUCOSE_EXE}
[ -e "$D" ] && { echo "$D existe déjà : donner un dossier neuf" >&2; exit 2; }
mkdir -p "$D"
A() { GLUCOSE_EXE=$EXE_A PILOTE_ETAT=$N-a bash "$ICI/piloter.sh" "$@"; }
B() { GLUCOSE_EXE=$EXE_B PILOTE_ETAT=$N-b bash "$ICI/piloter.sh" "$@"; }
faux=0
juge() { if [ "$1" = oui ]; then echo "$CAS OUI  $2"; else echo "$CAS NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 40); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
chez() { grep -aqs "$2" "$D/$1"/state/glucose/brouillons/*.glucose; }
palette() { "$1" ctrlmaj p; sleep 0.8; "$1" taper "$2"; sleep 0.8; "$1" touche Return; sleep 1.5; }
demarrer() { "$1" demarrer "$D/$1" "$D/$2" GLUCOSE_RELAIS="http://127.0.0.1:$PORT" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > /dev/null; }
arreter_b() { local p; for p in $(pgrep -f -- "^$EXE_B( |\$)"); do
  tr '\0' '\n' < "/proc/$p/environ" 2>/dev/null | grep -qx "HOME=$D/B" && kill -TERM "$p"; done; sleep 2; B arreter; }
copie() { find "$D/B/cache" -name '*.lettres' | head -1; }
ecrire() { for i in $(seq "$1" "$2"); do A porte poser-texte id="t$i" x=$((500 * (i % 10))) y=$((600 + 900 * (i / 10))) "texte$i. $long" > /dev/null; done; }
# Chez B, un agent n'entre qu'avec l'accord de l'administrateur : on lit chaque document là où il s'écrit, et B écrit à la main.
autoriser() { ("$1" porte lire > /dev/null 2>&1 &); sleep 3; "$1" touche Tab; sleep 0.2; "$1" touche Return; sleep 1; }
texte() { "$1" touche t; sleep 0.4; "$1" clic "$2" "$3"; sleep 1; "$1" taper "$4"; "$1" touche Escape; sleep 0.4; "$1" touche Escape; }
noeuds() { cp "$(ls -t "$D/$1"/state/glucose/brouillons/*.glucose | head -1)" "$D/$1.copie" && "$DIRE" "$D/$1.copie" > "$D/$1.noeuds"; }
memes() { noeuds A; noeuds B; [ -s "$D/A.noeuds" ] && cmp -s "$D/A.noeuds" "$D/B.noeuds"; }
setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --inspector-port "$(($3 + 1000))" --persist-to "$4"' \
  _ "$D/relais.pid" "$ICI/../porte" "$PORT" "$D/salle" > "$D/relais.txt" 2>&1 &
trap 'A arreter; B arreter; pkill -s "$(cat "$D/relais.pid")"' EXIT
for _ in $(seq 60); do curl -s -m1 -o /dev/null "http://127.0.0.1:$PORT" && break; sleep 0.5; done
demarrer A sA & demarrer B sB1 & sleep 6
autoriser A
A porte poser-texte id=t0 x=0 y=0 "premier" > /dev/null
palette A collaborer; A touche Return; sleep 1.5; A touche Return; sleep 3
A presse-lire > "$D/code.txt" 2>/dev/null; A touche Escape
[ -s "$D/code.txt" ] || { A capture "$D/pas-partage.png"; echo "Pas joué : A n'a pas de code"; exit 2; }
B presse-ecrire "$(cat "$D/code.txt")"
palette B collaborer; B touche Tab; sleep 0.3; B touche Return; sleep 1.5; B touche Return; sleep 1.5; B touche Return; sleep 4; B touche Escape
long=$(python3 -I -c 'import random; r = random.Random(570); print(" ".join("".join(r.choices("abcdefghijklmnopqrstuvwxyz", k=7)) for _ in range(400)))')
ecrire 1 10; juge "$(attendre chez B 'texte10\.')" "B a les dix premiers"
if [ "$CAS" = vieille ]; then
  arreter_b; cp "$(copie)" "$D/vieille.neuf"; mv "$D/vieille.neuf" "$D/vieille"; demarrer B sB2; sleep 3
fi
ecrire 11 30; juge "$(attendre chez B 'texte30\.')" "B a les trente"
arreter_b; c=$(copie); [ -s "$c" ] || { echo "Pas joué : B n'a pas de copie"; exit 2; }
avant=$(stat -c %s "$c")
case $CAS in
  saine) ;;
  abimee) python3 -I -c 'import sys
f = open(sys.argv[1], "r+b"); m = f.seek(0, 2) // 2; f.seek(m); o = f.read(1)[0]; f.seek(m); f.write(bytes([o ^ 255]))' "$c" ;;
  coupee) truncate -s $((avant * 2 / 3)) "$c" ;;
  vieille) cp "$D/vieille" "$c" ;;
  autre) for _ in $(seq 240); do [ -s "$AUTRE" ] && break; sleep 0.5; done; cp "$AUTRE" "$c" ;;
  *) echo "cas inconnu : $CAS"; exit 2 ;;
esac
A porte poser-texte id=neuf x=0 y=-900 "ecritpendantlabsence" > /dev/null
demarrer B sB3; juge "$(attendre chez B ecritpendantlabsence)" "B rouvre et reçoit ce qu'il a manqué"
sleep 2; texte B 300 950 "ecritparbauretour"
juge "$(attendre chez A ecritparbauretour)" "A reçoit ce que B écrit au retour"
juge "$(attendre memes)" "les mêmes nœuds, mot pour mot : $(wc -l < "$D/A.noeuds") chez A, $(wc -l < "$D/B.noeuds") chez B"
arreter_b; echo "$CAS : copie de $avant octets avant, $(stat -c %s "$(copie)") après"
exit $faux
