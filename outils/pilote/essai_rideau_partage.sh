#!/usr/bin/env bash
# **Un rideau ouvert aux autres, puis repris** : trois vrais Glucose dans un canevas partagé. A écrit « fermeun » dans son rideau,
# fermé : ni B ni C ne l'ont. A l'ouvre par le globe : ils le lisent, et « ouvertdeux » ensuite. A n'y pose pas de dossier. Le
# réseau de A tombe : le globe dit qu'il ne peut pas reprendre, et rien ne change. Il revient, A reprend, et écrit
# « repristrois » : ni B ni C ne l'ont jamais, ni dans leur document, ni dans leur histoire. B est dans le rideau quand A le
# reprend, C est dehors.
#
# `PERDUE=oui` : la salle reçoit la reprise, et A n'en a pas la réponse (`mandataire_muet.py`). D'ici son
# retour, il n'y écrit pas ; revenu, le rideau est repris, il y écrit, et rien n'en part.
#
#   bash outils/pilote/essai_rideau_partage.sh <dossier> <Glucose> [Glucose de C]
#
# Regarder `a-ouvert.png`, `b-voit.png` (le rideau d'A, en lecture seule), `a-dossier.png` (le refus), `a-coupe.png`, puis `b-dedans.png`
# (juste avant), `b-apres.png`, `c-apres.png`, `b-fin.png` ; perdue, `a-perdue.png`, `a-attend.png` (rien ne s'y écrit) et `a-revenu.png`. Zoom 1.
# Lance son relais local (port 8793 ; quand la réponse se perd, 8795, et 8794 pour A : les deux se jouent ensemble).
set -u
D=$1; ICI=$(cd "$(dirname "$0")" && pwd); EXE=$2; EXC=${3:-$2}; PERDUE=${PERDUE:-}
PORT=8793; [ -n "$PERDUE" ] && PORT=8795; RELAIS=http://127.0.0.1:$PORT
rm -rf "$D"; mkdir -p "$D"
A() { GLUCOSE_EXE=$EXE PILOTE_ETAT=/tmp/glucose-pilote-trio$PERDUE-a bash "$ICI/piloter.sh" "$@"; }
B() { GLUCOSE_EXE=$EXE PILOTE_ETAT=/tmp/glucose-pilote-trio$PERDUE-b bash "$ICI/piloter.sh" "$@"; }
C() { GLUCOSE_EXE=$EXC PILOTE_ETAT=/tmp/glucose-pilote-trio$PERDUE-c bash "$ICI/piloter.sh" "$@"; }
RELAIS_A=$RELAIS; [ -n "$PERDUE" ] && RELAIS_A=http://127.0.0.1:8794
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 40); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
# Le document et son histoire, tels que son disque les garde : ce que la salle lui a dit, déchiffré.
a_recu() { grep -aqrs "$2" "$D/${1,,}/state/glucose"; }
jamais() { a_recu "$1" "$2" && echo non || echo oui; }
texte() { "$1" touche t; sleep 0.4; "$1" clic "$2" "$3"; sleep 0.8; "$1" taper "$4"; sleep 0.4; "$1" touche Escape; sleep 0.4; }
vit() { local c; c=$(cat "/tmp/glucose-pilote-trio$PERDUE-${1,,}/compo") && [ -S "$c/glucose-agents.sock" ] && "$1" porte lire >/dev/null 2>&1; }
collaborer() { "$1" ctrlmaj p; sleep 0.8; "$1" taper collaborer; sleep 0.8; "$1" touche Return; sleep 1.5
  for _ in $(seq 1 "$2"); do "$1" touche Tab; sleep 0.3; done; "$1" touche Return; }
demarrer() { local r=$RELAIS; [ "$1" = A ] && r=$RELAIS_A
  "$1" demarrer "$D/${1,,}" "$D/${1,,}$2" GLUCOSE_RELAIS="$r" GLUCOSE_PERF=1 >/dev/null; }
reseau() { echo "$1" > "$D/reseau"; }
relais() { setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --inspector-port "$(($3 + 1000))" --persist-to "$4"' \
    _ "$D/relais.pid" "$ICI/../porte" "$PORT" "$D/salle" > "$D/relais.txt" 2>&1 &
  for _ in $(seq 60); do curl -s -m1 -o /dev/null "$RELAIS" && return; sleep 0.5; done; }
