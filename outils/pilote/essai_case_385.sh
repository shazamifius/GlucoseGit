#!/usr/bin/env bash
# **Écrire dans une case pendant qu'un autre en glisse une** (🐞 385) : deux vrais Glucose dans un canevas partagé, chacun derrière un
# réseau qu'on retient. Le premier numéroté est choisi : son geste part, puis celui de l'autre, qui n'avait encore rien reçu.
# À chaque tour, chaque case porte son mot, une seule fois, et sa place à elle ; les deux écrans disent pareil. Deux minutes.
#
#   GLUCOSE_EXE=<binaire> DIRE=<l'exemple dire_les_noeuds de glucose-core> [EXE_B=<binaire>] [PORT=8985] bash outils/pilote/essai_case_385.sh <dossier neuf>
source "$(dirname "$0")/deux_storyboards.sh"

retenir B; ecrire A 3 "ecrit par A"; prendre B 1 1760; rendre B; juger "le mot d'abord, le glisser ensuite" "ecrit par A"
retenir A; prendre B 1 1760; ecrire A 3 "encore par A"; rendre A; juger "le glisser d'abord, le mot ensuite" "encore par A"
retenir B; prendre A 1 1760; ecrire B 3 "ecrit par B"; rendre B; juger "B écrit, A glisse d'abord" "ecrit par B"
retenir A; ecrire B 2 "encore par B"; prendre A 1 1760; rendre A; juger "B écrit d'abord, A glisse" "encore par B"
A capture "$D/A.png" moitie; B capture "$D/B.png" moitie; exit $faux
