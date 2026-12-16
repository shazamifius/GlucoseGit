#!/usr/bin/env bash
# **L'essai du 🐞 140** (fiche 381) : le vrai Glucose hors écran, trois flèches qui contournent
# le même bloc. Le verdict est à l'œil, sur les captures : chacune sur sa voie, aucune sous une
# autre ; puis le bloc déplacé à la main, les voies le suivent.
#
#   GLUCOSE_EXE=<binaire> bash outils/pilote/essai_voies_140.sh <dossier>
#
# Les places sont celles d'un écran de 1920 × 1080 (le pilote) et d'un Glucose neuf.
set -u
D=$1
P=$(cd "$(dirname "$0")" && pwd)/piloter.sh
rm -rf "$D"; mkdir -p "$D"
G() { PILOTE_ETAT=/tmp/glucose-pilote-140 bash "$P" "$@"; }
palette() { G ctrlmaj p; sleep 1; G taper "$1"; sleep 0.8; G touche Return; }

G demarrer "$D/maison" "$D/sortie"
sleep 18
# L'accord de la porte d'abord, puis la scène : « s » à gauche, « t », « u », « v » à droite,
# « o » haut et étroit en travers.
(G porte poser-texte id=s texte="Source" x=0 y=200 largeur=160 >/dev/null 2>&1 &)
sleep 3; G clic 960 604; sleep 3
G porte poser-texte id=s texte="Source" x=0 y=200 largeur=160 >/dev/null
G porte poser-texte id=t texte="Vers T" x=900 y=120 largeur=160 >/dev/null
G porte poser-texte id=u texte="Vers U" x=900 y=260 largeur=160 >/dev/null
G porte poser-texte id=v texte="Vers V" x=900 y=400 largeur=160 >/dev/null
O=$(printf 'Obstacle %.0s' $(seq 1 60))
G porte poser-texte id=o texte="$O" x=420 y=100 largeur=120 >/dev/null
for c in t u v; do G porte relier id="f-$c" source=s cible=$c >/dev/null; done
palette "Tout cadrer"; sleep 3
G capture "$D/1-trois-voies.png"
# De près : trois voies parallèles, rangées selon leur arrivée, la plus proche au large du bloc.
G aller 925 197; sleep 0.5; G molette -6 600; sleep 2.5
G capture "$D/2-de-pres.png" "560,0 800x600"
# Le bloc glissé à la main, vers le haut : les chemins changent, les voies suivent.
palette "Tout cadrer"; sleep 3
G aller 925 650; sleep 0.3; G presser; sleep 0.3
for y in 620 580 540 500 470; do G aller 925 $y; sleep 0.15; done
G relacher; sleep 2; G touche Escape
palette "Tout cadrer"; sleep 3
G capture "$D/3-glisse.png" "560,60 800x400"
G arreter
echo "captures : $D/1-trois-voies.png, 2-de-pres.png, 3-glisse.png"
