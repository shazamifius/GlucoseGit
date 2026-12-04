#!/usr/bin/env bash
# **L'essai réel du 🐞 42** (changement de serveur) : deux vrais Glucose hors écran, Alice et Bob, contre la
# salle d'un relais (local : `npx wrangler dev --ip 127.0.0.1 --port 8787` dans `outils/porte` ; ou en
# ligne). Chaque étape est capturée ; regarder CHAQUE image, et les sorties (`revient`, `revenu`).
#
#   bash outils/porte/essai/essai_serveur_change_pilote.sh <dossier> [relais A] [relais B]
#
# Deux relais locaux, d'états séparés : `cd outils/porte && npx wrangler dev --ip 127.0.0.1 --port 8787
# --persist-to /tmp/rA` et `… --port 8788 --persist-to /tmp/rB`.
# 1. Alice (relais A) pose « Alice », partage ; Bob rejoint : il voit « Alice ».
# 2. Les deux s'arrêtent, repartent sur le relais B (salle vide) avec les mêmes maisons, Alice
#    d'abord : ils se retrouvent sans rien perdre ; Bob pose « Bob » → Alice le voit.
set -u
D=$1
RA=${2:-http://127.0.0.1:8787}
RB=${3:-http://127.0.0.1:8788}
ICI=$(cd "$(dirname "$0")" && pwd)
P=$ICI/../../pilote/piloter.sh
rm -rf "$D"; mkdir -p "$D"
A() { PILOTE_ETAT=/tmp/glucose-pilote-alice bash "$P" "$@"; }
B() { PILOTE_ETAT=/tmp/glucose-pilote-bob bash "$P" "$@"; }
palette() { local qui=$1; shift; $qui ctrlmaj p; sleep 1; $qui taper "$1"; sleep 0.8; $qui touche Return; }
texte() { local qui=$1; $qui touche t; sleep 0.4; $qui clic "$2" "$3"; sleep 1; $qui taper "$4"; $qui touche Escape; sleep 0.4; $qui touche Escape; }
# Collaborer, puis le choix au rang donné (0 : le premier).
collaborer() { local qui=$1; palette "$qui" collaborer; sleep 1.5; for _ in $(seq 1 "$2"); do $qui touche Tab; sleep 0.3; done; $qui touche Return; }
A demarrer "$D/alice" "$D/alice-sortie" GLUCOSE_RELAIS="$RA"
B demarrer "$D/bob" "$D/bob-sortie" GLUCOSE_RELAIS="$RA"
sleep 18
texte A 1790 250 Alice; sleep 2
collaborer A 0; sleep 1.5; A touche Return; sleep 3
A presse-lire > "$D/code.txt"; A touche Escape
B presse-ecrire "$(cat "$D/code.txt")"
collaborer B 1; sleep 1.5; B touche Return; sleep 2
B touche Return; sleep 10; B touche Escape
B capture "$D/1-bob.png"
texte B 130 900 Bob0; sleep 6

A arreter; B arreter
# Alice repart SEULE, remplit la salle et écrit ; Bob, resté en arrière, arrive ensuite (🐞 44) :
# « Ap » (court : sous la borne retenue par Bob) doit rester chez les deux.
A demarrer "$D/alice" "$D/alice-sortie-2" GLUCOSE_RELAIS="$RB"
sleep 25
texte A 1790 700 Ap; sleep 5
B demarrer "$D/bob" "$D/bob-sortie-2" GLUCOSE_RELAIS="$RB"
sleep 30
A capture "$D/2-alice-nouveau-serveur.png"; B capture "$D/2-bob-nouveau-serveur.png"
texte B 130 700 Bob; sleep 5
A capture "$D/3-alice.png"; B capture "$D/3-bob.png"

A arreter; B arreter
grep -h "canevas partagé" "$D"/alice-sortie* "$D"/bob-sortie* 2>/dev/null
echo "fini : regarder chaque image de $D"
