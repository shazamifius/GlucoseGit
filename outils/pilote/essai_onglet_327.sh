#!/usr/bin/env bash
# **L'essai réel de la frappe quand on change de tableau** (🐞 327), hors écran : on tape dans un texte, on part sans valider, on
# valide ailleurs, et la porte dit ce que porte le texte. Quatre chemins : un onglet cliqué, un résultat de recherche, un dossier
# ouvert, un onglet neuf par la palette. Une ligne chacun ; « PERDU » est l'échec. Zoom 1.
#
#   GLUCOSE_EXE=<binaire> bash outils/pilote/essai_onglet_327.sh <dossier neuf>
set -u
D=$(realpath -m "$1"); EXE=$(realpath "${GLUCOSE_EXE:?}"); P=$(cd "$(dirname "$0")" && pwd)/piloter.sh
[ -e "$D" ] && { echo "$D existe déjà : un dossier neuf" >&2; exit 2; }
mkdir -p "$D"
p() { PILOTE_ETAT="$D/etat" bash "$P" "$@"; }
trap 'p arreter' EXIT
p demarrer "$D/maison" "$D/sortie" GLUCOSE_EXE="$EXE" > /dev/null 2>&1; sleep 6; p aller 100 700; sleep 0.5
p ctrl a; p touche Delete; sleep 0.8; p ctrl 0; sleep 0.8
p porte lire > /dev/null 2>&1; sleep 1; p touche Tab; sleep 0.2; p touche Return; sleep 1   # la question de la porte : Autoriser
ICI=$(p porte lire | python3 -I -c 'import json,sys; print(json.load(sys.stdin)["tableau"])')
p porte ouvrir-tableau nom=Deux > "$D/deux.json"
DEUX=$(python3 -I -c 'import json,sys; print(json.load(open(sys.argv[1]))["tableau"])' "$D/deux.json")
p porte poser-texte tableau="$DEUX" id=cible x=0 y=0 texte="zebulon" > /dev/null
# Le tableau 1 s'ouvre à la même vue à chaque départ : l'origine du monde est en (126, 530) à l'écran.
essai() { # <nom> <rang> <chemin>
  p porte poser-texte tableau="$ICI" id="c$2" x=0 y=$((($2 - 2) * 160)) texte="avant" > /dev/null; sleep 0.6
  p double 146 $((($2 - 2) * 160 + 556)); sleep 0.8; p touche End; p taper " dix minutes de note"; sleep 0.8
  p capture "$D/$2-a.png" moitie; $3; sleep 1; p capture "$D/$2-b.png" moitie
  p touche Escape; sleep 0.6; p clic 1300 800; sleep 0.8
  p porte lire tableau="$ICI" ids="c$2" | python3 -I -c 'import json,sys
n = json.load(sys.stdin)["noeuds"]; t = n[0]["texte"] if n else "(plus de nœud)"
print(sys.argv[1], ":", "gardé" if "minutes" in t else "PERDU", "|", t)' "$1"
  p clic 70 61; sleep 0.8
}
onglet() { p clic 184 61; }
neuf() { p ctrlmaj p; sleep 0.7; p taper "nouveau board"; sleep 0.6; p touche Return; }
recherche() { p ctrl f; sleep 0.7; p taper zebulon; sleep 0.8; p touche Return; }
essai "un onglet cliqué" 1 onglet
essai "un résultat de recherche" 2 recherche
essai "un onglet neuf" 3 neuf
# En dernier : y entrer laisse la vue du tableau zoomée sur lui. Un dossier, à droite des textes : l'archive d'un nœud ; on y entre d'un double-clic en son milieu.
p porte poser-texte tableau="$ICI" id=range x=700 y=0 texte="rangé" > /dev/null
p porte ranger tableau="$ICI" ids=range nouveau=Dossier > "$D/dossier.json" 2>&1; sleep 0.8
read -r X Y < <(p porte lire tableau="$ICI" | python3 -I -c 'import json,sys
b = next(n["boite"] for n in json.load(sys.stdin)["noeuds"] if n["sorte"] == "dossier")
print(round(b["x"] + b["largeur"] / 2 + 126), round(b["y"] + b["hauteur"] / 2 + 530))')
dossier() { p double "$X" "$Y"; }
essai "un dossier ouvert" 4 dossier
