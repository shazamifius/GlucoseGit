#!/usr/bin/env bash
# **Ce qu'une IA agrandit écarte ses voisins, et un petit pas reste petit** (🐞 376 et 375, fiche 596), dans un vrai Glucose hors écran,
# réseau coupé. Une membrane reposée plus large rencontre un texte. Puis le tableau où elle le recouvre déjà, fait par la version d'avant :
# descendre de 5 la descend de 5, avec ce qu'elle porte. Les places se lisent par la porte des agents. Une minute.
#
#   GLUCOSE_EXE=<binaire> GLUCOSE_AVANT=<binaire de la beta.42 ou d'avant> bash outils/pilote/essai_petit_pas_376.sh <dossier neuf>
#
# Le témoin : GLUCOSE_EXE=GLUCOSE_AVANT, il doit rendre des NON.
set -u
[ $# -eq 1 ] && [ -n "${GLUCOSE_EXE:-}" ] && [ -n "${GLUCOSE_AVANT:-}" ] && [ ! -e "$1" ] || { sed -n '2,8p' "$0"; exit 2; }
D=$(realpath -m "$1"); ICI=$(cd "$(dirname "$0")" && pwd); mkdir -p "$D"
P() { PILOTE_ETAT="$D/etat" bash "$ICI/piloter.sh" "$@"; }
trap 'P arreter > /dev/null 2>&1' EXIT
faux=0; juge() { if [ "$1" = "$2" ]; then echo "OUI  $3"; else echo "NON  $3 : « $1 », voulu « $2 »"; faux=1; fi; }
# ouvrir <maison> <sortie> <binaire>, l'accord donné
ouvrir() { P demarrer "$D/$1" "$D/$2" GLUCOSE_EXE="$(realpath "$3")" DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > /dev/null 2>&1; sleep 5
  (P porte lire niveau=plan > /dev/null 2>&1 &); sleep 1.5; P touche Tab; sleep 0.2; P touche Return; sleep 0.8; }
voir() { P ctrlmaj p; sleep 0.8; P taper "Tout cadrer"; sleep 0.6; P touche Return; sleep 1.5; P capture "$D/$1" moitie; }
fermer() { P arreter > /dev/null 2>&1; sleep 1; }
boite() { P porte lire niveau=complet 2> /dev/null | python3 -I -c 'import json, sys
b = [n["boite"] for n in json.load(sys.stdin)["noeuds"] if n["id"] == sys.argv[1]][0]; print(*(round(b[k]) for k in ("x", "y", "largeur", "hauteur")))' "$1"; }
recouvre() { python3 -I -c 'import sys
a, b = (list(map(int, s.split())) for s in sys.argv[1:]); print("oui" if a[0] < b[0]+b[2] and b[0] < a[0]+a[2] and a[1] < b[1]+b[3] and b[1] < a[1]+a[3] else "non")' "$(boite "$1")" "$(boite "$2")"; }
scene() { P porte poser-membrane id=grande titre="La grande" x=2000 y=2000 largeur=600 hauteur=500 > /dev/null
  P porte poser-texte id=dedans dans=grande texte="Dedans" x=2100 y=2200 largeur=200 > /dev/null
  P porte poser-texte id=voisin texte="Le voisin" x=2700 y=2200 largeur=300 > /dev/null; }
elargir() { P porte poser-membrane id=grande titre="La grande" largeur=900 hauteur=500 > /dev/null; sleep 0.5; }

ouvrir neuve s1 "$GLUCOSE_EXE"; scene; [ "$(recouvre grande voisin)" = non ] || { echo "Pas joué : la scène"; exit 2; }
elargir; juge "$(boite grande | cut -d' ' -f1-3)" "2000 2000 900" "la membrane s'élargit sur place"
juge "$(recouvre grande voisin)" non "son voisin n'est pas recouvert"; voir 1-elargie.png; fermer

ouvrir vieille s2 "$GLUCOSE_AVANT"; scene; elargir; [ "$(recouvre grande voisin)" = oui ] || { echo "Pas joué : la version d'avant ne recouvre rien"; exit 2; }
fermer; ouvrir vieille s3 "$GLUCOSE_EXE"
g=$(boite grande); d=$(boite dedans); v=$(boite voisin); read -r x y l h <<< "$g"
P porte deplacer id=grande x="$x" y=$((y + 5)) > "$D/reponse.txt"; sleep 0.5
juge "$(boite grande)" "$x $((y + 5)) $l $h" "descendre de 5 la descend de 5"
read -r x y l h <<< "$d"; juge "$(boite dedans)" "$x $((y + 5)) $l $h" "ce qu'elle porte la suit"
juge "$(boite voisin)" "$v" "le voisin ne bouge pas"; voir 2-pas.png; exit $faux
