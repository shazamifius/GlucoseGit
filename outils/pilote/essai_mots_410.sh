#!/usr/bin/env bash
# **Des mots écrits dans un texte qu'un autre supprime** (🐞 410, fiche 611) : deux vrais Glucose dans un canevas partagé.
# 1. La salle reçoit les mots de A, puis la suppression de B, qui ne les avait pas lus (la ligne de B traîne).
# 2. La salle reçoit la suppression de B, puis les mots de A (la ligne de A traîne).
# 3. A tape encore quand le texte est supprimé, et finit sa phrase.
# 4. B supprime l'onglet où A écrit (🐞 412) : il ne revient pas, et A lit qui l'a supprimé, et où sont ses mots (`a-apres.png`).
# Après 1 et 2, B fait `Ctrl+Z` : le texte n'y est qu'une fois.
# Dit, pour chacune, si les mots sont chez A et chez B, si les deux documents sont pareils, et si la Time Machine de A les garde.
# Avant la réparation, 1 et 2 disent NON : `ATTENDU=perdu` le juge ainsi. Regarder les captures.
#
#   GLUCOSE_EXE=<binaire> [EXE_A=… EXE_B=…] bash outils/pilote/essai_mots_410.sh <dossier neuf>
#
# Les quatre scènes se jouent ensemble, chacune ses deux Glucose et sa salle : une minute environ. `SCENE=2` : elle seule.
# `SCENE=4 ECRAN_A=1080x2400 ECHELLE_A=2.75 OU_A="…" ONGLET_A="…"` : A sur un écran de téléphone (où sont son texte, son onglet).
# `PORTS=8931` : à côté d'un autre essai. Chacune lance son relais local (8841, 8851, 8861, 8871 ; +1, la ligne de B ; +2, celle de A). 1920 × 1080.
set -u
D=$(realpath -m "$1"); ICI=$(cd "$(dirname "$0")" && pwd); [ -e "$D" ] && { echo "$D existe déjà : un dossier neuf" >&2; exit 2; }
mkdir -p "$D"; export GLUCOSE_EXE
if [ -z "${SCENE:-}" ]; then
  for i in 1 2 3 4; do SCENE=$i bash "$0" "$D/$i" > "$D/$i.txt" 2>&1 & p[$i]=$!; done
  pire=0; for i in 1 2 3 4; do wait "${p[$i]}" || pire=1; cat "$D/$i.txt"; done; exit $pire
fi
PORT=$((${PORTS:-8831} + SCENE * 10)); RELAIS=http://127.0.0.1:$PORT
A() { GLUCOSE_EXE=${EXE_A:-$GLUCOSE_EXE} PILOTE_ETAT=/tmp/glucose-pilote-410-$PORT-a bash "$ICI/piloter.sh" "$@"; }
B() { GLUCOSE_EXE=${EXE_B:-$GLUCOSE_EXE} PILOTE_ETAT=/tmp/glucose-pilote-410-$PORT-b bash "$ICI/piloter.sh" "$@"; }
DIRE=${DIRE:-$ICI/../../target/debug/examples/dire_les_noeuds}
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 24); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
collaborer() { "$1" ctrlmaj p; sleep 0.8; "$1" taper collaborer; sleep 0.8; "$1" touche Return; sleep 1.5
  for _ in $(seq 1 "$2"); do "$1" touche Tab; sleep 0.3; done; "$1" touche Return; }
demarrer() { local n=$((PORT + 2)); [ "$1" = B ] && n=$((PORT + 1))
  [ "$1" = A ] && export PILOTE_ECRAN=${ECRAN_A:-1920x1080} PILOTE_ECHELLE=${ECHELLE_A:-1}
  "$1" demarrer "$D/${1,,}" "$D/${1,,}1" GLUCOSE_RELAIS="http://127.0.0.1:$n" DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > /dev/null 2>&1; sleep 4; }
