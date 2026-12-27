#!/usr/bin/env bash
# **Un document abîmé ne l'emporte plus sur la salle** (🐞 417, fiche 615) : deux vrais Glucose dans un canevas partagé. A ferme ;
# un défaut fabriqué (`abimer_sans_geste`) retire « c2 » de son fichier et change les mots de « c3 », sans aucun geste. B écrit
# « pendant » pendant ce temps. A rouvre, écrit « c5 », et revient : c2 et c3 sont ceux de la salle, partout, et rien d'autre ne manque.
# Avant la réparation, c2 disparaît aussi chez B : `ATTENDU=perdu` le juge ainsi. Regarder les captures.
#
#   GLUCOSE_EXE=<binaire> bash outils/pilote/essai_ecart_417.sh <dossier neuf>
#
# `DIRE` : le dossier des deux exemples compilés. `PORTS=8931` : à côté d'un autre essai. 1920 × 1080.
set -u
D=$(realpath -m "$1"); ICI=$(cd "$(dirname "$0")" && pwd); [ -e "$D" ] && { echo "$D existe déjà : un dossier neuf" >&2; exit 2; }
mkdir -p "$D"; export GLUCOSE_EXE
PORT=${PORTS:-8891}; RELAIS=http://127.0.0.1:$PORT
A() { GLUCOSE_EXE=${EXE_A:-$GLUCOSE_EXE} PILOTE_ETAT=/tmp/glucose-pilote-417-$PORT-a bash "$ICI/piloter.sh" "$@"; }
B() { GLUCOSE_EXE=${EXE_B:-$GLUCOSE_EXE} PILOTE_ETAT=/tmp/glucose-pilote-417-$PORT-b bash "$ICI/piloter.sh" "$@"; }
DIRE=${DIRE:-$ICI/../../target/debug/examples}
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 24); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
collaborer() { "$1" ctrlmaj p; sleep 0.8; "$1" taper collaborer; sleep 0.8; "$1" touche Return; sleep 1.5
  for _ in $(seq 1 "$2"); do "$1" touche Tab; sleep 0.3; done; "$1" touche Return; }
demarrer() { local n=$((PORT + 2)); [ "$1" = B ] && n=$((PORT + 1))
  [ "$1" = A ] && export PILOTE_ECRAN=${ECRAN_A:-1920x1080} PILOTE_ECHELLE=${ECHELLE_A:-1}
  "$1" demarrer "$D/${1,,}" "$D/${1,,}1" GLUCOSE_RELAIS="http://127.0.0.1:$n" DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > /dev/null 2>&1; sleep 4; }
