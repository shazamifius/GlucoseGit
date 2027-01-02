#!/usr/bin/env bash
# **« Arrêter de partager » arrive en retard** (🐞 598) : deux vrais Glucose dans un canevas partagé ; l'ordre de A reste en route.
#   1. La ligne de A tombe, il se relie, B écrit, puis l'ancien ordre arrive : la salle le refuse, et le partage continue.
#   2. B colle des textes sans s'arrêter, et A, sur une ligne lente d'une demi-seconde (`LENTE`), arrête : un seul « Arrêter » suffit. Ce que B avait envoyé est chez A, et plus rien n'y vient.
#
#   GLUCOSE_EXE=<binaire> PORTE=<outils/porte qui lit « lu »> bash outils/pilote/essai_arreter_en_retard_598.sh <dossier neuf>
#
# `PORTS=8971` : les deux à côté l'un de l'autre. `DIRE` : le dossier de l'exemple `dire_les_noeuds` compilé. Regarder les captures :
# ce que dit la fenêtre de A. Témoin : avec un Glucose d'avant la 59, la première
# scène finit le partage et dit « NON ».
set -u
D=$(realpath -m "$1"); ICI=$(cd "$(dirname "$0")" && pwd); [ -e "$D" ] && { echo "$D existe déjà : un dossier neuf" >&2; exit 2; }
mkdir -p "$D"; export GLUCOSE_EXE
PORT=${PORTS:-8971}; RELAIS=http://127.0.0.1:$PORT; LIGNE=$((PORT + 1))
A() { PILOTE_ETAT=/tmp/glucose-pilote-598-$PORT-a bash "$ICI/piloter.sh" "$@"; }
B() { PILOTE_ETAT=/tmp/glucose-pilote-598-$PORT-b bash "$ICI/piloter.sh" "$@"; }
DIRE=${DIRE:-$ICI/../../target/debug/examples}
PORTE=${PORTE:-$ICI/../porte}; faux=0; LA=
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 40); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
collaborer() { "$1" ctrlmaj p; sleep 0.8; "$1" taper collaborer; sleep 0.8; "$1" touche Return; sleep 1.5
  for _ in $(seq 1 "$2"); do "$1" touche Tab; sleep 0.3; done; "$1" touche Return; }
accorder() { for _ in $(seq 10); do A porte lire > /dev/null 2>&1 && break; sleep 1; A touche Tab; sleep 0.3; A touche Return; sleep 1; done; }
demarrer() { local r=$RELAIS; [ "$1" = A ] && r=http://127.0.0.1:$((LIGNE + 1))   # A passe par une ligne qui se coupe, et lente.
  "$1" demarrer "$D/${1,,}" "$D/$2" GLUCOSE_RELAIS="$r" DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > /dev/null 2>&1; sleep 4; }
ordre() { echo "$1" > "$D/ordre"; }
ligne() { ordre passe; python3 -I "$ICI/mandataire_double.py" "$LIGNE" "$PORT" "$D/ordre" > "$D/ligne.txt" 2>&1 & LA=$!
  python3 -I "$ICI/ligne_lente.py" $((LIGNE + 1)) "$LIGNE" "${LENTE:-0.5}" > "$D/lente.txt" 2>&1 & LA="$LA $!"; }
noeuds() { local c="$D/$1.copie"; cp "$(ls -t "$D/${1,,}"/state/glucose/brouillons/*.glucose | head -1)" "$c" && "$DIRE/dire_les_noeuds" "$c"; }
porte_les() { noeuds "$1" 2>/dev/null | grep -q "$2"; }
curl -s -m1 -o /dev/null "$RELAIS" && { echo "le port $PORT est pris" >&2; exit 2; }
trap 'exit 143' TERM INT
trap 'A arreter; B arreter; pkill -s "$(cat "$D/relais.pid")"; kill $LA' EXIT
setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --inspector-port "$(($3 + 1000))" --persist-to "$4"' \
  _ "$D/relais.pid" "$PORTE" "$PORT" "$D/salle" > "$D/relais.txt" 2>&1 &
for _ in $(seq 60); do curl -s -m1 -o /dev/null "$RELAIS" && break; sleep 0.5; done
ligne; demarrer A a1 & a=$!; demarrer B b1 & wait $a $!

