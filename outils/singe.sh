#!/usr/bin/env bash
# **La longue partie du singe** (fiche 230) : Glucose joué au hasard pendant <secondes> (25 minutes
# par défaut, sous la règle des 30 minutes), des graines neuves à partir de <graine> (par défaut
# l'heure : chaque lancement explore ailleurs). Une partie qui casse une règle s'arrête, se réduit
# seule et dit ses gestes ; `bash outils/singe.sh <secondes> <graine>` la rejoue à l'identique.
# Le singe joue dans une maison à part (des dossiers temporaires), jamais dans les vôtres.
#
#   bash outils/singe.sh [secondes] [graine]
set -euo pipefail
racine=$(cd "$(dirname "$0")/.." && pwd)
secondes=${1:-1500}
graine=${2:-$(date +%s)}
echo "le singe : $secondes s, graines à partir de $graine"
cd "$racine"
export SORTIE_BRUTE=1  # sortie de cargo sans filtre ; la graine en cours : GLUCOSE_SINGE_JOURNAL=<fichier> (bulle 32)
timeout 1800 bash outils/borne.sh nix develop -c env GLUCOSE_SINGE_SECONDES="$secondes" \
  GLUCOSE_SINGE_GRAINE="$graine" cargo test -p glucose-desktop --lib -- \
  singe_tests::singe_la_longue_partie --exact --ignored --nocapture