noeuds() { local c="$D/$1.copie"; cp "$(ls -t "$D/${1,,}"/state/glucose/brouillons/*.glucose | head -1)" "$c" && "$DIRE/dire_les_noeuds" "$c"; }
porte_les() { noeuds "$1" 2>/dev/null | grep -q "$2"; }
textes() { noeuds "$1" 2>/dev/null | grep -oE '(id: "[^"]*"|text: (Some\()?"[^"]*")' | sort; }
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
A porte lire > /dev/null 2>&1; sleep 1; A touche Return; sleep 1   # la question de la porte : Autoriser
BIENVENUE=$(A porte lire | python3 -I -c 'import json,sys; print(json.load(sys.stdin)["noeuds"][0]["id"])')
A porte retirer ids="$BIENVENUE" > /dev/null
for i in 1 2 3; do A porte poser-texte id=c$i x=0 y=$((i * 300)) texte="avant$i" > /dev/null; done; sleep 0.6
collaborer A 0; sleep 1.5; A touche Return; sleep 3; A presse-lire > "$D/code.txt"; A touche Escape
B presse-ecrire "$(cat "$D/code.txt")"
collaborer B 1; sleep 1.5; B touche Return; sleep 1.5; B touche Return; sleep 4; B touche Escape; B aller 100 700; sleep 0.3; B ctrl 0; sleep 0.8
juge "$(attendre porte_les B '"avant3"')" "B a rejoint"
A capture "$D/a-0.png" moitie; B capture "$D/b-0.png" moitie
# A a tout, la salle aussi : le moment calme se retient.
sleep 4; A arreter; sleep 1
DOC=$(ls -t "$D"/a/state/glucose/brouillons/*.glucose | head -1); cp "$DOC" "$D/avant.glucose"
"$DIRE/abimer_sans_geste" "$DOC" c2 c3
juge "$(porte_les A avant2 && echo non || echo oui)" "le fichier de A a perdu c2, et c3 y est changé"
# À la main : dans un canevas partagé, une IA attend l'accord de l'administrateur, absent.
B touche t; sleep 0.4; B clic 1500 800; sleep 1; B taper pendant; B touche Escape; sleep 0.4; B touche Escape
GLUCOSE_RELAIS_A=http://127.0.0.1:$((PORT + 2))
A demarrer "$D/a" "$D/a2" GLUCOSE_RELAIS="$GLUCOSE_RELAIS_A" DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > /dev/null 2>&1
A porte poser-texte id=c5 x=0 y=1500 texte="au retour" > /dev/null
juge "$(attendre porte_les A pendant)" "A est revenu : le texte de B est chez lui"
juge "$(attendre porte_les B "au retour")" "le texte écrit par A en rouvrant est chez B"
sleep 2; A capture "$D/a-apres.png" moitie; B capture "$D/b-apres.png" moitie
ici=non; la=non; porte_les A avant2 && ici=oui; porte_les B avant2 && la=oui
if [ "${ATTENDU:-garde}" = perdu ]; then
  juge "$([ $ici$la = nonnon ] && echo oui || echo non)" "c2, perdu par un défaut chez A, l'est aussi chez B (A $ici, B $la)"
else
  juge "$([ $ici$la = ouioui ] && echo oui || echo non)" "c2 est là, chez les deux (A $ici, B $la)"
  juge "$(porte_les A avant3 && porte_les B avant3 && echo oui || echo non)" "c3 a les mots de la salle, chez les deux"
  juge "$(grep -qh '2 écart(s) sans geste' "$D"/a2/sortie.txt "$D"/a2* 2>/dev/null && echo oui || echo non)" "A sait que deux écarts ont été rendus"
  # Le retour est le dernier geste de c3 : juste avant, la Time Machine montre ce que c3 disait chez lui.
  RANG=$(A porte histoire noeud=c3 nombre=1 | grep -oE '"rang":[0-9]+' | head -1 | cut -d: -f2)
  juge "$("$DIRE/dire_les_noeuds" "$D/A.copie" "$RANG" | grep -q abime && echo oui || echo non)" "la Time Machine de A garde ce que c3 disait chez lui"
fi
juge "$(attendre pareils)" "les deux documents sont pareils"
# Ce que c3 disait chez A se rend, à la main : ce moment-là sur la réglette, le bloc, « Restaurer ce nœud ».
if [ "${ATTENDU:-garde}" != perdu ]; then
  TOTAL=$(A porte histoire nombre=200 | python3 -I -c 'import json,sys; print(len(json.load(sys.stdin)["gestes"]))')
  A ctrl h; sleep 1.5; A clic $((14 + 296 * RANG / TOTAL)) 152; sleep 1.2; A clic 530 587; sleep 1.2; A capture "$D/a-passe.png" moitie
  A clic 220 186; sleep 2; A capture "$D/a-rendu.png" moitie
  juge "$(attendre porte_les A '"abime')" "restauré par A, c3 redit ce qu'il disait chez lui"
  juge "$(attendre porte_les B '"abime')" "et chez B aussi : c'est son geste"
  juge "$(attendre pareils)" "les deux documents restent pareils"
fi
[ "${ATTENDU:-garde}" = perdu ] && { A ctrl h; sleep 1.5; A capture "$D/a-machine.png" moitie; }
textes A > "$D/a-textes.txt"; textes B > "$D/b-textes.txt"
grep -h "panicked" "$D"/*[12]/sortie.txt | head -5
exit $faux
