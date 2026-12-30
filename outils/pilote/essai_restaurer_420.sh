#!/usr/bin/env bash
# **Restaurer sans effacer les autres sans le savoir** (🐞 420, fiche 618) : deux vrais Glucose dans un canevas partagé.
# 1. B récrit un texte de sa main, l'IA de A en pose un autre ; A regarde le passé, lit la ligne rouge, restaure ; B lit la phrase, puis
#    A fait `Ctrl+Z`. `a-ligne.png`, `b-phrase.png` : à regarder.
# 2. La même, A sur un écran de téléphone (`a-ligne.png` : la ligne et les boutons y tiennent-ils ?). Rien ne s'y clique.
# 3. Seul : aucun mot de plus (`a-ligne.png`), et le premier clic restaure.
# 4. La ligne affichée, A se fige ; un texte de B arrive, A clique, puis A repart : ce texte n'est jamais retiré sans avoir été dit.
#    `a-croise.png` : ce que A lit.
#
#   GLUCOSE_EXE=<binaire> DIRE=<dire_les_noeuds> bash outils/pilote/essai_restaurer_420.sh <dossier neuf>
#
# Les quatre se jouent ensemble, une minute environ. `SCENE=2` : elle seule. `PORTS=8931` : à côté d'un autre essai.
set -u
D=$(realpath -m "$1"); ICI=$(cd "$(dirname "$0")" && pwd); [ -e "$D" ] && { echo "$D existe déjà : un dossier neuf" >&2; exit 2; }
mkdir -p "$D"; export GLUCOSE_EXE
if [ -z "${SCENE:-}" ]; then
  for i in 1 2 3 4; do SCENE=$i bash "$0" "$D/$i" > "$D/$i.txt" 2>&1 & p[$i]=$!; done
  pire=0; for i in 1 2 3 4; do wait "${p[$i]}" || pire=1; cat "$D/$i.txt"; done; exit $pire
