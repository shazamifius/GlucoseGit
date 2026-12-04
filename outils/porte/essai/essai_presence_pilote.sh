#!/usr/bin/env bash
# **L'essai réel du 🐞 46** (compté deux fois) : deux vrais Glucose hors écran contre un relais local
# (`cd outils/porte && npx wrangler dev --ip 127.0.0.1 --port 8787`). Regarder chaque image.
#
#   bash outils/porte/essai/essai_presence_pilote.sh <dossier> [racine du relais]
#
# 1. Alice pose « Alice », partage, puis s'arrête. 2. Bob rejoint : sa fenêtre Collaborer doit dire
# « Personne d'autre » (avant : « Avec : » une Alice partie). 3. Alice revient, sans rien toucher :
# Bob doit la voir, une seule fois.
set -u
D=$1
RELAIS=${2:-http://127.0.0.1:8787}
ICI=$(cd "$(dirname "$0")" && pwd)
P=$ICI/../../pilote/piloter.sh
rm -rf "$D"; mkdir -p "$D"
A() { PILOTE_ETAT=/tmp/glucose-pilote-alice bash "$P" "$@"; }
B() { PILOTE_ETAT=/tmp/glucose-pilote-bob bash "$P" "$@"; }
palette() { local qui=$1; shift; $qui ctrlmaj p; sleep 1; $qui taper "$1"; sleep 0.8; $qui touche Return; }
texte() { local qui=$1; $qui touche t; sleep 0.4; $qui clic "$2" "$3"; sleep 1; $qui taper "$4"; $qui touche Escape; sleep 0.4; $qui touche Escape; }
collaborer() { local qui=$1; palette "$qui" collaborer; sleep 1.5; for _ in $(seq 1 "$2"); do $qui touche Tab; sleep 0.3; done; $qui touche Return; }

A demarrer "$D/alice" "$D/alice-sortie" GLUCOSE_RELAIS="$RELAIS"
B demarrer "$D/bob" "$D/bob-sortie" GLUCOSE_RELAIS="$RELAIS"
sleep 18
texte A 1790 250 Alice; sleep 2
collaborer A 0; sleep 1.5; A touche Return; sleep 3
A presse-lire > "$D/code.txt"; A touche Escape; sleep 3
A arreter
B presse-ecrire "$(cat "$D/code.txt")"
collaborer B 1; sleep 1.5; B touche Return; sleep 2
B touche Return; sleep 8; B touche Escape; sleep 1
palette B collaborer; sleep 2
B capture "$D/1-bob-alice-partie.png"; B touche Escape
A demarrer "$D/alice" "$D/alice-sortie-2" GLUCOSE_RELAIS="$RELAIS"
sleep 10
# Alice d'abord : le « je suis là » de Bob ne dure que 30 s tant qu'il reste immobile (🐞 47).
palette A collaborer; sleep 2
A capture "$D/2-alice-voit-bob.png"; A touche Escape
palette B collaborer; sleep 2
B capture "$D/3-bob-alice-revenue.png"; B touche Escape
A arreter; B arreter
echo "fini : regarder chaque image de $D"
