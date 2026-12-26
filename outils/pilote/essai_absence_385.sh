#!/usr/bin/env bash
# **Une absence sans réseau** (🐞 385) : B, absent `ABSENCE` secondes (70 par défaut), glisse cinq cases pendant que A écrit dans les
# quatre ; puis l'inverse. Rien ne manque au retour. Une minute et demie, plus les deux absences.
#
# Le premier sens est celui qui perdait les mots : au retour, les glissers de l'absent passent après les mots de l'autre. Joué sur la 41, il
# tombe ; le second y tenait déjà.
#
#   GLUCOSE_EXE=<binaire> DIRE=<l'exemple dire_les_noeuds de glucose-core> [PORT=8985] bash outils/pilote/essai_absence_385.sh <dossier neuf>
source "$(dirname "$0")/deux_storyboards.sh"

absence() { local glisse=$1 ecrit=$2 mot=$3 k; retenir B
  for k in 1 2 3 4; do ecrire "$ecrit" $k "$mot $k"; done; for k in 1 2 1 3 1; do prendre "$glisse" $k fin; done
  sleep "${ABSENCE:-70}"; rendre B; sleep 8; juger "$glisse glisse, $ecrit écrit, B absent ${ABSENCE:-70} s" "$mot 1"
  for k in 2 3 4; do la "$mot $k"; done; }
absence B A present
absence A B absent
A capture "$D/A.png" moitie; B capture "$D/B.png" moitie; exit $faux
