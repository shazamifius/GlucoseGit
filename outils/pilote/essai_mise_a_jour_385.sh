#!/usr/bin/env bash
# **Mettre à jour un partage, un appareil puis l'autre** (🐞 385) : deux Glucose d'avant travaillent ensemble ; A perd le réseau, écrit,
# se ferme et rouvre à jour ; ils travaillent encore ; puis B fait de même. Rien d'écrit ne manque, et les deux finissent pareils.
# Deux minutes et demie.
#
#   GLUCOSE_EXE=<neuf> EXE_AVANT=<d'avant> DIRE=<l'exemple dire_les_noeuds de glucose-core> [PORT=8985] bash outils/pilote/essai_mise_a_jour_385.sh <dossier neuf>
EXE_A=$EXE_AVANT; EXE_B=$EXE_AVANT; source "$(dirname "$0")/deux_storyboards.sh"
NEUF=$GLUCOSE_EXE
# L'œil sur ce que chacun dit, sans juger : deux versions peuvent placer une case autrement.
montrer() { sleep 2; cases A; cases B; echo "     $1"; paste -d'|' <(suite A) <(suite B) | sed 's/^/     /'; }

for k in 1 2 3; do prendre A 1 1760; ecrire B $k "histoire $k"; prendre B 4 780; ecrire A $k "suite $k"; done
montrer "tous deux d'avant"

retenir A; ecrire A 2 "attend chez A"; prendre B 1 1760; ecrire B 4 "chez B"
rouvrir A "$NEUF"; montrer "A à jour, B d'avant"; la "attend chez A"; la "chez B"
A capture "$D/A-a-jour.png" moitie

ecrire A 1 "le lendemain"; sleep 1; prendre B 1 1760; montrer "une journée ensemble"; la "le lendemain"
retenir B; ecrire B 3 "attend chez B"; prendre A 1 1760
rouvrir B "$NEUF"; juger "tous deux à jour" "attend chez B"

A capture "$D/A.png" moitie; B capture "$D/B.png" moitie; exit $faux