noeuds() { local c="$D/$1.copie"; cp "$(ls -t "$D/${1,,}"/state/glucose/brouillons/*.glucose | head -1)" "$c" && "$DIRE" "$c"; }
porte_les() { noeuds "$1" 2>/dev/null | grep -q "$2"; }
combien() { noeuds "$1" 2>/dev/null | grep -c "id: \"$2\""; }
textes() { noeuds "$1" 2>/dev/null | grep -oE '(id: "[^"]*"|text: (Some\()?"[^"]*")' | sort; }
une_fois() { [ "$(combien A c1)$(combien B c1)" = 11 ]; }
pareils() { [ "$(textes A)" = "$(textes B)" ]; }
curl -s -m1 -o /dev/null "$RELAIS" && { echo "le port $PORT est pris" >&2; exit 2; }
trap 'exit 143' TERM INT
trap 'A arreter; B arreter; pkill -s "$(cat "$D/relais.pid")"; kill "$LA" "$LB"' EXIT
setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --inspector-port "$(($3 + 1000))" --persist-to "$4"' \
  _ "$D/relais.pid" "$ICI/../porte" "$PORT" "$D/salle" > "$D/relais.txt" 2>&1 &
echo 0 > "$D/lente-a"; echo 0 > "$D/lente-b"
python3 -I "$ICI/mandataire_tard.py" $((PORT + 1)) "$PORT" "$D/lente-b" & LB=$!
python3 -I "$ICI/mandataire_tard.py" $((PORT + 2)) "$PORT" "$D/lente-a" & LA=$!
for _ in $(seq 60); do curl -s -m1 -o /dev/null "$RELAIS" && break; sleep 0.5; done
demarrer A & a=$!; demarrer B & wait $a $!

A aller 100 700; A ctrl 0; sleep 0.8
A porte lire > /dev/null 2>&1; sleep 1; A touche Tab; sleep 0.2; A touche Return; sleep 1   # la question de la porte : Autoriser
BIENVENUE=$(A porte lire | python3 -I -c 'import json,sys; print(json.load(sys.stdin)["noeuds"][0]["id"])')
A porte retirer ids="$BIENVENUE" > /dev/null
A porte poser-texte id=c1 x=0 y=0 texte="avant" > /dev/null; sleep 0.6
collaborer A 0; sleep 1.5; A touche Return; sleep 3; A presse-lire > "$D/code.txt"; A touche Escape
B presse-ecrire "$(cat "$D/code.txt")"
collaborer B 1; sleep 1.5; B touche Return; sleep 1.5; B touche Return; sleep 4; B touche Escape; B aller 100 700; sleep 0.3; B ctrl 0; sleep 0.8
juge "$(attendre porte_les B '"avant"')" "B a rejoint"
A capture "$D/a-0.png" moitie; B capture "$D/b-0.png" moitie
# Le texte, chez A et chez B.
read -r XA YA <<< "${OU_A:-146 556}"; read -r XB YB <<< "${OU_B:-146 556}"
# Le cadrage d'une machine chargée tarde : A ne vise son texte qu'une fois son clic l'a choisi, sinon rien ne se joue.
choisi() { A clic "$XA" "$YA"; sleep 0.4; A porte lire 2>/dev/null | python3 -I -c 'import json,sys; sys.exit("c1" not in json.dumps(json.load(sys.stdin)["selection"]))'; }
viser() { for _ in $(seq 8); do choisi && { A touche Escape; sleep 0.6; echo oui; return; }; A touche Escape; A aller 100 700; A ctrl 0; sleep 1.2; done; echo non; }
B aller 100 700; B ctrl 0; juge "$(viser)" "A a son texte sous la main"
ecrire() { A double "$XA" "$YA"; sleep 0.5; A touche End; A taper " $1"; }
supprimer() { B clic "$XB" "$YB"; sleep 0.3; B touche Delete; }
finir() { sleep 0.3; A touche Escape; sleep 0.3; A touche Escape; }
# Ce que chacun garde des mots de A.
bilan() {
  local ici=non la=non; A capture "$D/a-apres.png" moitie; B capture "$D/b-apres.png" moitie
  porte_les A "$1" && ici=oui; porte_les B "$1" && la=oui
  if [ "${ATTENDU:-garde}" = perdu ]; then juge "$([ $ici$la = nonnon ] && echo oui || echo non)" "$2 : perdu chez les deux (A $ici, B $la)"
  else juge "$([ $ici$la = ouioui ] && echo oui || echo non)" "$2 : les mots de A sont là (A $ici, B $la)"
    juge "$([ "$(combien A c1)$(combien B c1)" = 11 ] && echo oui || echo non)" "$2 : le texte n'y est qu'une fois"; fi
  juge "$(attendre pareils)" "$2 : les deux documents sont pareils"
  A porte histoire noeud=c1 nombre=50 > "$D/histoire.json" 2>&1
  juge "$(grep -q "$1" "$D/histoire.json" && echo oui || echo non)" "$2 : l'histoire de A dit encore ses mots"
}
case $SCENE in
1) echo 4 > "$D/lente-b"; supprimer; ecrire motsun; finir; A capture "$D/a-ecrit.png" moitie; sleep 5; bilan motsun "1. les mots d'abord" ;;
2) echo 4 > "$D/lente-a"; ecrire motsdeux; finir; A capture "$D/a-ecrit.png" moitie; supprimer; sleep 5; bilan motsdeux "2. la suppression d'abord" ;;
3) echo 4 > "$D/lente-b"; supprimer; ecrire motstrois; sleep 5; A capture "$D/a-tape.png" moitie
  A taper " et la fin"; sleep 0.5; finir; sleep 1
  juge "$(attendre porte_les A "motstrois et la fin")" "3. A tape encore : sa phrase est entière chez elle"
  juge "$(attendre porte_les B "motstrois et la fin")" "3. A tape encore : et chez B"
  juge "$(attendre pareils)" "3. A tape encore : les deux documents sont pareils"
  A capture "$D/a-apres.png" moitie ;;
