#!/bin/bash
# **Lire les workflows avant de les envoyer** (le 04/12, un « :: » cassait le YAML de ci.yml : GitHub ne
# l'a pas su lire, et la CI est restée morte sans que personne le voie). `actionlint`, par Nix — aucune
# dépendance au dépôt —, sans shellcheck (ses remarques de style sur les scripts ne sont pas des
# erreurs). À lancer avant tout envoi qui touche `.github/`. Sortie 0 : tous se lisent.
cd "$(dirname "$0")/.."
exec nix shell nixpkgs#actionlint -c actionlint -shellcheck= -pyflakes= "$@"
