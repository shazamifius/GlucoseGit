#!/usr/bin/env bash
# **REVENIR par champ, au pilote** (fiche 369) : deux vrais Glucose de la même version, Alice et
# Bob, contre la salle d'un relais (local : `npx wrangler dev --ip 127.0.0.1 --port 8787` dans
# `outils/porte`).
#
#   bash outils/porte/essai/essai_revenir_par_champ_pilote.sh <dossier> <binaire> [relais]
#
# 1. Alice partage, Bob rejoint ; l'IA d'Alice pose « m » : Bob le voit.
# 2. Alice quitte le partage (le chemin de REVENIR, pas la reprise d'un fil coupé). Dehors, son IA
#    récrit le texte de « m » ; pendant ce temps, Bob colore tout en rouge.
# 3. Alice partage de nouveau : elle revient dans la même salle. Attendu, des deux côtés : le texte
#    d'Alice ET le rouge de Bob, aucun conflit, aucun double.
#
# Alice se lit par sa porte ; Bob, qui a rejoint, n'ouvre pas la sienne à un agent sans
# l'administrateur (fiche 262) : on le regarde (capture), et son brouillon se lit sur le disque.
set -u
D=$1
EXE=$(realpath -e "$2") || exit 2
RELAIS=${3:-http://127.0.0.1:8787}
ICI=$(cd "$(dirname "$0")" && pwd)
P=$ICI/../../pilote/piloter.sh
rm -rf "$D"; mkdir -p "$D"
A() { GLUCOSE_EXE=$EXE PILOTE_ETAT=/tmp/glucose-pilote-alice bash "$P" "$@"; }
B() { GLUCOSE_EXE=$EXE PILOTE_ETAT=/tmp/glucose-pilote-bob bash "$P" "$@"; }
palette() { local qui=$1; shift; $qui ctrlmaj p; sleep 1; $qui taper "$1"; sleep 0.8; $qui touche Return; }
# Collaborer, puis le choix au rang donné (0 : le premier).
collaborer() { local qui=$1; palette "$qui" collaborer; sleep 1.5; for _ in $(seq 1 "$2"); do $qui touche Tab; sleep 0.3; done; $qui touche Return; }
autoriser() { (A porte lire niveau=plan > /dev/null 2>&1 &); sleep 3; A clic 960 604; sleep 2; }
# Chez Alice : chaque nœud dont le texte commence par « Mixte », sa couleur et son texte.
voir() { A porte lire niveau=complet 2>&1 | python3 -I -c '
import json, sys
t = sys.stdin.read(); t = t[t.find("{"):]
n = [x for x in json.loads(t).get("noeuds", []) if str(x.get("texte", "")).startswith("Mixte")]
print(len(n), "nœud(s) :", "; ".join("%s %s « %s »" % (x["id"], x.get("couleur", "sans couleur"), x["texte"]) for x in n))'; }

A demarrer "$D/alice" "$D/alice-sortie" GLUCOSE_RELAIS="$RELAIS"
B demarrer "$D/bob" "$D/bob-sortie" GLUCOSE_RELAIS="$RELAIS"
sleep 18

# 1. Alice partage (son nom d'abord : « Garder »), Bob rejoint par le code.
collaborer A 0; sleep 1.5; A touche Return; sleep 3
A presse-lire > "$D/code.txt"; A touche Escape
B presse-ecrire "$(cat "$D/code.txt")"
collaborer B 1; sleep 1.5; B touche Return; sleep 2; B touche Return; sleep 10
B touche Escape
autoriser
# Sous le texte d'accueil, dans la partie visible (lire niveau=sommaire : « visible »).
A porte poser-texte id=m texte="Mixte" x=10 y=114 > "$D/1-poser.txt" 2>&1; sleep 8
echo "1. Alice : $(voir)" | tee "$D/etats.txt"
A capture "$D/1-alice.png" moitie; B capture "$D/1-bob.png" moitie

# 2. Alice quitte (administrer, travailler, regarder, changer les codes, limiter, puis « Quitter le
#    partage », portes.rs) ; dehors, le texte ; chez Bob, le rouge.
palette A collaborer; sleep 1.5; for _ in 1 2 3 4 5; do A touche Tab; sleep 0.3; done
A capture "$D/2-alice-menu.png" moitie; A touche Return; sleep 2; A touche Escape; sleep 2
A porte ecrire id=m texte="Mixte d'Alice" > "$D/2-ecrire.txt" 2>&1; sleep 2
B ctrl a; sleep 0.5; palette B rouge; sleep 1; B touche Escape; sleep 3
echo "2. Alice, dehors : $(voir)" | tee -a "$D/etats.txt"
A capture "$D/2-alice.png" moitie; B capture "$D/2-bob.png" moitie

# 3. Alice revient dans la même salle.
collaborer A 0; sleep 12; A touche Escape; sleep 2
echo "3. Alice, revenue : $(voir)" | tee -a "$D/etats.txt"
A capture "$D/3-alice.png" moitie; B capture "$D/3-bob.png" moitie

A arreter; B arreter
grep -rh "canevas partagé\|De retour\|conflit" "$D/alice-sortie" | tee "$D/alice-retour.txt"
grep -rh "canevas partagé" "$D/bob-sortie" | tail -5
echo "fini : $D/etats.txt, et chaque image de $D"