4) A porte ouvrir-tableau nom=Neuf > "$D/neuf.json"; T=$(grep -oE 'board-[A-Za-z0-9-]+' "$D/neuf.json" | head -1)
  A porte poser-texte tableau="$T" id=c4 x=0 y=0 texte="ailleurs" > /dev/null
  juge "$(attendre porte_les B '"ailleurs"')" "4. B reçoit l'onglet"; B clic 184 61; sleep 1; read -r x y <<< "${ONGLET_A:-184 61}"; A clic "$x" "$y"; sleep 0.5; A capture "$D/a-onglet.png" moitie; B capture "$D/b-onglet.png" moitie
  echo 4 > "$D/lente-b"; B clic 208 61; sleep 0.3; A porte ecrire tableau="$T" id=c4 texte="motsquatre" > /dev/null
  sleep 5; A capture "$D/a-apres.png" moitie; B capture "$D/b-apres.png" moitie
  juge "$([ "$(combien A c4)$(combien B c4)" = 00 ] && echo oui || echo non)" "4. l'onglet est parti chez les deux"
  juge "$(attendre pareils)" "4. les deux documents sont pareils" ;;
esac
# Celui qui a supprimé se reprend : le texte, déjà revenu, n'y est qu'une fois. Une version d'avant y remet ses vieux mots.
if [ "$SCENE" -le 2 ] && [ "${ATTENDU:-garde}" = garde ]; then
  echo 0 > "$D/lente-b"; echo 0 > "$D/lente-a"; B ctrl z; sleep 2; mots=$([ "$SCENE" = 1 ] && echo motsun || echo motsdeux)
  juge "$(attendre une_fois)" "$SCENE. après le Ctrl+Z de B, le texte n'y est qu'une fois"
  juge "$(attendre pareils)" "$SCENE. et les deux documents sont pareils"
  [ -n "${EXE_B:-}" ] || juge "$(attendre porte_les B $mots)" "$SCENE. et il garde les mots de A"
fi
A ctrl h; sleep 1.5; A capture "$D/a-machine.png" moitie
# Un pas en arrière : le texte y est, avec ses mots ; « Restaurer » le rend. (Sans la réparation seulement : il est déjà là.)
if [ "${ATTENDU:-garde}" = perdu ] && [ "$SCENE" -le 2 ]; then
  A clic 230 153; sleep 1.2; A capture "$D/a-machine-avant.png" moitie
  A clic 220 186; sleep 2; A capture "$D/a-restaure.png" moitie; mots=$([ "$SCENE" = 1 ] && echo motsun || echo motsdeux)
  juge "$(attendre porte_les A $mots)" "$SCENE. la Time Machine de A rend ses mots"
  juge "$(attendre porte_les B $mots)" "$SCENE. et B les reçoit"
fi
textes A > "$D/a-textes.txt"; textes B > "$D/b-textes.txt"
grep -h "panicked" "$D"/*1/sortie.txt | head -5
exit $faux
