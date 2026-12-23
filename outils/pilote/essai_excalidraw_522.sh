#!/usr/bin/env bash
# **L'essai réel de l'import d'un dessin d'Excalidraw** (fiche 522) : chaque dessin donné s'importe par la palette dans un vrai
# Glucose hors écran, se cadre, et se capture. Les captures se regardent : des épreuves vertes ne disent pas si c'est lisible.
#
#   GLUCOSE_EXE=target/debug/glucose-desktop bash outils/pilote/essai_excalidraw_522.sh <dossier neuf> <fichier.excalidraw>…
set -u
D=$(realpath -m "$1"); shift; EXE=$(realpath "${GLUCOSE_EXE:?}"); P=$(cd "$(dirname "$0")" && pwd)/piloter.sh
[ -e "$D" ] && { echo "$D existe déjà : un dossier neuf" >&2; exit 2; }
mkdir -p "$D"
p() { PILOTE_ETAT="$D/etat" bash "$P" "$@"; }
trap 'p arreter' EXIT
p demarrer "$D/maison" "$D/sortie" GLUCOSE_EXE="$EXE" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > /dev/null 2>&1
sleep 6; p aller 100 600; sleep 0.5; p touche Escape; sleep 0.5
for f in "$@"; do
  n=$(basename "$f" .excalidraw)
  p ctrlmaj p; sleep 0.8; p taper "importer un document"; sleep 0.7; p touche Return; sleep 1.2
  p ctrl a; p taper "$(realpath "$f")"; sleep 0.4; p touche Return; sleep 2.5
  p capture "$D/$n.png"
  # De près, au milieu : la vue d'ensemble ne dit pas si les textes se lisent.
  p aller 900 560; p molette -5 400; sleep 1.5; p capture "$D/$n-pres.png"; p aller 100 600
done
