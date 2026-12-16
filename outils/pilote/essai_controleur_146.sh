#!/usr/bin/env bash
# **L'essai du 🐞 146** (fiche 382) : la scène du 140 (trois flèches au-dessus d'un bloc), puis
# `glucose verifier` par la porte du vrai Glucose — aucune superposition — ; puis la flèche du bord
# retirée : les deux qui restent reprennent deux voies (le fantôme du 140 n'en garde pas trois).
#
#   GLUCOSE_EXE=<binaire> bash outils/pilote/essai_controleur_146.sh <dossier>
set -u
D=$1
P=$(cd "$(dirname "$0")" && pwd)/piloter.sh
rm -rf "$D"; mkdir -p "$D"
G() { PILOTE_ETAT=/tmp/glucose-pilote-146 bash "$P" "$@"; }
palette() { G ctrlmaj p; sleep 1; G taper "$1"; sleep 0.8; G touche Return; }

G demarrer "$D/maison" "$D/sortie"
sleep 18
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
G aller 925 197; sleep 0.5; G molette -6 600; sleep 2.5
G capture "$D/1-trois-voies.png" "560,0 800x600"
G porte verifier > "$D/verifier.json" 2>&1
G porte retirer ids=f-t >/dev/null
sleep 2
G capture "$D/2-deux-voies.png" "560,0 800x600"
G arreter
echo "captures : $D/1-trois-voies.png, 2-deux-voies.png ; constat : $D/verifier.json"
