#!/usr/bin/env bash
# **L'essai du 🐞 381** : on glisse une membrane minimisée, et son contenu reste dedans tout le long, pas seulement au relâchement.
# Trois captures : avant, tenue en l'air, lâchée. Sur chacune, le texte est au même endroit de la membrane. Une demi-minute.
#   GLUCOSE_EXE=<binaire> bash outils/pilote/essai_glisser_minimisee_381.sh <dossier neuf>
set -u
D=$1; P=$(cd "$(dirname "$0")" && pwd)/piloter.sh; [ -e "$D" ] && { echo "$D existe déjà" >&2; exit 2; }
mkdir -p "$D"
export PILOTE_ETAT=/tmp/glucose-pilote-381-$(basename "$D")
g() { bash "$P" "$@"; }
# L'accord des agents se retient avec un document : une première ouverture l'écrit.
g demarrer "$D/maison" "$D/s0"; sleep 5; g touche t; sleep 0.4; g clic 900 900; sleep 0.8; g taper x; g touche Escape; sleep 2; g arreter
g demarrer "$D/maison" "$D/s1" GLUCOSE_PERF=1; sleep 5; g touche Escape
g porte poser-membrane id=m titre=Cachette x=4200 y=300 largeur=1500 hauteur=1200
g porte poser-texte id=a dans=m x=4400 y=600 "Je reste dans ma membrane"
g ctrl f; sleep 0.8; g taper Cachette; sleep 1; g touche Return; sleep 1.5
g ctrlmaj p; sleep 1; g taper "Entrer dans la membrane"; sleep 0.8; g touche Return; sleep 1.5
g languette minimiser; sleep 0.4; g presser; g relacher; sleep 1
g porte poser-membrane id=m largeur=300 hauteur=240; g touche Escape; sleep 1
g ctrl f; sleep 0.8; g taper Cachette; sleep 1; g touche Return; sleep 1.5; g touche Escape; sleep 0.8
g capture "$D/0-avant.png"
g viser 4250 500 20 20 centre; sleep 0.4; g presser; g relacher; sleep 0.8
read -r x y < <(g viser 4250 500 20 20 centre | head -1); sleep 0.5; g presser; sleep 0.3
g glisser "$x" "$y" "$(($x + 400))" "$(($y - 150))" 800 60; sleep 1.6
g capture "$D/1-tenue.png"; g relacher; sleep 1; g capture "$D/2-lachee.png"
g porte lire > "$D/lire.json"; g arreter
