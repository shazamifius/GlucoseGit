#!/usr/bin/env bash
# **Raccourcir un texte rend la place** (🐞 373, fiche 581), dans un vrai Glucose hors écran, réseau coupé : un texte gagne six lignes et
# écarte son voisin ; Glucose se ferme et se rouvre ; le texte redevient court, tout reprend sa place, d'un seul `Ctrl+Z`. Puis sa hauteur
# est tirée à la main : raccourci, il la garde. Les places se lisent par la porte des agents. Une minute.
#
#   GLUCOSE_EXE=<binaire> bash outils/pilote/essai_raccourcir_373.sh <dossier neuf>
set -u
[ $# -eq 1 ] && [ -n "${GLUCOSE_EXE:-}" ] && [ ! -e "$1" ] || { sed -n '2,6p' "$0"; exit 2; }
D=$(realpath -m "$1"); EXE=$(realpath "$GLUCOSE_EXE"); ICI=$(cd "$(dirname "$0")" && pwd); mkdir -p "$D"
P() { PILOTE_ETAT="$D/etat" bash "$ICI/piloter.sh" "$@"; }
trap 'P arreter > /dev/null 2>&1' EXIT
faux=0; juge() { if [ "$1" = "$2" ]; then echo "OUI  $3"; else echo "NON  $3 : « $1 », voulu « $2 »"; faux=1; fi; }
ouvrir() { P demarrer "$D/maison" "$1" GLUCOSE_EXE="$EXE" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > /dev/null 2>&1; sleep 5; }
cadrer() { P ctrlmaj p; sleep 0.8; P taper "Tout cadrer"; sleep 0.6; P touche Return; sleep 1.5; P touche Escape; sleep 0.3; }
boite() { P porte lire niveau=complet 2> /dev/null | python3 -I -c 'import json, sys; b = [n["boite"] for n in json.load(sys.stdin)["noeuds"] if n["id"] == sys.argv[1]][0]; print(b["x"], b["y"], b["largeur"], b["hauteur"])' "$1"; }
places() { echo "$(boite haut) / $(boite bas)"; }
# Rouvre le texte du haut, remplace tout par ces lignes, valide. Un seul Échap : le second désélectionne, et Ctrl+Z rendrait ce choix.
ecrire() { # shellcheck disable=SC2046
  P double $(P viser $(boite haut) centre | tail -1); sleep 0.8; P ctrl a; sleep 0.3
  for ligne in "$@"; do [ "$ligne" = "$1" ] || P touche Return; P taper "$ligne"; done; sleep 0.5; P touche Escape; sleep 0.8; }

ouvrir "$D/sortie"; (P porte lire niveau=plan > /dev/null 2>&1 &); sleep 1.5; P touche Tab; sleep 0.2; P touche Return; sleep 0.8
P touche Escape; P ctrl a; sleep 0.4; P touche Delete; sleep 0.6 # la note de bienvenue
P porte poser-texte id=haut texte="Le haut" x=2000 y=2700 largeur=400 > /dev/null
P porte poser-texte id=bas texte="Le bas" x=2000 y=2790 largeur=400 > /dev/null
cadrer; depart=$(places); echo "au départ : $depart"
ecrire "Le haut" deux trois quatre cinq six sept; long=$(places); echo "écrit : $long"
[ "$long" != "$depart" ] || { echo "Pas joué : écrire n'a rien poussé"; exit 2; }
P capture "$D/1-ecrit.png" moitie; P arreter > /dev/null 2>&1; sleep 1
ouvrir "$D/sortie-2"; (P porte lire niveau=plan > /dev/null 2>&1 &); sleep 1.5; P touche Tab; sleep 0.2; P touche Return; sleep 0.8; cadrer
juge "$(places)" "$long" "rouvert, rien n'a bougé"
ecrire "Le haut"; P capture "$D/2-court.png" moitie
juge "$(places)" "$depart" "raccourci après la réouverture, tout reprend sa place"
P ctrl z; sleep 1; juge "$(places)" "$long" "un seul Ctrl+Z rend tout"
P ctrlmaj z; sleep 1; juge "$(places)" "$depart" "refait"
P clic $(P viser $(boite haut) centre | tail -1); sleep 0.6
ou=$(P viser $(boite haut) se | tail -1); set -- $ou; P aller "$1" "$2"; sleep 0.3; P presser; sleep 0.2; P glisser "$1" "$2" "$1" $(($2 + 90)) 500 60; sleep 0.8; P relacher; sleep 0.8
tiree=$(boite haut); [ "$tiree" != "${depart% / *}" ] || { echo "Pas joué : la poignée n'a pas pris"; exit 2; }
ecrire "Le haut" deux trois quatre cinq six sept huit neuf dix; ecrire court
juge "$(boite haut | cut -d' ' -f4)" "${tiree##* }" "tirée à la main, sa hauteur reste"
P capture "$D/3-tire.png" moitie; exit $faux
