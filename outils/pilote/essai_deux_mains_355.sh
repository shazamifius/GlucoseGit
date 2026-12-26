#!/usr/bin/env bash
# **Deux appareils glissent la même note sans se voir** (🐞 355, fiche 585 § 3) : trois notes aux places pleines de décimales, une salle
# locale, le réseau coupé ; chacun glisse les trois, puis le réseau revient. Les deux fichiers doivent dire les mêmes places.
# Puis chacun rouvre deux fois sans rien toucher : le nombre de lettres de la salle ne doit pas monter.
#
#   UN=<binaire> DEUX=<binaire> [PORT=8795] [COPIE=1] bash outils/pilote/essai_deux_mains_355.sh <dossier neuf>
#
# UN et DEUX peuvent être deux versions : jamais pire qu'entre deux anciennes. Code 0 si tout est égal et que rien ne part.
set -u
D=$1; ICI=$(cd "$(dirname "$0")" && pwd); PORT=${PORT:-8795}; RELAIS=http://127.0.0.1:$PORT; N=/tmp/glucose-pilote-355-$PORT
[ -e "$D" ] && { echo "$D existe déjà : donner un dossier neuf" >&2; exit 2; }
mkdir -p "$D"
A() { PILOTE_ETAT=$N-a GLUCOSE_EXE=$UN bash "$ICI/piloter.sh" "$@"; }
B() { PILOTE_ETAT=$N-b GLUCOSE_EXE=$DEUX bash "$ICI/piloter.sh" "$@"; }
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 180); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
palette() { "$1" ctrlmaj p; sleep 0.8; "$1" taper "$2"; sleep 0.8; "$1" touche Return; }
demarrer() { "$1" demarrer "$D/$1" "$D/$2" GLUCOSE_RELAIS="$RELAIS" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > /dev/null; }
# Le SIGTERM d'une fermeture, au seul Glucose de cette maison ; puis son compositeur.
fermer() { local p; for p in $(pgrep -f 'glucose'); do
  { tr '\0' '\n' < "/proc/$p/environ"; } 2>/dev/null | grep -qx "HOME=$D/$1" && [ "$(readlink "/proc/$p/exe")" = "$(readlink -f "$2")" ] && kill -TERM "$p"
  done; sleep 2.5; "$1" arreter; }
relais() { setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --inspector-port "$(($3 + 1000))" --persist-to "$4"' \
    _ "$D/relais.pid" "$ICI/../porte" "$PORT" "$D/salle" > "$D/relais.txt" 2>&1 &
  for _ in $(seq 60); do curl -s -m1 -o /dev/null "$RELAIS" && return; sleep 0.5; done; echo "la salle locale ne répond pas" >&2; exit 2; }
