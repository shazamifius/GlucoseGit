#!/usr/bin/env bash
# **L'essai réel des écrits qui voyagent** (fiche 269) : deux vrais Glucose hors écran contre la salle
# d'un relais (local : `npx wrangler dev --ip 127.0.0.1 --port 8787` dans `outils/porte` ; ou en ligne).
# Une IA d'Alice — la commande `glucose`, par la porte des agents de SON Glucose piloté — pose un texte
# puis écrit sur ce geste ; Bob doit relire cet écrit dans son histoire, sur le même geste, signé de
# l'agent, et voir sa marque sur la réglette de sa Time Machine. Regarder chaque image.
#
#   bash outils/porte/essai/essai_ecrits_pilote.sh <dossier> [racine du relais]
set -u
D=$1
RELAIS=${2:-http://127.0.0.1:8787}
ICI=$(cd "$(dirname "$0")" && pwd)
P=$ICI/../../pilote/piloter.sh
rm -rf "$D"; mkdir -p "$D"
A() { PILOTE_ETAT=/tmp/glucose-pilote-alice bash "$P" "$@"; }
B() { PILOTE_ETAT=/tmp/glucose-pilote-bob bash "$P" "$@"; }
# L'agent parle au Glucose piloté par sa porte, sous le dossier d'exécution de son compositeur.
agent() { local qui=$1; shift; XDG_RUNTIME_DIR=$(cat "/tmp/glucose-pilote-$qui/compo") glucose "$@"; }
# La première visite d'un agent se demande (« Un agent veut travailler ici ») : la main l'autorise.
autoriser() { local qui=$1 Q=$2; (agent "$qui" lire niveau=plan > /dev/null 2>&1 &); sleep 3; $Q clic 960 604; sleep 2; }
palette() { local qui=$1; shift; $qui ctrlmaj p; sleep 1; $qui taper "$1"; sleep 0.8; $qui touche Return; }

A demarrer "$D/alice" "$D/alice-sortie" GLUCOSE_RELAIS="$RELAIS"
B demarrer "$D/bob" "$D/bob-sortie" GLUCOSE_RELAIS="$RELAIS"
sleep 18
# 1. Alice partage, Bob rejoint (comme essai_salle_pilote.sh).
palette A collaborer; sleep 1.5; A touche Return; sleep 2; A touche Return; sleep 3
A presse-lire > "$D/code.txt"; A touche Escape
B presse-ecrire "$(cat "$D/code.txt")"
palette B collaborer; sleep 1.5; B touche Tab; sleep 0.3; B touche Return; sleep 2; B touche Return; sleep 2; B touche Return; sleep 10
B touche Escape
autoriser alice A; autoriser bob B
# 2. L'IA d'Alice pose un texte, puis écrit sur ce geste.
agent alice poser-texte id=ecrit-269 texte="Posé par l'IA d'Alice" x=300 y=300 > "$D/2-poser.txt" 2>&1
sleep 2
agent alice noter texte="Je l'ai posé pour essayer les écrits qui voyagent" > "$D/2-noter.txt" 2>&1
sleep 2
# Un second geste, sans écrit : la marque du premier ne se cache plus sous le curseur du présent.
agent alice poser-texte id=ecrit-269-b texte="Un second, sans écrit" x=300 y=500 > /dev/null 2>&1
sleep 6
# 3. Chez Bob : le texte, l'écrit dans son histoire, la marque sur sa réglette.
# (Chez Bob, un agent attend l'accord de l'administrateur du canevas, fiche 262 : on regarde.)
agent alice histoire nombre=5 > "$D/3-alice-histoire.txt" 2>&1
B ctrl h; sleep 2; B clic 102 192; sleep 1; B capture "$D/3-bob-time-machine.png"
A ctrl h; sleep 2; A capture "$D/3-alice-time-machine.png"
A arreter; B arreter
grep -c "Je l'ai posé pour essayer" "$D/3-alice-histoire.txt"
