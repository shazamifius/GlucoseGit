#!/usr/bin/env bash
# **L'essai réel de l'effacement** (fiche 503) : Alice, ce Glucose ; Bob, un Glucose d'avant (ou le même) ; la salle
# d'un relais local neuf, que l'essai lance. Alice partage, Bob rejoint et pose un texte ; Alice efface ; Bob, dehors,
# pose un second texte, ferme et rouvre. Rien de Bob ne doit manquer, rien ne doit rester au relais.
#
#   bash outils/porte/essai/essai_effacer_pilote.sh <dossier> <binaire d'Alice> <binaire de Bob>
#
# Il compte seul (les gestes au relais, les textes dans les deux fichiers) ; les captures se regardent. Écran 1920 × 1080.
# RANG : le rang du bouton « Effacer… » dans la fenêtre d'Alice, compté depuis le premier.
set -u
D=$(realpath -m "$1"); ALICE=$(realpath "$2"); BOB=$(realpath "$3")
ICI=$(cd "$(dirname "$0")" && pwd); P=$ICI/../../pilote/piloter.sh
[ -e "$D" ] && { echo "$D existe déjà : un dossier neuf" >&2; exit 2; }
mkdir -p "$D/relais"
A() { PILOTE_ETAT="$D/pa" bash "$P" "$@"; }
B() { PILOTE_ETAT="$D/pb" bash "$P" "$@"; }
port=$((8900 + RANDOM % 90)); R=http://127.0.0.1:$port
(cd "$ICI/.." && exec setsid npx wrangler dev --ip 127.0.0.1 --port "$port" --persist-to "$D/relais" > "$D/relais.txt" 2>&1) & relais=$!
trap 'A arreter; B arreter; kill -- -"$relais" 2>/dev/null' EXIT
A demarrer "$D/alice" "$D/as" GLUCOSE_RELAIS="$R" GLUCOSE_EXE="$ALICE" > /dev/null 2>&1 &
B demarrer "$D/bob" "$D/bs" GLUCOSE_RELAIS="$R" GLUCOSE_EXE="$BOB" > /dev/null 2>&1 &
for _ in $(seq 60); do curl -s -m 1 -o /dev/null "$R/" && break; sleep 0.5; done
sleep 9
A aller 100 600; B aller 100 600; sleep 0.5
palette() { local qui=$1; $qui ctrlmaj p; sleep 0.8; $qui taper "$2"; sleep 0.6; $qui touche Return; }
texte() { local qui=$1; $qui touche t; sleep 0.4; $qui clic "$2" "$3"; sleep 0.8; $qui taper "$4"; $qui touche Escape; sleep 0.3; $qui touche Escape; }
fichier() { ls -t "$D/$1"/state/glucose/brouillons/*.glucose | head -1; }
gestes() { node "$ICI/compter_salles.mjs" "$D/relais/v3/do/glucose-porte-Salle"; }
palette A collaborer; sleep 1.2; A touche Return; sleep 1.5; A touche Return; sleep 2.5
A presse-lire > "$D/code.txt"; A touche Escape
B presse-ecrire "$(cat "$D/code.txt")"
palette B collaborer; sleep 1.2; B touche Tab; sleep 0.3; B touche Return; sleep 1.5; B touche Return; sleep 1.5; B touche Return; sleep 5
B touche Escape; texte B 130 700 bobavant; sleep 3
B capture "$D/1-bob.png" moitie; A capture "$D/1-alice.png" moitie; echo "avant : $(gestes)"
palette A collaborer; sleep 1.2; A capture "$D/2-alice-fenetre.png" moitie
for _ in $(seq "${RANG:-5}"); do A touche Tab; sleep 0.15; done
A touche Return; sleep 1; A capture "$D/3-alice-question.png" moitie; A touche Tab; sleep 0.2; A touche Return; sleep 0.4; A capture "$D/4-alice-en-route.png" moitie
sleep 3; A capture "$D/5-alice-apres.png" moitie; B capture "$D/5-bob-apres.png" moitie; echo "après : $(gestes)"
texte B 130 860 bobdehors; sleep 1.5; palette B collaborer; sleep 1.2; B capture "$D/6-bob-collaborer.png" moitie; B touche Escape
B arreter; sleep 0.5; B demarrer "$D/bob" "$D/bs2" GLUCOSE_RELAIS="$R" GLUCOSE_EXE="$BOB" > /dev/null 2>&1; sleep 5
B capture "$D/7-bob-rouvert.png" moitie
for q in alice bob; do for t in bobavant bobdehors; do echo "$q, « $t » dans son fichier : $(grep -c -a "$t" "$(fichier $q)")"; done; done
echo "après la réouverture : $(gestes)"
grep -h -a 'canevas partagé' "$D"/bs*/* 2>/dev/null | tail -6
