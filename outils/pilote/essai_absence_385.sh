#!/usr/bin/env bash
# **Une absence sans réseau, puis deux IA sur le même texte** (🐞 385) : B écrit dans ses quatre cases pendant que A en glisse cinq, et le
# réseau ne revient qu'après `ABSENCE` secondes (70 par défaut) ; puis chaque IA donne un domaine au même texte, au même moment.
# Une minute et demie, plus l'absence.
#
#   GLUCOSE_EXE=<binaire> DIRE=<l'exemple dire_les_noeuds de glucose-core> [PORT=8985] bash outils/pilote/essai_absence_385.sh <dossier neuf>
source "$(dirname "$0")/deux_storyboards.sh"

retenir B; for k in 1 2 3 4; do ecrire B $k "absent $k"; done; for k in 1 2 1 3 1; do prendre A $k 1760; done
sleep "${ABSENCE:-70}"; rendre B; sleep 8; juger "une absence de ${ABSENCE:-70} s" "absent 1"; for k in 2 3 4; do la "absent $k"; done

(B porte lire > /dev/null 2>&1 &); sleep 3; B touche Return; sleep 1
A porte poser-texte id=sujet x=0 y=-2000 "un sujet" > /dev/null; sleep 2
retenir B; A porte poser-domaine nouveau=Eau ids=sujet > /dev/null; B porte poser-domaine nouveau=Feu ids=sujet > /dev/null; rendre B; sleep 4
for q in A B; do dits=$($q porte lire ids=sujet)
  [[ $dits == *Eau* && $dits == *Feu* ]] && echo "OUI  les deux domaines sont là chez $q" || { echo "NON  les deux domaines sont là chez $q"; echo "$dits" | cut -c1-600; faux=1; }; done
A capture "$D/A.png" moitie; B capture "$D/B.png" moitie; exit $faux