couper() { pkill -s "$(cat "$D/relais.pid")"; sleep 1.5; }
trap 'A arreter; B arreter; couper' EXIT
fichier() { ls -t "$D/$1"/state/glucose/brouillons/*.glucose 2>/dev/null | head -1; }
# Les places, toutes leurs décimales, lues sans le code de Glucose.
places() { python3 -I "$ICI/../format/lire_glucose.py" "$(fichier "$1")" 2>/dev/null | python3 -I -c '
import json, sys
def noeuds(x):
    if isinstance(x, dict):
        if "texte" in x and "x" in x: yield x
        x = list(x.values())
    if isinstance(x, list):
        for y in x: yield from noeuds(y)
for t, x, y in sorted({(str(n["texte"]).strip(), n["x"], n["y"]) for n in noeuds(json.load(sys.stdin)) if "note" in str(n["texte"])}): print(t, repr(x), repr(y))'; }
retenu() { grep -oE '"retenu": ?[0-9]+' "$D/$1/state/glucose/canevas-partages.json" 2>/dev/null | grep -oE '[0-9]+' | sort -n | tail -1; }
egaux() { [ "$(retenu A)" -ge "$((parti + 6))" ] 2>/dev/null && [ "$(retenu A)" = "$(retenu B)" ]; }
revenus() { grep -qs 'canevas partagé : revenu' "$D/a$1/sortie.txt" && grep -qs 'canevas partagé : revenu' "$D/b$1/sortie.txt"; }
trois() { [ "$(places "$1" | wc -l)" = 3 ]; }

relais
demarrer A a0 & demarrer B b0 & sleep 6
(A porte lire > /dev/null 2>&1 &); sleep 3; A clic 960 604; sleep 2 # la première demande d'une IA pose sa question : un clic l'accorde
A porte poser-texte id=n1 texte="note un" x=0.1 y=-300.7 largeur=260 > /dev/null
A porte poser-texte id=n2 texte="note deux" x=700.3 y=33.3 largeur=260 > /dev/null
A porte poser-texte id=n3 texte="note trois" x=1400.7 y=66.6 largeur=260 > /dev/null
palette A collaborer; sleep 1.5; A touche Return; sleep 1.5; A touche Return; sleep 3
A presse-lire > "$D/code.txt" 2>/dev/null; A capture "$D/partage.png" moitie; A touche Escape
[ -s "$D/code.txt" ] || { echo "Pas joué : A n'a pas de code"; exit 2; }
B presse-ecrire "$(cat "$D/code.txt")"
palette B collaborer; sleep 1.5; B touche Tab; sleep 0.3; B touche Return; sleep 1.5; B touche Return; sleep 1.5; B touche Return; sleep 4; B touche Escape
[ "$(attendre trois B)" = oui ] || { B capture "$D/pas-rejoint.png" moitie; echo "Pas joué : B n'a pas les trois notes"; exit 2; }
for q in A B; do palette $q "Tout cadrer"; done; sleep 2; A touche Escape; B touche Escape; sleep 0.5
echo "au départ : $(places A | tr '\n' ';')"

# Chacun vise la note par la caméra de sa trace : le même geste, d'un vecteur à lui.
glisser() { local q=$1 note=$2 dx=$3 dy=$4 b x y
  b=$(places "$q" | grep "$note" | awk '{print $(NF-1), $NF}'); read -r x y < <("$q" viser $b 260 60 centre | tail -1)
  "$q" aller "$x" "$y"; sleep 0.3; "$q" presser; sleep 0.3; "$q" glisser "$x" "$y" $((x + dx)) $((y + dy)) 400 60; sleep 0.8; "$q" relacher; sleep 0.6; "$q" touche Escape; sleep 1; }
avant=$(places A); parti=$(retenu A); couper
# Les deux mains en même temps : elles ne se voient pas.
(for n in un deux trois; do glisser A $n 37 151; done) & main_a=$!; (for n in un deux trois; do glisser B $n -23 113; done) & wait $main_a $!
A capture "$D/seul-a.png" moitie; B capture "$D/seul-b.png" moitie
bouge() { [ "$(places "$1")" != "$avant" ]; }
juge "$(attendre bouge A)" "A a glissé ses notes sans réseau"; juge "$(attendre bouge B)" "B aussi"
relais; juge "$(attendre egaux)" "le réseau revient : les deux ont tout reçu"; sleep 1.5 # l'écriture des fichiers
places A > "$D/places-A.txt"; places B > "$D/places-B.txt"
A capture "$D/revenu-a.png" moitie; B capture "$D/revenu-b.png" moitie
python3 -I - "$D/places-A.txt" "$D/places-B.txt" <<'P'
import sys
a, b = ([l.rsplit(" ", 2) for l in open(f)] for f in sys.argv[1:])
ecart = max((abs(float(u) - float(v)) for p, q in zip(a, b) for u, v in zip(p[1:], q[1:])), default=None)
print("l'écart le plus grand entre les deux :", ecart, "px")
P
[ -s "$D/places-A.txt" ] && cmp -s "$D/places-A.txt" "$D/places-B.txt"; juge "$([ $? = 0 ] && echo oui || echo non)" "les deux fichiers disent les mêmes places, au bit près"
fermer A "$UN" & un=$!; fermer B "$DEUX" & wait $un $!; n=$(retenu A); echo "lettres dans la salle : A $n, B $(retenu B)"
for tour in 1 2; do
  demarrer A a$tour & demarrer B b$tour & sleep 3; attendre revenus $tour > /dev/null; sleep 3
  fermer A "$UN" & un=$!; fermer B "$DEUX" & wait $un $!
  echo "rouvert $tour fois : A $(retenu A), B $(retenu B)"
done
juge "$([ -n "$n" ] && [ "$(retenu A)" = "$n" ] && [ "$(retenu B)" = "$n" ] && echo oui || echo non)" "rouvrir sans rien toucher n'envoie rien"
# Rouvert, il relit ses lettres du cache : la salle ne redonne que la dernière. Une version d'avant n'a pas de copie.
if [ -n "${COPIE:-}" ]; then
  relus() { grep -ohE '[0-9]+ morceaux relus d.ici' "$D/$1/sortie.txt" | grep -oE '^[0-9]+' | tail -1; }
  for s in a1 b1 a2 b2; do juge "$([ "$(relus $s)" = "$n" ] && echo oui || echo non)" "$s relit ses $n lettres d'ici ($(relus $s))"; done
fi
exit $faux
