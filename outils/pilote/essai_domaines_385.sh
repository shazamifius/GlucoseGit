#!/usr/bin/env bash
# **Deux IA donnent chacune un domaine au même texte, au même moment** (🐞 385) : une chez A, une chez B, dans un canevas partagé. Les
# deux domaines restent, chez les deux, que la salle numérote l'une ou l'autre la première. Une minute.
#
#   GLUCOSE_EXE=<binaire> DIRE=<l'exemple dire_les_noeuds de glucose-core> [PORT=8985] bash outils/pilote/essai_domaines_385.sh <dossier neuf>
source "$(dirname "$0")/deux_storyboards.sh"

(B porte lire > /dev/null 2>&1 &); sleep 3; B touche Tab; sleep 0.2; B touche Return; sleep 1
refus=$(B porte lire 2>&1 > /dev/null); [ -z "$refus" ] || { B capture "$D/B.png" moitie; echo "Pas joué : $refus"; exit 2; }
for premier in A B; do
  second=$([ $premier = A ] && echo B || echo A)
  A porte poser-texte id="sujet-$premier" x=0 y=$([ $premier = A ] && echo -2000 || echo -3000) "un sujet" > /dev/null; sleep 2
  retenir $second
  $premier porte poser-domaine nouveau="Eau $premier" ids="sujet-$premier" > /dev/null
  $second porte poser-domaine nouveau="Feu $premier" ids="sujet-$premier" > /dev/null
  rendre $second; sleep 4
  for q in A B; do dits=$($q porte lire ids="sujet-$premier")
    [[ $dits == *"Eau $premier"* && $dits == *"Feu $premier"* ]] && echo "OUI  $premier d'abord : les deux domaines sont là chez $q" ||
      { echo "NON  $premier d'abord : les deux domaines sont là chez $q"; echo "$dits" | cut -c1-600; faux=1; }; done
done
A capture "$D/A.png" moitie; B capture "$D/B.png" moitie; exit $faux
