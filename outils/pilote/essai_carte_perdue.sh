#!/usr/bin/env bash
# **La carte graphique se perd en pleine session**, jouée : `GLUCOSE_PERDRE_LA_CARTE` la détruit après tant d'envois. Glucose doit
# rester ouvert, le dire, et continuer par le processeur : ce qu'on tape ensuite doit se voir et se garder.
#
#   GLUCOSE_EXE=<binaire> bash outils/pilote/essai_carte_perdue.sh <dossier neuf>
set -u
D=$1; P=$(cd "$(dirname "$0")" && pwd)/piloter.sh; RATES=0; M=/run/opengl-driver/share
[ -e "$D" ] && { echo "$D existe déjà : donner un dossier neuf" >&2; exit 2; }
mkdir -p "$D"
G() { PILOTE_ETAT=/tmp/glucose-pilote-perdue bash "$P" "$@"; }
oui() { if eval "$2"; then echo "OUI  $1"; else echo "NON  $1"; RATES=$((RATES + 1)); fi; }
S="$D/sortie/sortie.txt"
trap 'G arreter' EXIT
G demarrer "$D/maison" "$D/sortie" DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part GLUCOSE_CARTE=rapide LIBGL_ALWAYS_SOFTWARE=1 \
  __EGL_VENDOR_LIBRARY_FILENAMES=$M/glvnd/egl_vendor.d/50_mesa.json VK_DRIVER_FILES=$M/vulkan/icd.d/lvp_icd.x86_64.json \
  GLUCOSE_PERDRE_LA_CARTE=60
sleep 6
for i in $(seq 60); do G aller $((400 + i * 8)) $((300 + i * 4)); done
sleep 2; G capture "$D/perdue.png"
oui "la perte se dit au journal" 'grep -q "la carte graphique est perdue" "$S"'
oui "le processeur prend la suite" 'grep -q "carte perdue : présentation par le processeur" "$S"'
oui "une seule fois" '[ "$(grep -c "carte perdue : présentation" "$S")" = 1 ]'
oui "aucune panique" '! grep -q "panicked" "$S"'
G touche Escape; sleep 0.5; G capture "$D/avant.png"; G ctrlmaj p; sleep 1; G capture "$D/apres.png"
oui "l'image suit encore la main" '! cmp -s "$D/avant.png" "$D/apres.png"'
echo "à regarder : $D/perdue.png (la phrase), $D/apres.png"
exit $RATES
