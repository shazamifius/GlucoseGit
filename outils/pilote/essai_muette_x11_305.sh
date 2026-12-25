#!/usr/bin/env bash
# **Coller ce qu'une application figée a copié, sous X11** (🐞 305) : `essai_muette_305.sh` le joue sous Wayland, celui-ci dans un écran
# X11 imité (Xvfb). Dans un texte : `Ctrl+V` pendant que l'application est arrêtée net (`SIGSTOP`), la suite se tape sans attendre ; elle
# repart, et le texte copié se pose **avant** la suite. C'est Glucose lui-même qui rend le texte, par `Ctrl+A` puis `Ctrl+C`.
#
#   GLUCOSE_EXE=target/debug/glucose-desktop bash outils/pilote/essai_muette_x11_305.sh <dossier neuf>
set -u
D=$(realpath -m "$1"); EXE=$(realpath "${GLUCOSE_EXE:?}"); R=$(cd "$(dirname "$0")/../.." && pwd)
[ -e "$D" ] && { echo "$D existe déjà : un dossier neuf" >&2; exit 2; }
if ! command -v xdotool > /dev/null || ! command -v xclip > /dev/null || ! command -v import > /dev/null; then
  exec nix shell --inputs-from "$R" nixpkgs#xdotool nixpkgs#xclip nixpkgs#imagemagick -c bash "$0" "$1"
fi
mkdir -p "$D/maison/state/glucose" "$D/temp"
printf 'envoyer=non\nvue=oui\ninstallation=%032x\n' 3 > "$D/maison/state/glucose/telemetrie.txt"
e=${ECRAN:-88}; export DISPLAY=":$e"; unset WAYLAND_DISPLAY
Xvfb ":$e" -screen 0 1600x900x24 -nolisten tcp -noreset > "$D/xvfb.txt" 2>&1 & ecran=$!
COPIE=; app=
trap 'kill -CONT $COPIE 2>/dev/null; kill $COPIE $app $ecran 2>/dev/null' EXIT
for _ in $(seq 50); do [ -S "/tmp/.X11-unix/X$e" ] && break; sleep 0.1; done
env HOME="$D/maison" XDG_STATE_HOME="$D/maison/state" XDG_DATA_HOME="$D/maison/data" XDG_CONFIG_HOME="$D/maison/config" \
  XDG_CACHE_HOME="$D/maison/cache" TMPDIR="$D/temp" GLUCOSE_MISE_A_JOUR=non GLUCOSE_PERF=1 \
  DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part "$EXE" > "$D/sortie.txt" 2>&1 & app=$!
f=
for _ in $(seq 100); do f=$(xdotool search --onlyvisible --name Glucose 2>/dev/null | head -1); [ -n "$f" ] && break; sleep 0.2; done
[ -n "$f" ] || { echo "RATÉ : aucune fenêtre"; tail -5 "$D/sortie.txt"; exit 1; }
sleep 3; xdotool windowfocus "$f" 2>/dev/null; sleep 0.3
images() { grep -ac 'frame #' "$D/sortie.txt"; }
printf 'COLLE' | xclip -selection clipboard -quiet > /dev/null 2>&1 & COPIE=$!
sleep 0.5
xdotool mousemove 800 450; sleep 0.2; xdotool key --clearmodifiers t; sleep 0.3
xdotool click 1; sleep 0.6
xdotool type --delay 60 'avant '; sleep 0.4
import -window root "$D/0-avant.png"
kill -STOP "$COPIE"
xdotool key --clearmodifiers ctrl+v; sleep 0.3; avant=$(images)
xdotool type --delay 60 ' la suite'; sleep 1.2; apres=$(images)
import -window root "$D/1-attend.png"
echo "images dessinées pendant l'attente : $((apres - avant))"
[ $((apres - avant)) -gt 3 ] || { echo "RATÉ : l'écran est figé"; exit 1; }
kill -CONT "$COPIE"; sleep 1
import -window root "$D/2-pose.png"
xdotool key --clearmodifiers ctrl+a; sleep 0.2; xdotool key --clearmodifiers ctrl+c; sleep 0.5
lu=$(timeout 5 xclip -selection clipboard -o 2>/dev/null)
echo "le texte : « $lu »"
[ "$lu" = "avant COLLE la suite" ] || { echo "RATÉ : l'ordre des gestes n'est pas gardé"; exit 1; }
echo "bon"