A aller 100 700; A ctrl 0; sleep 0.8
# La question de la porte : Autoriser. Venue seule, elle ne prend « Entrée » qu'après un choix ; une machine occupée la montre plus tard.
accorder
BIENVENUE=$(A porte lire | python3 -I -c 'import json,sys; print(json.load(sys.stdin)["noeuds"][0]["id"])')
A porte retirer ids="$BIENVENUE" > /dev/null
A porte poser-texte id=t x=0 y=0 texte="lundi" > /dev/null; sleep 0.6
collaborer A 0; sleep 1.5; A touche Return
code() { A presse-lire > "$D/code.txt" 2>/dev/null; [ -s "$D/code.txt" ]; }
juge "$(attendre code)" "A partage, et copie le code"; A touche Escape
B presse-ecrire "$(cat "$D/code.txt")"
collaborer B 1; sleep 1.5; B touche Return; sleep 1.5; B touche Return; sleep 4; B touche Escape; B aller 100 700; sleep 0.3; B ctrl 0; sleep 0.8
juge "$(attendre porte_les B '"lundi"')" "B a rejoint"; sleep 4

# Récrit « t » en entier, comme on le fait à la main : le choisir, l'ouvrir, tout remplacer.
ecrit() { "$1" ctrl a; sleep 0.4; "$1" touche Return; sleep 0.6; "$1" ctrl a; sleep 0.2; "$1" taper "$2"; sleep 0.4; "$1" touche Escape; sleep 0.4; "$1" touche Escape; }
porte_le() { porte_les "$1" "\"$2\""; }
# La fenêtre de Collaborer, puis « Arrêter de partager… » (le cinquième bouton), et sa confirmation : Entrée y est sur « Retour ».
arreter_le_partage() { collaborer A "${RANG:-4}"; sleep 1.2; A capture "$D/$1-question.png" moitie; A touche Tab; sleep 0.3; A touche Return; sleep 1; }
echo "1. la ligne de A tombe ; il se relie, puis l'ancien ordre arrive"
ordre retient; sleep 0.5; arreter_le_partage 1; ordre coupe; sleep 4; A capture "$D/1-relie.png" moitie; A touche Escape
ecrit B mardi; juge "$(attendre porte_le A mardi)" "A s'est relié, et reçoit « mardi »"
ordre livre; sleep 1.5; tail -1 "$D/ligne.txt"; ordre passe
ecrit B mercredi; juge "$(attendre porte_le A mercredi)" "l'ancien ordre arrivé, le partage continue"

echo "2. B écrit sans s'arrêter ; A arrête, une seule fois"
# Une phrase en cours ne part qu'une fois finie : ce sont des textes posés l'un après l'autre qui font une salle qui ne se tait jamais.
# Collés, comme à la main : l'IA d'un invité attendrait l'accord de A.
B touche Escape
(n=1000; while [ ! -e "$D/assez" ] && [ $n -lt 9999 ]; do B presse-ecrire "m$n"; B ctrl v; n=$((n + 1)); sleep 0.1; done) & frappe=$!
juge "$(attendre porte_les A '"m100[0-9]"')" "les textes de B arrivent chez A pendant qu'il en pose"
dernier() { noeuds "$1" 2>/dev/null | grep -oE 'text: "m[0-9]{4}"' | grep -oE '[0-9]{4}' | sort | tail -1; }
arreter_le_partage 2; sleep 2; A capture "$D/2-apres.png" moitie; sleep 1; a1=$(dernier A); b1=$(dernier B)
sleep 4; touch "$D/assez"; wait $frappe; sleep 2; a2=$(dernier A); b2=$(dernier B)
echo "A garde jusqu'à $a1, puis $a2 ; B était à $b1, et va jusqu'à $b2"
juge "$([ -n "$b1" ] && [[ $b1 < $b2 ]] && echo oui || echo non)" "B n'a pas cessé d'écrire"
juge "$([ -n "$a1" ] && [ "$a1" = "$a2" ] && [[ $a2 < $b2 ]] && echo oui || echo non)" "arrêté du premier coup, les textes arrivés de B restent chez A"
trous() { noeuds A | grep -oE 'text: "m[0-9]{4}"' | grep -oE '[0-9]{4}' | sort -u | wc -l; }
juge "$([ "$(trous)" = $((10#${a2:-999} - 999)) ] && echo oui || echo non)" "et il n'en manque aucun avant le dernier"
B capture "$D/2-bob.png" moitie
# Le dernier mot de A : « arrêté », et non « s'arrête… ».
A capture "$D/2-fin.png" moitie
grep -h "panicked" "$D"/*[12]/sortie.txt | head -5
exit $faux
