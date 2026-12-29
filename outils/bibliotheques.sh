#!/usr/bin/env bash
# **Les bibliothèques que Glucose ouvre à l'exécution**, lues dans le profil du dépôt (`glucose.sh` le tient à jour).
#   bash outils/bibliotheques.sh <profil>
#
# Le profil est un fichier où Nix a déjà écrit leur liste. La demander à `nix develop` prenait 160 ms, et laissait deux dossiers
# vides dans /tmp à chaque commande `glucose` : des centaines de milliers en deux semaines, qu'un démarrage passait une minute à
# effacer. Un Nix qui l'écrirait autrement ne casse rien : on le lui demande, comme avant.
set -u
liste=$(sed -n 's/.*"LD_LIBRARY_PATH": *{"type": *"exported", *"value": *"\([^"\\]*\)".*/\1/p' "$1" 2>/dev/null)
[ -n "$liste" ] || liste=$(nix develop "$1" -c printenv LD_LIBRARY_PATH 2>/dev/null)
printf '%s\n' "$liste"
