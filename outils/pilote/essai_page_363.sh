#!/usr/bin/env bash
# **Un long texte posé par cette version, et une version publiée qui l'étire, dans la même salle** (🐞 363). La neuve colle
# un texte de 200 lignes à côté d'un voisin ; l'ancienne le regarde, le déplace, puis l'ouvre et le ferme sans rien y écrire.
# Après chaque pas, la boîte du texte et du voisin chez les deux, et les gestes que chacune a écrits : au repos, aucun de
# plus, sinon les deux se répondent.
#
#   NEUF=<binaire> ANCIEN=<binaire publié> bash outils/pilote/essai_page_363.sh <dossier neuf>
#
# Lance et coupe une salle locale (port 8799). À l'œil : neuf-*.png et ancien-*.png.
set -u
D=$1; ICI=$(cd "$(dirname "$0")" && pwd); PORT=8799; RELAIS=http://127.0.0.1:$PORT
[ -e "$D" ] && { echo "$D existe déjà : donner un dossier neuf" >&2; exit 2; }
mkdir -p "$D"
A() { PILOTE_ETAT=/tmp/glucose-pilote-363a GLUCOSE_EXE=$NEUF bash "$ICI/piloter.sh" "$@"; }
B() { PILOTE_ETAT=/tmp/glucose-pilote-363b GLUCOSE_EXE=$ANCIEN bash "$ICI/piloter.sh" "$@"; }
palette() { "$1" ctrlmaj p; sleep 0.8; "$1" taper "$2"; sleep 0.8; "$1" touche Return; }
fichier() { ls -t "$D/maison-$1"/state/glucose/brouillons/*.glucose | head -1; }
# Ce que disent leurs fichiers, lus sans le code de Glucose ; la taille du fichier dit si quelqu'un écrit encore.
boites() { echo "== $1"; for q in A B; do python3 -I "$ICI/../format/lire_glucose.py" "$(fichier $q)" | Q=$q python3 -c '
import json, os, sys
def noeuds(x):
    if isinstance(x, dict):
        if "texte" in x and "x" in x: yield x
        x = list(x.values())
    if isinstance(x, list):
        for y in x: yield from noeuds(y)
for n in sorted(noeuds(json.load(sys.stdin)), key=lambda n: str(n["texte"])):
    t = str(n["texte"])
    if t.startswith(("Voisin", "Ligne 1 ")): print(os.environ["Q"], t[:7], *(round(n.get(k) or 0, 1) for k in ("x", "y", "largeur", "hauteur")))'
  stat -c "$q fichier %s octets" "$(fichier $q)"; done; }
setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --inspector-port "$(($3 + 1000))" --persist-to "$4"' \
  _ "$D/relais.pid" "$ICI/../porte" "$PORT" "$D/salle" > "$D/relais.txt" 2>&1 &
trap 'A arreter; B arreter; pkill -s "$(cat "$D/relais.pid")"' EXIT
for _ in $(seq 60); do curl -s -m1 -o /dev/null "$RELAIS" && break; sleep 0.5; done
curl -s -m1 -o /dev/null "$RELAIS" || { echo "la salle locale ne répond pas : $D/relais.txt"; exit 2; }
for q in A B; do $q demarrer "$D/maison-$q" "$D/sortie-$q" GLUCOSE_RELAIS="$RELAIS" GLUCOSE_PERF=1 \
  DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > /dev/null & done; wait %2 %3
sleep 5

poser() { "$1" touche t; sleep 0.5; "$1" clic "$2" "$3"; sleep 0.8; "$1" taper "$4"; sleep 0.8; "$1" touche Escape; sleep 0.6; "$1" touche Escape; }
poser A 1500 700 "Voisin"; sleep 1
palette A collaborer; sleep 1.5; A touche Return; sleep 1.5; A touche Return; sleep 3
A presse-lire > "$D/code.txt"; A touche Escape
B presse-ecrire "$(cat "$D/code.txt")"
palette B collaborer; sleep 1.5; B touche Tab; sleep 0.3; B touche Return; sleep 1.5; B touche Return; sleep 1.5
B touche Return; sleep 4; B touche Escape; sleep 1

A presse-ecrire "$(for i in $(seq 200); do printf 'Ligne %s du long texte\n\n' "$i"; done)"
A aller 900 400; sleep 0.3; A ctrl v; sleep 3
for q in A B; do palette $q "Tout cadrer"; sleep 1.5; $q touche Escape; done
A capture "$D/neuf-pose.png" moitie; B capture "$D/ancien-pose.png" moitie; boites "posé par la neuve"
sleep 8; boites "huit secondes sans rien toucher"

# Chez l'ancienne : le texte ouvert, puis fermé sans une lettre.
read -r _ _ _ x y l h < <(boites viser | grep "^B Ligne 1")
read -r X Y < <(B viser "$x" "$y" "$l" "$h" centre | tail -1)
B double "$X" "$Y"; sleep 1.5; B capture "$D/ancien-ouvert.png" moitie; B touche Escape; sleep 0.5; B touche Escape; sleep 3
boites "ouvert puis fermé par l'ancienne"
sleep 8; boites "huit secondes de plus"
for q in A B; do palette $q "Tout cadrer"; sleep 1.5; $q touche Escape; done
A capture "$D/neuf-fin.png" moitie; B capture "$D/ancien-fin.png" moitie
