#!/usr/bin/env bash
# **Borner un exécutable d’épreuves** (le singe, fiche 266) : un mutant qui boucle en allouant ne doit pas faire sauter la borne de toute la commande (OOM : code 143, tout le singe perdu). Usage : CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER=$PWD/outils/borne_epreuve.sh bash outils/borne.sh nix develop -c cargo mutants …
ulimit -v 6000000
exec "$@"
