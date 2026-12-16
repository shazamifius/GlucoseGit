#!/usr/bin/env bash
# **Une salle mêlée, au pilote** (🐞 132, fiche 367) : Alice d'une version d'avant (derrière un
# réseau lent : ce qui descend vers elle arrive 10 s plus tard — l'appel de sa porte prend
# quelques secondes, et le croisement doit tenir dedans), Bob à jour, contre la salle d'un
# relais (local : `npx wrangler dev --ip 127.0.0.1 --port 8787` dans `outils/porte`).
#
#   bash outils/porte/essai/essai_fusion_mixte_pilote.sh <dossier> <binaire d'après> <binaire d'avant> [relais]
#
# 1. Alice (d'avant) partage, Bob (d'après) rejoint ; l'IA d'Alice pose « m » : Bob le voit. Alice
#    se relance une fois, encore d'avant : une version d'avant ne retient le nom de sa salle qu'en y
#    revenant (le défaut réparé avec la fiche 367) — comme son PC, revenu cent fois.
# 2. Le croisement : Bob colore tout en rouge (Ctrl+A, la palette) ; aussitôt après,
#    l'IA d'Alice récrit le texte de « m » — le rouge ne lui est pas encore arrivé. La salle numérote
#    le rouge d'abord. Bob (par champ) garde les deux ; Alice (nœud entier) son texte sans le rouge —
#    la divergence acceptée. (Pas un déplacement : il voyage en delta, nommé, et se compose toujours.)
# 3. Alice est remplacée par la version d'après, dans la même maison : elle revient, et se recolle
#    à la salle (son texte et rouge) ; chez Bob, rien d'écrasé (toujours son texte et rouge).
#
# Alice se lit par sa porte (`lire`) ; Bob, qui a rejoint, n'ouvre pas la sienne à un agent sans
# l'administrateur (fiche 262) : on le regarde.
set -u
D=$1
NEUF=$(realpath -e "$2") || exit 2
VIEUX=$(realpath -e "$3") || exit 2
RELAIS=${4:-http://127.0.0.1:8787}
ICI=$(cd "$(dirname "$0")" && pwd)
P=$ICI/../../pilote/piloter.sh
LENT=8791
rm -rf "$D"; mkdir -p "$D"
A() { GLUCOSE_EXE=$ALICE PILOTE_ETAT=/tmp/glucose-pilote-alice bash "$P" "$@"; }
B() { GLUCOSE_EXE=$NEUF PILOTE_ETAT=/tmp/glucose-pilote-bob bash "$P" "$@"; }
py() { nix shell --impure --expr "(import (builtins.getFlake \"nixpkgs\") {}).python3.withPackages (p: [p.$1])" -c python3 -I "${@:2}"; }
palette() { local qui=$1; shift; $qui ctrlmaj p; sleep 1; $qui taper "$1"; sleep 0.8; $qui touche Return; }
# La première visite d'un agent se demande : la main l'autorise (essai_ecrits_pilote.sh).
autoriser() { (A porte lire niveau=plan > /dev/null 2>&1 &); sleep 3; A clic 960 604; sleep 2; }
# La boîte, la couleur et le texte de « m », chez Alice.
voir() { A porte lire ids=m 2>&1 | grep -o '"boite":{[^}]*}\|"couleur":"[^"]*"\|"texte":"[^"]*"' | tr '\n' ' '; echo; }

if ps -eo args | grep -q "[r]eseau_lent.py .* $LENT "; then
  echo "un réseau lent tient déjà le port $LENT : l'arrêter d'abord" >&2; exit 1
fi
py websockets "$ICI/reseau_lent.py" "$(echo "$RELAIS" | sed 's/^http/ws/')" $LENT 10 > "$D/reseau-lent.txt" 2>&1 &
ALICE=$VIEUX
A demarrer "$D/alice" "$D/alice-sortie" GLUCOSE_RELAIS="http://127.0.0.1:$LENT" GLUCOSE_EXE="$VIEUX"
B demarrer "$D/bob" "$D/bob-sortie" GLUCOSE_RELAIS="$RELAIS" GLUCOSE_EXE="$NEUF"
sleep 18

# 1. Alice partage, Bob rejoint (les gestes de essai_salle_pilote.sh).
palette A collaborer; sleep 1.5; A touche Return; sleep 2; A touche Return; sleep 3
A presse-lire > "$D/code.txt"; A touche Escape
B presse-ecrire "$(cat "$D/code.txt")"
palette B collaborer; sleep 1.5; B touche Tab; sleep 0.3; B touche Return; sleep 2; B touche Return; sleep 2; B touche Return; sleep 10
B touche Escape
autoriser
A porte poser-texte id=m texte="Mixte" x=600 y=400 > "$D/1-poser.txt" 2>&1; sleep 14
echo "1. Alice (d'avant) : $(voir)" | tee "$D/etats.txt"
A porte lire niveau=complet > "$D/1-alice-complet.json" 2>&1
A capture "$D/1-alice.png"; B capture "$D/1-bob.png"
sleep 5; A arreter; sleep 2
A demarrer "$D/alice" "$D/alice-sortie-1" GLUCOSE_RELAIS="http://127.0.0.1:$LENT" GLUCOSE_EXE="$VIEUX"
sleep 35
autoriser

# 2. Le croisement.
B ctrl a; sleep 0.5; palette B rouge; sleep 0.5
A porte ecrire id=m texte="Mixte d'Alice" > "$D/2-ecrire.txt" 2>&1; sleep 16
B touche Escape
echo "2. Alice (d'avant) : $(voir)" | tee -a "$D/etats.txt"
A porte lire niveau=complet > "$D/2-alice-complet.json" 2>&1
A capture "$D/2-alice.png"; B capture "$D/2-bob.png"

# 3. Alice mise à jour, dans la même maison.
sleep 5; A arreter; sleep 2
# Le souvenir que la version d'avant laisse (sans la clé « par_champ »), son code masqué.
sed 's/"code":"[^"]*"/"code":"…"/g' "$D/alice/state/glucose/canevas-partages.json" > "$D/souvenir-d-avant.json"
ALICE=$NEUF
A demarrer "$D/alice" "$D/alice-sortie-2" GLUCOSE_RELAIS="http://127.0.0.1:$LENT" GLUCOSE_EXE="$NEUF"
sleep 35
autoriser
echo "3. Alice (à jour) : $(voir)" | tee -a "$D/etats.txt"
A porte lire niveau=complet > "$D/3-alice-complet.json" 2>&1
A capture "$D/3-alice.png"; B capture "$D/3-bob.png"
grep -rh "canevas partagé" "$D/alice-sortie-2" 2>/dev/null | tee "$D/alice-retour.txt"

A arreter; B arreter
for p in $(ps -eo pid,args | grep "[r]eseau_lent.py .* $LENT " | awk '{print $1}'); do kill "$p"; done
echo "fini : $D/etats.txt, et chaque image de $D"
