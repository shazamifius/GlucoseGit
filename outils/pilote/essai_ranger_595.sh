#!/usr/bin/env bash
# **« Ranger » à deux** (fiche 595) : deux vrais Glucose dans un canevas partagé rangent chacun à son tour, puis ensemble. À chaque fois,
# les deux portent les mêmes nœuds aux mêmes places, aucun n'en recouvre un autre, et un second « Ranger » ne bouge plus rien. Puis une IA
# écrit, et « Revenir » rend les places d'avant. Deux minutes.
#
#   GLUCOSE_EXE=<binaire> DIRE=<l'exemple dire_les_noeuds de glucose-core> [PORT=8971] [COMPTE=20] bash outils/pilote/essai_ranger_595.sh <dossier neuf>
set -u
D=$1; ICI=$(cd "$(dirname "$0")" && pwd); PORT=${PORT:-8971}; N=/tmp/glucose-pilote-595d-$PORT
EXE_A=$GLUCOSE_EXE; EXE_B=$GLUCOSE_EXE
[ -e "$D" ] && { echo "$D existe déjà : donner un dossier neuf" >&2; exit 2; }
mkdir -p "$D"
A() { GLUCOSE_EXE=$EXE_A PILOTE_ETAT=$N-a bash "$ICI/piloter.sh" "$@"; }
B() { GLUCOSE_EXE=$EXE_B PILOTE_ETAT=$N-b bash "$ICI/piloter.sh" "$@"; }
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 40); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
chez() { grep -aqs "$2" "$D/$1"/state/glucose/brouillons/*.glucose; }
palette() { "$1" ctrlmaj p; sleep 0.8; "$1" taper "$2"; sleep 0.8; "$1" touche Return; sleep 1.5; }
demarrer() { "$1" demarrer "$D/$1" "$D/$2" GLUCOSE_RELAIS="http://127.0.0.1:$PORT" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > /dev/null; }
# Chez B, un agent n'entre qu'avec l'accord de l'administrateur : on lit chaque document là où il s'écrit, et B écrit à la main.
autoriser() { ("$1" porte lire > /dev/null 2>&1 &); sleep 3; "$1" touche Tab; sleep 0.2; "$1" touche Return; sleep 1; }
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

# Une question, trois réponses et une note seule, semées loin les unes des autres ; `$1` les décale, pour que chaque tour ait à ranger.
semer() { local d=$1; A porte deplacer id="$Q" x=$((d)) y=$((d / 2)) > /dev/null; A porte deplacer id=r1 x=$((1500 + d)) y=900 > /dev/null
  A porte deplacer id=r2 x=$((-1300 - d)) y=700 > /dev/null; A porte deplacer id=r3 x=900 y=$((-700 - d)) > /dev/null
  A porte deplacer id=seule x=$((2600 + d)) y=$((-900 + d)) > /dev/null; sleep 0.5; }
ranger() { palette "$1" ranger; }
# Les boîtes des textes, et ceux qui se recouvrent.
boites() { grep -oE 'Text \{ id: "[-a-z0-9]+", x: [-0-9.]+, y: [-0-9.]+, width: Some\([0-9.]+\), height: Some\([0-9.]+\)' "$1"; }
separes() { boites "$1" | python3 -I -c 'import re, sys
L = [(m[1], *map(float, m.groups()[1:])) for m in re.finditer(r"id: \"([-\w]+)\", x: (\S+), y: (\S+), width: Some\((\S+?)\), height: Some\((\S+?)\)", sys.stdin.read())]
sys.exit(len(L) < 5 or any(a[0] < b[0] and a[1] < b[1]+b[3] and b[1] < a[1]+a[3] and a[2] < b[2]+b[4] and b[2] < a[2]+a[4] for a in L for b in L))'; }
# juger_tour <qui a rangé> : pareils, séparés, et un second « Ranger » ne bouge rien.
juger_tour() { sleep 1.5; juge "$(attendre memes)" "$1 : les deux portent la même chose"
  # La question et ses trois réponses : au moins trois ont bougé, sinon « Ranger » n'a pas vu la discussion.
  [ "$(comm -13 <(sort "$D/seme") <(boites "$D/A.noeuds" | sort) | wc -l)" -ge 3 ] && juge oui "$1 : la discussion s'est rangée" || juge non "$1 : la discussion s'est rangée"
  separes "$D/A.noeuds" && juge oui "$1 : rien ne se recouvre" || juge non "$1 : rien ne se recouvre"
  cp "$D/A.noeuds" "$D/range"; ranger B; ranger A; sleep 1.5; memes; cmp -s "$D/range" "$D/A.noeuds" && cmp -s "$D/range" "$D/B.noeuds" && juge oui "$1 : ranger encore ne bouge rien" || juge non "$1 : ranger encore ne bouge rien"; }
pose() { attendre memes > /dev/null; boites "$D/A.noeuds" > "$D/seme"; }

A porte retirer ids=t0 > /dev/null; A porte retirer ids=welcome-card > /dev/null
# La question est écrite à la main : une IA qui se répond à elle-même ne fait pas une discussion.
A touche t; sleep 0.4; A clic 960 540; sleep 1; A taper "Pourquoi le ciel est bleu ?"; A touche Escape; sleep 0.4; A touche Escape; sleep 1
Q=$(A porte lire tableau=main | python3 -I -c 'import json, sys; print(next(n["id"] for n in json.load(sys.stdin)["noeuds"] if (n.get("debut") or n.get("texte") or "").startswith("Pourquoi")))')
[ -n "$Q" ] || { echo "Pas joué : la question ne s'est pas écrite"; exit 2; }
A porte poser-texte id=r1 x=1500 y=900 "L'air disperse mieux la lumière bleue que la rouge : c'est la diffusion de Rayleigh." > /dev/null
A porte poser-texte id=r2 x=-1300 y=700 "Le soir, elle traverse plus d'air : le bleu est déjà parti, il reste le rouge." > /dev/null
A porte poser-texte id=r3 x=900 y=-700 "Sur la Lune, sans air, le ciel est noir en plein jour." > /dev/null
A porte poser-texte id=seule x=2600 y=-900 "Une note sans lien." > /dev/null
A porte relier id=f1 source=r1 cible="$Q" texte=réponse > /dev/null; A porte relier id=f2 source=r2 cible=r1 texte=réponse > /dev/null
A porte relier id=f3 source=r3 cible="$Q" texte=réponse > /dev/null
semer 40; pose; ranger A; juger_tour "A range"
semer 90; pose; ranger B; juger_tour "B range"
semer 150; pose; ranger A & pa=$!; ranger B; wait "$pa"; juger_tour "ensemble"
A capture "$D/A.png" moitie; B capture "$D/B.png" moitie

# COMPTE=<n> : B range n fois pendant qu'une main déplace un nœud du fil chez A, deux fois par seconde — combien se retirent (🐞 380).
if [ -n "${COMPTE:-}" ]; then
  retraits() { cat "$D"/B/state/glucose/brouillons/*.glucose | grep -ao 'Rangement défait' | wc -l; }
  avant=$(retraits); touch "$D/bouge"
  (k=0; while [ -e "$D/bouge" ]; do k=$((k + 1)); A porte deplacer id=r1 x=$((3000 + k % 7 * 90)) y=$((1200 + k % 5 * 70)) > /dev/null; sleep 0.4; done) & bouge=$!
  for _ in $(seq "$COMPTE"); do ranger B; done; rm "$D/bouge"; wait "$bouge"; sleep 3
  echo "     $(($(retraits) - avant)) rangements retirés sur $COMPTE"; juge "$(attendre memes)" "le compte : les deux portent la même chose"
fi

# « Revenir », après qu'une IA a écrit.
semer 200; pose; ranger A; sleep 0.5
A porte ecrire id=r1 ajouter=true texte=" Une IA vient d'allonger ce texte, et ce qui est dessous descend d'autant. Encore une phrase." > /dev/null
A porte poser-texte id=neuf x=-2500 y=-1500 "Posé depuis par une IA." > /dev/null; sleep 0.5; A capture "$D/message.png"
[ -n "${BOUTON:-}" ] || { echo "« Revenir » pas joué : BOUTON=\"x y\", lu sur $D/message.png"; exit $faux; }
# shellcheck disable=SC2086
A clic $BOUTON; sleep 2; juge "$(attendre memes)" "revenu : les deux portent la même chose"
places() { grep -vE '"(neuf)"' | grep -oE 'id: "[-a-z0-9]+", x: [-0-9.]+, y: [-0-9.]+'; }
[ "$(places < "$D/seme")" = "$(boites "$D/A.noeuds" | places)" ] && juge oui "revenu : chacun à sa place d'avant" || juge non "revenu : chacun à sa place d'avant"
grep -q "vient d'allonger" "$D/A.noeuds" && grep -q '"neuf"' "$D/A.noeuds" && juge oui "revenu : ce que l'IA a écrit reste" || juge non "revenu : ce que l'IA a écrit reste"
A capture "$D/revenu.png" moitie; exit $faux
