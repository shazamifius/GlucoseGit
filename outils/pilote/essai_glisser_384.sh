#!/usr/bin/env bash
# **Glisser chacun une case au même moment** (🐞 384) : deux ou trois vrais Glucose dans un canevas partagé, chacun derrière un réseau qu'on
# retient. Personne n'avait reçu le geste des autres. À la fin : les écrans pareils, chaque case son numéro, sa place et son mot.
#
# `EXE_B=<une version d'avant>` : elle ne répare rien, et l'essai dit ce qui reste de travers, puis si le glisser suivant remet droit.
# `ETEINT=oui` : le dernier numéroté s'éteint avant que la salle lui ait répondu ; de même.
#
#   GLUCOSE_EXE=<binaire> DIRE=<l'exemple dire_les_noeuds de glucose-core> [TROIS=oui] [EXE_B=<binaire>] [ETEINT=oui] [PORT=8995] bash outils/pilote/essai_glisser_384.sh <dossier neuf>
PORT=${PORT:-8995}; source "$(dirname "$0")/deux_storyboards.sh"
mots() { for m in un deux trois quatre; do la "$m"; done; }

if [ -n "${ETEINT:-}" ]; then
  retenir A; retenir B; prendre A 1 fin; prendre B 4 debut; rendre A; sleep 1.5; rendre B; sleep "${APRES:-0.05}"
  for p in $(pgrep -f -- "^$EXE_B( |\$)"); do tr '\0' '\n' < "/proc/$p/environ" 2> /dev/null | grep -qx "HOME=$D/B" && kill -KILL "$p"; done
  B arreter; sleep 2; TOUS=A; juger "le dernier s'est éteint" un; mots
  prendre A 2 fin; juger "le glisser d'après" un; mots
  exit $faux
fi
retenir B; prendre A 1 fin; prendre B 4 debut; rendre B; juger "A d'abord, B ensuite" un; mots
retenir A; prendre B 1 3; prendre A 2 fin; rendre A; juger "B d'abord, A ensuite" un; mots
if [ -n "${TROIS:-}" ]; then
  retenir A; retenir B; retenir C; prendre A 1 fin; prendre B 4 debut; prendre C 2 fin
  rendre C; rendre B; rendre A; juger "trois à la fois" un; mots
fi
prendre A 2 fin; juger "le glisser d'après" un; mots
for q in $TOUS; do $q capture "$D/$q.png" moitie; done; exit $faux
