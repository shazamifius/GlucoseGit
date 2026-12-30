#!/usr/bin/env bash
# **Les pixels montrés après un arrêt net** (🐞 459) : une main tire le canevas au clic molette, s'arrête, revient ; une bande de
# l'écran est filmée, puis chaque image se recale sur la précédente (`pixels.py`). La vue peut être immobile et l'image bouger
# encore : c'est l'image qu'on juge ici. Sans fenêtre visible, une minute.
#   bash outils/pilote/filmer_459.sh <binaire> [sway|niri] [GLUCOSE_PRESENT=fifo …]
# Un niri imbriqué annonce 60 Hz quoi qu'il en soit : n'y juger que l'ordre des images.
set -u
exe=$(realpath "$1"); compo=${2:-sway}; shift; [ $# -gt 0 ] && shift
ici=$(cd "$(dirname "$0")" && pwd); racine=$(cd "$ici/../.." && pwd); P=$ici/piloter.sh; doc=${DOCUMENT:-$racine/GLUCOSE PROJET.glucose}
export PILOTE_HZ=${PILOTE_HZ:-164.958} PILOTE_ECRAN=2560x1440 PILOTE_COMPOSITEUR=$compo PILOTE_SCENARIO='3 voler -65 -1592 0.6\n1200 quitter\n'
D=$(mktemp -d /tmp/gp.pixels.XXXX); export PILOTE_ETAT=$D/etat; T=$D/sortie/sortie.txt
trap 'bash "$P" arreter >/dev/null 2>&1; rm -rf "$D"' EXIT
paquet() { nix build --inputs-from "$racine" "nixpkgs#$1" --print-out-paths --no-link 2>/dev/null | head -1; }
rec=$(paquet wf-recorder)/bin/wf-recorder; ff=$(paquet ffmpeg-headless.bin)/bin
py=$(nix build --impure --print-out-paths --no-link --expr '(import (builtins.getFlake "nixpkgs") {}).python3.withPackages (p: [p.numpy])' 2>/dev/null)/bin/python3
mkdir -p "$D/maison/state/glucose/brouillons"; [ -f "$doc" ] && cp "$doc" "$D/maison/state/glucose/brouillons/mesure.glucose"
bash "$P" demarrer "$D/maison" "$D/sortie" GLUCOSE_EXE="$exe" GLUCOSE_PERF=1 GLUCOSE_PERIODE_NS=$(awk "BEGIN{printf \"%d\", 1e9/$PILOTE_HZ}") DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part "$@" >/dev/null 2>&1
for _ in $(seq 100); do grep -aq "frame #" "$T" 2>/dev/null && break; sleep 0.2; done
c=$(cat "$D/etat/compo"); [ "$compo" = niri ] && NIRI_SOCKET=$(ls "$c"/niri.wayland-2.*.sock) niri msg action maximize-column
sleep 3; grep -a "cadence de l'ecran\|succession" "$T"
bash "$P" aller 1700 700; sleep .4; bash "$P" milieu-presser; sleep .2
# Une bande de l'écran, sans perte. TERM, jamais INT : lancé en fond, l'enregistreur ignore INT ; et il ne finit qu'à l'image suivante.
env -u SWAYSOCK XDG_RUNTIME_DIR="$c" WAYLAND_DISPLAY=wayland-1 "$rec" -y -g "500,300 1400x500" -c ffv1 -x gray -f "$D/f.mkv" > /dev/null 2>&1 & r=$!
sleep 1; for _ in 1 2; do bash "$P" glisser 1700 700 1100 700 400 1000; sleep 1; bash "$P" glisser 1100 700 1700 700 400 1000; sleep 1; done
kill -TERM $r; bash "$P" aller 1690 690; bash "$P" aller 1700 700
for _ in $(seq 20); do kill -0 $r 2>/dev/null || break; sleep .1; done; kill -9 $r 2>/dev/null
"$ff/ffprobe" -v error -show_entries packet=pts_time -of csv=p=0 "$D/f.mkv" > "$D/pts"
"$ff/ffmpeg" -v error -y -i "$D/f.mkv" -fps_mode passthrough -f rawvideo -pix_fmt gray "$D/f.gray" && "$py" -I "$ici/pixels.py" "$D/f.gray" "$D/pts" 1400 500 ${DETAIL:-}
