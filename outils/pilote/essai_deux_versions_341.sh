#!/usr/bin/env bash
# **Une version publiée et celle-ci, dans la même salle** (🐞 341) : dans la même membrane minimisée, chacune pose un
# texte d'un clic. Les deux canevas doivent dire les mêmes boîtes, et le texte de la nouvelle être sous sa main.
#
#   NEUF=<binaire> ANCIEN=<binaire publié> bash outils/pilote/essai_deux_versions_341.sh <dossier neuf>
#
# Lance et coupe lui-même une salle locale (port 8797). Il imprime les boîtes ; à l'œil : neuf.png et ancien.png, vue
# « Tout cadrer ».
set -u
D=$1; ICI=$(cd "$(dirname "$0")" && pwd); PORT=8797; RELAIS=http://127.0.0.1:$PORT
[ -e "$D" ] && { echo "$D existe déjà : donner un dossier neuf" >&2; exit 2; }
mkdir -p "$D"
A() { PILOTE_ETAT=/tmp/glucose-pilote-341a GLUCOSE_EXE=$NEUF bash "$ICI/piloter.sh" "$@"; }
B() { PILOTE_ETAT=/tmp/glucose-pilote-341b GLUCOSE_EXE=$ANCIEN bash "$ICI/piloter.sh" "$@"; }
palette() { "$1" ctrlmaj p; sleep 0.8; "$1" taper "$2"; sleep 0.8; "$1" touche Return; }
# La première demande d'une IA pose sa question : un clic l'accorde.
accorder() { ("$1" porte lire >/dev/null 2>&1 &); sleep 3; "$1" capture "$D/question-$1.png" moitie; "$1" clic 960 604; sleep 2; }
# Ce que dit son fichier, lu sans le code de Glucose : l'ancienne n'a pas à laisser entrer d'IA.
boites() { python3 -I "$ICI/../format/lire_glucose.py" "$(ls -t "$D/maison-$1"/state/glucose/brouillons/*.glucose | head -1)" | python3 -c '
import json, sys
def noeuds(x):
    if isinstance(x, dict):
        if "texte" in x and "x" in x: yield x
        x = list(x.values())
    if isinstance(x, list):
        for y in x: yield from noeuds(y)
for n in sorted(noeuds(json.load(sys.stdin)), key=lambda n: str(n["texte"])):
    if "pose par" in str(n["texte"]): print(json.dumps(n, ensure_ascii=False, sort_keys=True))'; }
setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --inspector-port "$(($3 + 1000))" --persist-to "$4"' \
  _ "$D/relais.pid" "$ICI/../porte" "$PORT" "$D/salle" > "$D/relais.txt" 2>&1 &
trap 'A arreter; B arreter; pkill -s "$(cat "$D/relais.pid")"' EXIT
for _ in $(seq 60); do curl -s -m1 -o /dev/null "$RELAIS" && break; sleep 0.5; done
curl -s -m1 -o /dev/null "$RELAIS" || { echo "la salle locale ne répond pas : $D/relais.txt"; exit 2; }
for q in A B; do $q demarrer "$D/maison-$q" "$D/sortie-$q" GLUCOSE_RELAIS="$RELAIS" GLUCOSE_PERF=1 \
  DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > /dev/null; done
sleep 8

accorder A
A porte poser-membrane id=m titre="Réduite" x=0 y=0 largeur=1200 hauteur=700 > /dev/null
A porte poser-texte id=a texte="Avant" x=40 y=80 largeur=160 dans=m > /dev/null
palette A "Tout cadrer"; sleep 2
read -r X Y < <(python3 "$ICI/viser.py" "$D/sortie-A/sortie.txt" 0 0 1200 700 sw); A clic $((X + 30)) $((Y - 30)); sleep 0.8
palette A "Entrer dans la membrane"; sleep 2
read -r X Y < <(python3 "$ICI/viser.py" "$D/sortie-A/sortie.txt" languette minimiser) || exit 1
A clic "$X" "$Y"; sleep 1.5; A touche Escape; sleep 0.8
A porte poser-texte id=loin texte="Loin" x=2000 y=500 largeur=160 dans=m > /dev/null

palette A collaborer; sleep 1.5; A touche Return; sleep 1.5; A touche Return; sleep 3
A presse-lire > "$D/code.txt"; A capture "$D/partage.png" moitie; A touche Escape
B presse-ecrire "$(cat "$D/code.txt")"
palette B collaborer; sleep 1.5; B touche Tab; sleep 0.3; B touche Return; sleep 1.5; B touche Return; sleep 1.5
B touche Return; sleep 4; B touche Escape; sleep 1
for q in A B; do palette $q "Tout cadrer"; sleep 2; $q touche Escape; sleep 0.5; done
poser() { "$1" touche t; sleep 0.5; "$1" clic "$2" "$3"; sleep 0.8; "$1" taper "$4"; sleep 0.8; "$1" touche Escape; sleep 0.6; "$1" touche Escape; }
poser A 860 560 "pose par la neuve"; sleep 2
poser B 1100 660 "pose par l ancienne"; sleep 3
A capture "$D/neuf.png" moitie; B capture "$D/ancien.png" moitie
sleep 2
boites A > "$D/boites-A.txt"; boites B > "$D/boites-B.txt"
echo "== la neuve voit"; cat "$D/boites-A.txt"; echo "== l'ancienne voit"; cat "$D/boites-B.txt"
[ -s "$D/boites-A.txt" ] && cmp "$D/boites-A.txt" "$D/boites-B.txt" && echo "OUI  les deux voient les mêmes boîtes"