couper() { pkill -s "$(cat "$D/relais.pid")"; sleep 1.5; }
trap 'exit 143' TERM INT
trap 'A arreter; B arreter; C arreter; couper; [ -z "${MUET:-}" ] || kill "$MUET"' EXIT
# Chaque étape se joue chez les trois à la fois.
trois() { local p=() x; for x in A B C; do "$@" "$x" & p+=($!); done; wait "${p[@]}"; }
brouillon() { ls "$D/${1,,}"/state/glucose/brouillons/*.glucose > /dev/null 2>&1; }
# L'accord des agents se retient par document : chacun en a d'abord un, né d'un texte.
naitre() { demarrer "$1" 0; sleep 6; texte "$1" 1790 250 ne; juge "$(attendre brouillon "$1")" "$1 a un document"; sleep 1; "$1" arreter; demarrer "$1" 1; attendre vit "$1" >/dev/null; }
# Son nom, le code, puis « Ne pas enregistrer » son document à lui.
rejoindre() { [ "$1" = A ] && return; "$1" presse-ecrire "$(cat "$D/code.txt")"
  collaborer "$1" 1; sleep 1.5; "$1" touche Return; sleep 1.5; "$1" touche Return; sleep 1.5; "$1" touche Tab; sleep 0.3; "$1" touche Return; sleep 5
  "$1" touche Escape; }
relais
[ -n "$PERDUE" ] && { reseau ouvert; python3 -I "$ICI/mandataire_muet.py" 8794 "$PORT" "$D/reseau" > "$D/muet.txt" & MUET=$!; sleep 1; }
trois naitre; sleep 2
A porte poser-texte devant > /dev/null
A porte poser-membrane id=porte titre=porte x=100 y=700 largeur=900 hauteur=600 >/dev/null
collaborer A 0; sleep 1.5; A touche Return; sleep 3
A presse-lire > "$D/code.txt"; A touche Escape
trois rejoindre
for x in B C; do juge "$(attendre a_recu $x devant)" "$x a rejoint"; done

palette() { "$1" ctrlmaj p; sleep 0.8; "$1" taper "$2"; sleep 0.8; "$1" touche Return; sleep 1.5; }
b=$(A porte lire | python3 -c 'import json,sys
for n in json.load(sys.stdin)["noeuds"]:
    if n["id"]=="porte": b=n["boite"]; print(b["x"],b["y"],b["largeur"],b["hauteur"])')
prendre() { local x y; "$1" touche f; sleep 1; read -r x y <<< "$("$1" viser $b centre | tail -1)"; "$1" clic "$x" "$y"; sleep 1; }
languette() { "$1" languette "$2" && { sleep 0.5; "$1" presser; sleep 0.2; "$1" relacher; sleep 1.5; }; }
# Un `Échap` de trop ramène du rideau à sa membrane : on y rentre avant de toucher à son globe.
globe() { "$1" languette partager > /dev/null 2>&1 || languette "$1" ouvrir; languette "$1" partager; }
prendre A; palette A "entrer dans la membrane"; languette A creer
texte A 960 400 fermeun; sleep 1.5; juge "$(attendre a_recu A fermeun)" "A écrit dans son rideau fermé"
sleep 3; for x in B C; do juge "$(jamais $x fermeun)" "fermé, $x n'en a rien"; done

globe A; A capture "$D/a-question.png"; A touche Tab; sleep 0.3; A touche Return; sleep 1
for x in B C; do juge "$(attendre a_recu $x fermeun)" "ouvert, $x le reçoit"; done
texte A 960 600 ouvertdeux; for x in B C; do juge "$(attendre a_recu $x ouvertdeux)" "$x reçoit la suite"; done
A capture "$D/a-ouvert.png"
prendre B; palette B "entrer dans la membrane"; languette B ouvrir; B capture "$D/b-voit.png"
palette A "outil dossier"; A clic 960 800; sleep 0.5; A capture "$D/a-dossier.png"; A touche Escape

dedans() { prendre "$1"; palette "$1" "entrer dans la membrane"; languette "$1" ouvrir; }
# Ce que B et C voient, l'un dedans et l'autre dehors, juste après la reprise.
apres() { sleep 3; B capture "$D/b-apres.png"; C touche f; sleep 1; C capture "$D/c-apres.png"; }
reprendre() { globe A; A touche Tab; sleep 0.3; A touche Return; }
if [ -z "$PERDUE" ]; then
  couper; sleep 2; globe A; A capture "$D/a-coupe.png"; A touche Escape
  relais; texte B 300 950 non; B touche Escape; sleep 1; B touche Escape; sleep 8
  dedans B; B capture "$D/b-dedans.png"; reprendre; apres; A capture "$D/a-repris.png"
else
  B capture "$D/b-dedans.png"; reseau muet; reprendre; apres; reseau coupe; sleep 2; A capture "$D/a-perdue.png"
  juge "$([ -s "$D/muet.txt" ] && echo oui || echo non)" "une réponse s'est perdue"
  A touche t; sleep 0.4; A clic 960 700; sleep 0.8; A capture "$D/a-attend.png"; reseau ouvert; sleep 10; A capture "$D/a-revenu.png"
fi
A languette partager > /dev/null 2>&1 || languette A ouvrir
texte A 960 750 repristrois; sleep 1.5; A capture "$D/a-ecrit.png"; juge "$(attendre a_recu A repristrois)" "A y écrit encore, repris"
A touche Escape; sleep 0.5; A touche Escape; sleep 1
A porte poser-texte tableau=main id=fin finfin >/dev/null; for x in B C; do juge "$(attendre a_recu $x finfin)" "$x reçoit encore"; done; sleep 2
for x in B C; do juge "$(jamais $x repristrois)" "repris, $x n'a rien de la suite"; done
for x in B C; do $x touche f; sleep 1; prendre $x; palette $x "entrer dans la membrane"; $x capture "$D/${x,,}-fin.png"; done
grep -h "retenu\|ici-" "$D"/a1/sortie.txt | head -5
exit $faux
