#!/usr/bin/env bash
# **La vue tremble-t-elle ?** (🐞 459) Sur un écran à 164,958 Hz, une main tire le canevas au clic molette et s'arrête net, puis
# le pavé le lance et le lâche. Pour chaque geste : la place de la vue à l'instant où l'écran l'a MONTRÉE (`paru_us`), son plus
# grand écart à la droite de ses voisines, les retours en arrière, les bascules de la finesse, et ce qui bouge après l'arrêt.
# `AVEC="GLUCOSE_PRESENT=fifo"` : une variable de plus pour Glucose ; `GARDER=<fichier>` : la trace.
#   PILOTE_HZ=164.958 bash outils/pilote/mesure_tremblement_459.sh <binaire> [document.glucose]
set -u
exe=$1; ici=$(cd "$(dirname "$0")" && pwd); P=$ici/piloter.sh; doc=${2:-$ici/../../GLUCOSE PROJET.glucose}
export PILOTE_HZ=${PILOTE_HZ:-164.958}
D=$(mktemp -d /tmp/gp.tremble.XXXX); export PILOTE_ETAT=$D/etat; T=$D/sortie/sortie.txt
G() { bash "$P" "$@"; }
trap 'G arreter >/dev/null 2>&1; [ -n "${GARDER:-}" ] && cp "$T" "$GARDER"; rm -rf "$D"' EXIT
mkdir -p "$D/maison/state/glucose/brouillons"; [ -f "$doc" ] && cp "$doc" "$D/maison/state/glucose/brouillons/mesure.glucose"
G demarrer "$D/maison" "$D/sortie" GLUCOSE_EXE="$exe" GLUCOSE_PERF=1 GLUCOSE_PERIODE_NS=$(awk "BEGIN{printf \"%d\", 1e9/$PILOTE_HZ}") DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part ${AVEC:-} >/dev/null 2>&1
for _ in $(seq 40); do grep -aq "frame #" "$T" 2>/dev/null && break; sleep 0.3; done; sleep 3; grep -a "cadence de l'ecran\|succession" "$T"
geste() { local nom=$1 n; shift; n=$(wc -l < "$T"); "$@"; sed -n "$n,\$p" "$T" | python3 -I "$ici/tremblement.py" "$nom"; }
souris() { G aller 1500 700; sleep 0.4; G milieu-presser; sleep 0.2; G glisser 1500 700 700 700 800 "$1"; sleep 1.5; G milieu-relacher; sleep 0.6; }
pave() { G aller 900 600; sleep 0.3; G pave 12 60 8; sleep 2.6; }
geste "souris à 1000 Hz" souris 1000; geste "souris à 125 Hz" souris 125; geste pavé pave; geste pavé pave
