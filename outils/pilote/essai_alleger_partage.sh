#!/usr/bin/env bash
# **« Alléger » un grand document partagé** : A partage un document de plusieurs centaines de longs textes, récrits plusieurs fois ;
# B le rejoint. A allège pendant que B écrit. Rien ne doit manquer, ni chez l'un ni chez l'autre ; A reste dans la salle, tué net
# aussitôt après il y revient, et ce que chacun écrit ensuite arrive.
#
#   GLUCOSE_EXE=<binaire> ANCIEN=<binaire de la beta.12 ou d'avant> bash outils/pilote/essai_alleger_partage.sh <dossier> [textes : 300]
#
# Le document de A est écrit par l'ancien : celui que Glucose écrit aujourd'hui est déjà léger, et « Alléger » n'y change rien.
#
# Lance et coupe lui-même une salle locale (`npx wrangler dev`, port 8805). À regarder : `a-allege.png`, ce que Glucose répond.
set -u
[ $# -ge 1 ] && [ -n "${GLUCOSE_EXE:-}" ] && [ -n "${ANCIEN:-}" ] || { sed -n '2,11p' "$0"; exit 2; }
D=$1; NB=${2:-300}; ICI=$(cd "$(dirname "$0")" && pwd); PORT=8805; RELAIS=http://127.0.0.1:$PORT
export GLUCOSE_EXE ICI
rm -rf "$D"; mkdir -p "$D"
A() { PILOTE_ETAT=/tmp/glucose-pilote-alleger-a bash "$ICI/piloter.sh" "$@"; }
B() { PILOTE_ETAT=/tmp/glucose-pilote-alleger-b bash "$ICI/piloter.sh" "$@"; }
export -f A B
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 60); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
# Ce que A montre des grands textes : combien, et leur empreinte. (Un agent ne lit que chez A.)
grands() { A porte lire niveau=complet 2> /dev/null | python3 -c '
import hashlib, json, sys
n = sorted((n["id"], n.get("texte", "")) for n in json.load(sys.stdin)["noeuds"] if n["id"][0] == "g")
print(len(n), hashlib.sha256(json.dumps(n).encode()).hexdigest()[:12])'; }
# Ce que B a gardé sur son disque : chaque grand texte finit par un mot à lui.
b_a_tout() { [ "$(grep -rahoE 'fin-[0-9]+-2' "$D/b/state/glucose" | sort -u | wc -l)" = "$NB" ]; }
b_a() { grep -raqsF "$1" "$D/b/state/glucose"; }
a_montre() { A porte lire cherche="$1" 2> /dev/null | grep -q "\"passage\"[^}]*$1"; }
texte() { "$1" touche t; sleep 0.4; "$1" clic "$2" "$3"; sleep 0.8; "$1" taper "$4"; sleep 0.4; "$1" touche Escape; sleep 0.4; "$1" touche Escape; sleep 0.4; }
demarrer() { "$1" demarrer "$D/${1,,}" "$D/$2" GLUCOSE_RELAIS="$RELAIS" GLUCOSE_PERF=1 > /dev/null; sleep 4; }
palette() { "$1" ctrlmaj p; sleep 0.8; "$1" taper "$2"; sleep 0.8; "$1" touche Return; sleep 1.5; }
collaborer() { palette "$1" collaborer; for _ in $(seq 1 "$2"); do "$1" touche Tab; sleep 0.3; done; "$1" touche Return; sleep 1.5; "$1" taper "$3"; sleep 0.4; "$1" touche Return; }
# L'accord des agents se retient par document : chacun en a d'abord un, né d'un texte.
naitre() { demarrer "$1" "${1,,}0"; "$1" touche t; sleep 0.4; "$1" clic 1790 250; sleep 0.8; "$1" taper ne; sleep 0.4; "$1" touche Escape; sleep 0.4
  "$1" touche Escape; for _ in $(seq 20); do ls "$D/${1,,}"/state/glucose/brouillons/*.glucose > /dev/null 2>&1 && break; sleep 0.5; done; sleep 1; "$1" arreter; demarrer "$1" "${1,,}1"; }
tuer() { local p; for p in $(pgrep -f -- "^$GLUCOSE_EXE( |\$)"); do
  tr '\0' '\n' < "/proc/$p/environ" 2>/dev/null | grep -qx "HOME=$D/${1,,}" && kill -KILL "$p"; done; sleep 1; "$1" arreter; }
fichier() { ls -S "$D"/a/state/glucose/brouillons/*.glucose | head -1; }
# De longs textes tous différents, d'une graine : le même essai d'une fois sur l'autre.
ecrire() { A porte poser-texte id="g$1" x=$(($1 % 30 * 700)) y=$(($1 / 30 * 900)) "$(python3 -c '
import random, sys
r = random.Random(sys.argv[1]); print(" ".join("".join(r.choice("aeioubcdlmnprstv") for _ in range(r.randint(3, 9))) for _ in range(350)), "fin-" + sys.argv[1])' "$1-$2")" > /dev/null; }
export -f ecrire

curl -s -m1 -o /dev/null "$RELAIS" && { echo "le port $PORT est pris : une autre salle répondrait à la place de celle-ci"; exit 2; }
setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --inspector-port "$(($3 + 1000))" --persist-to "$4"' \
  _ "$D/relais.pid" "$ICI/../porte" "$PORT" "$D/salle" > "$D/relais.txt" 2>&1 &
trap 'exit 143' TERM INT
trap 'A arreter; B arreter; pkill -s "$(cat "$D/relais.pid")"' EXIT
for _ in $(seq 60); do curl -s -m1 -o /dev/null "$RELAIS" && break; sleep 0.5; done
curl -s -m1 -o /dev/null "$RELAIS" || { echo "la salle locale ne répond pas : $D/relais.txt"; exit 2; }

NEUF=$GLUCOSE_EXE; GLUCOSE_EXE=$ANCIEN
naitre A & a=$!; GLUCOSE_EXE=$NEUF naitre B & wait $a $!
for tour in 1 2; do seq 1 "$NB" | xargs -P 6 -I{} bash -c "ecrire {} $tour"; done
A arreter; GLUCOSE_EXE=$NEUF; demarrer A a1b
collaborer A 0 Alice; sleep 3; A presse-lire > "$D/code.txt"; A touche Escape
B presse-ecrire "$(cat "$D/code.txt")"; collaborer B 1 Bob; sleep 1.5; B touche Return; sleep 1.5; B touche Tab; sleep 0.3; B touche Return; sleep 4; B touche Escape
B capture "$D/b-rejoint.png"; juge "$(attendre b_a_tout)" "B a les $NB textes"; tout=$(grands); echo "     A montre : $tout"

avant=$(stat -c %s "$(fichier)")
A ctrl h; sleep 2; A capture "$D/a-temps.png"
read -r x y <<< "${ALLEGER:-197 107}"  # la place d'« Alléger » dans le panneau, à 1920 × 1080
A clic "$x" "$y"; texte B 1790 500 pendant
juge "$(attendre test -n "$(ls "$D"/a/state/glucose/brouillons/recuperation 2> /dev/null)")" "l'ancien fichier est gardé"
sleep 2; A capture "$D/a-allege.png"; tuer A
apres=$(stat -c %s "$(fichier)"); echo "     le fichier : $avant octets, puis $apres"
juge "$([ "$apres" -lt "$avant" ] && echo oui || echo non)" "il est plus léger"
texte B 1790 700 absent
demarrer A a2; juge "$(attendre a_montre absent)" "A, rouvert, revient dans la salle"
juge "$(attendre a_montre pendant)" "ce que B écrivait pendant est là"
juge "$([ "$(grands)" = "$tout" ] && echo oui || echo non)" "aucun des grands textes n'a changé"
A porte poser-texte id=apres x=-900 y=600 apres > /dev/null; juge "$(attendre b_a apres)" "ce que A écrit ensuite arrive"
exit $faux