fi
PORT=$((${PORTS:-8881} + SCENE * 3)); RELAIS=http://127.0.0.1:$PORT
A() { PILOTE_ETAT=/tmp/glucose-pilote-420-$PORT-a bash "$ICI/piloter.sh" "$@"; }
B() { PILOTE_ETAT=/tmp/glucose-pilote-420-$PORT-b bash "$ICI/piloter.sh" "$@"; }
DIRE=${DIRE:-$ICI/../../target/debug/examples/dire_les_noeuds}
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $SCENE. $2"; else echo "NON  $SCENE. $2"; faux=1; fi; }
attendre() { for _ in $(seq 24); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
collaborer() { "$1" ctrlmaj p; sleep 0.8; "$1" taper collaborer; sleep 0.8; "$1" touche Return; sleep 1.5
  for _ in $(seq 1 "$2"); do "$1" touche Tab; sleep 0.3; done; "$1" touche Return; }
demarrer() { [ "$1$SCENE" = A2 ] && export PILOTE_ECRAN=1080x2400 PILOTE_ECHELLE=2.75
  "$1" demarrer "$D/${1,,}" "$D/${1,,}1" GLUCOSE_PERF=1 GLUCOSE_RELAIS="$RELAIS" DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > /dev/null 2>&1; sleep 4; }
porte_les() { cp "$(ls -t "$D/${1,,}"/state/glucose/brouillons/*.glucose | head -1)" "$D/$1.copie" && "$DIRE" "$D/$1.copie" 2>/dev/null | grep -q "$2"; }
sans() { ! porte_les "$1" "$2"; }
trap 'exit 143' TERM INT
trap '[ -n "${GEL:-}" ] && kill -CONT "$GEL" 2>/dev/null; A arreter; B arreter; [ -e "$D/relais.pid" ] && pkill -s "$(cat "$D/relais.pid")"' EXIT
if [ "$SCENE" != 3 ]; then
  curl -s -m1 -o /dev/null "$RELAIS" && { echo "le port $PORT est pris" >&2; exit 2; }
  setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --inspector-port "$(($3 + 1000))" --persist-to "$4"' \
    _ "$D/relais.pid" "$ICI/../porte" "$PORT" "$D/salle" > "$D/relais.txt" 2>&1 &
  for _ in $(seq 60); do curl -s -m1 -o /dev/null "$RELAIS" && break; sleep 0.5; done
  demarrer B &
fi
demarrer A & wait %demarrer 2>/dev/null; wait $!; sleep 1

autoriser() { "$1" porte lire > /dev/null 2>&1; sleep 1; "$1" touche Tab; sleep 0.2; "$1" touche Return; sleep 1; }
autoriser A
BIENVENUE=$(A porte lire | python3 -I -c 'import json,sys; print(json.load(sys.stdin)["noeuds"][0]["id"])')
A porte retirer ids="$BIENVENUE" > /dev/null
A porte poser-texte id=c1 x=0 y=0 texte="avant" > /dev/null; sleep 0.6
if [ "$SCENE" != 3 ]; then
  collaborer A 0; sleep 1.5; A touche Return; sleep 3; A presse-lire > "$D/code.txt"; A touche Escape
  B presse-ecrire "$(cat "$D/code.txt")"
  collaborer B 1; sleep 1.5; B touche Return; sleep 1.5; B touche Return; sleep 4; B touche Escape
  juge "$(attendre porte_les B '"avant"')" "B a rejoint"
  B double $(B viser 0 0 240 52 centre); sleep 0.5; B touche End; B taper " de Bob"; sleep 0.3; B touche Escape; B touche Escape
  juge "$(attendre porte_les A 'de Bob')" "A reçoit ce que B écrit"
fi
# L'IA de A : celle de B attendrait l'accord de l'administrateur.
A porte poser-texte id=c2 x=0 y=300 texte="de mon IA" > /dev/null
juge "$(attendre porte_les A 'IA"')" "A porte le texte de l'IA"
A ctrl h; sleep 1.5; A capture "$D/a-machine.png"
# Un cran après « avant » : la réglette commence à 14 et fait 296 de large.
N=$(A porte histoire nombre=1 | python3 -I -c 'import json,sys; g=json.load(sys.stdin)["gestes"]; print(max(x["rang"] for x in g))')
POSE=$(A porte histoire noeud=c1 nombre=50 | python3 -I -c 'import json,sys; g=json.load(sys.stdin)["gestes"]; print(min(x["rang"] for x in g))')
echo "gestes : $N ; « avant » posé au $POSE"
# Au téléphone, elle commence à 38 et fait 816 de large.
[ "$SCENE" = 2 ] && { A clic $((38 + 816 * POSE / N)) 300; sleep 1.5; A capture "$D/a-ligne.png"; exit $faux; }
A clic $((14 + 296 * POSE / N)) 152; sleep 1.5; A capture "$D/a-ligne.png" moitie
if [ "$SCENE" = 4 ]; then
  for p in $(pgrep -f "^$(realpath "$GLUCOSE_EXE")"); do
    tr '\0' '\n' < "/proc/$p/environ" 2>/dev/null | grep -qxF "XDG_STATE_HOME=$D/a/state" && GEL=$p
  done
  [ -n "${GEL:-}" ] || { juge non "le Glucose de A se trouve"; exit 1; }
  kill -STOP "$GEL"
  B touche t; sleep 0.4; B clic 1500 800; sleep 0.8; B taper "arrive avant le clic"; sleep 0.3; B touche Escape; B touche Escape
  juge "$(attendre porte_les B 'arrive avant')" "B l'a écrit pendant que A est figé"; sleep 1
  A clic 220 186; sleep 0.3; kill -CONT "$GEL"; sleep 2; A capture "$D/a-croise.png" moitie
  if sans A 'de Bob'; then
    juge "$(attendre porte_les A 'arrive avant')" "restauré : le texte arrivé entre-temps est resté chez A"
    juge "$(attendre porte_les B 'arrive avant')" "et chez B"
  else
    juge "$(attendre porte_les A 'arrive avant')" "le clic s'est arrêté : A le porte, et rien n'est retiré"
    A clic 220 186; sleep 1.5; A capture "$D/a-second.png" moitie
    juge "$(attendre sans A 'arrive avant')" "le second clic, prévenu, restaure"
  fi
  grep -h "panicked" "$D"/*1/sortie.txt | head -5; exit $faux
fi
A clic 220 186; sleep 1.5; A capture "$D/a-rendu.png" moitie
juge "$(attendre sans A 'IA"')" "du premier clic, A a restauré"
if [ "$SCENE" = 1 ]; then
  juge "$(attendre sans B 'de Bob')" "B le reçoit"; sleep 1; B capture "$D/b-phrase.png" moitie
  A ctrl h; sleep 0.5; A ctrl z
  juge "$(attendre porte_les B 'de Bob')" "le Ctrl+Z de A rend à B son texte"
fi
grep -h "panicked" "$D"/*1/sortie.txt | head -5
exit $faux
