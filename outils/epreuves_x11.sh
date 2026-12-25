#!/usr/bin/env bash
# **Les épreuves du presse-papiers sous X11, dans un vrai serveur X** (un Xvfb à elles). GitHub les joue ; ici, sans serveur, elles se
# sautent et la suite reste verte : un garde de X11 qu'on casse ne se voit qu'avec ce script.
#
#   bash outils/borne.sh nix develop -c bash outils/epreuves_x11.sh [filtre]
set -u
racine=$(cd "$(dirname "$0")/.." && pwd)
command -v xclip > /dev/null || exec nix shell --inputs-from "$racine" nixpkgs#xclip -c bash "$0" "$@"
# `-noreset` : sinon le serveur repart de zéro quand sa dernière cliente le quitte, et refuse celle qui arrive à ce moment.
n=$((90 + RANDOM % 900)); while [ -e "/tmp/.X11-unix/X$n" ]; do n=$((n + 1)); done
Xvfb ":$n" -screen 0 640x480x24 -nolisten tcp -noreset > /dev/null 2>&1 & ecran=$!
trap 'kill "$ecran" 2>/dev/null' EXIT
for _ in $(seq 50); do [ -S "/tmp/.X11-unix/X$n" ] && break; sleep 0.1; done
# Sans serveur, rien ne se nomme : les épreuves tombent en disant ce qui leur manque (SAUTÉE-1).
[ -S "/tmp/.X11-unix/X$n" ] && export GLUCOSE_ECRAN_X_D_EPREUVE=":$n"
GLUCOSE_EXIGER_UN_SERVEUR_X=1 cargo test -p glucose-desktop --lib -- "${1:-selection_x11}"
