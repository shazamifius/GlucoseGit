#!/usr/bin/env bash
# **La miniature d'un `.glucose` dans un vrai explorateur** (MINIATURE-1, fiche 518) : Nautilus, dans un
# sway sans écran, sa maison à part, avec le vrai fichier `glucose.thumbnailer` et le bac à sable de GNOME.
# Dit ce que GNOME a rangé dans son dossier de miniatures, et prend une capture.
#
#   bash outils/pilote/essai_miniature.sh <dossier de documents> <capture.png> [binaire]
#
# Le binaire va d'abord dans /nix/store : le bac à sable de GNOME n'y montre que le système et le fichier
# demandé, donc jamais un binaire du dépôt.
set -eu
racine=$(cd "$(dirname "$0")/../.." && pwd)
documents=$(realpath "$1") capture=$(realpath -m "$2")
binaire=$(realpath "${3:-$racine/target/debug/glucose-desktop}")
outil() { nix build --inputs-from "$racine" "nixpkgs#$1" --print-out-paths --no-link 2>/dev/null | head -1; }
maison=$(mktemp -d /tmp/gm.XXXX)
# Tout ce que l'essai a lancé, services de D-Bus compris : reconnus à leur dossier d'exécution, arrêtés par numéro.
les_siens() { for d in /proc/[0-9]*; do { tr '\0' '\n' < "$d/environ" | grep -qx "XDG_RUNTIME_DIR=$maison/run" && echo "${d#/proc/}"; } 2>/dev/null; done; }
finir() { for p in $(les_siens); do kill "$p" 2>/dev/null || true; done; sleep 0.5; [ -z "${GARDER:-}" ] && rm -rf "$maison" || echo "$maison"; }
trap finir EXIT

mkdir -p "$maison"/{run,data/thumbnailers,data/mime/packages,cache,config,pose}
chmod 700 "$maison/run"
nix shell --inputs-from "$racine" nixpkgs#binutils -c strip -o "$maison/pose/glucose" "$binaire" 2>/dev/null
pose=$(nix-store --add "$maison/pose")
sed "s#=glucose#=$pose/glucose#" "$racine/outils/paquets/glucose.thumbnailer" > "$maison/data/thumbnailers/glucose.thumbnailer"
cp "$racine/outils/paquets/glucose-mime.xml" "$maison/data/mime/packages/glucose.xml"
"$(outil shared-mime-info)/bin/update-mime-database" "$maison/data/mime" > /dev/null 2>&1

ici=(env -u WAYLAND_DISPLAY -u DISPLAY -u SWAYSOCK -u NIRI_SOCKET HOME="$maison" XDG_RUNTIME_DIR="$maison/run" XDG_DATA_HOME="$maison/data"
  XDG_CACHE_HOME="$maison/cache" XDG_CONFIG_HOME="$maison/config" GSETTINGS_BACKEND=memory)
printf 'output HEADLESS-1 resolution 1280x800\ndefault_border none\n' > "$maison/sway.conf"
"${ici[@]}" WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 \
  "$(outil sway)/bin/sway" -c "$maison/sway.conf" > "$maison/sway.txt" 2>&1 & sway=$!
for _ in $(seq 50); do [ -S "$maison/run/wayland-1" ] && break; sleep 0.1; done
"${ici[@]}" WAYLAND_DISPLAY=wayland-1 "$(outil dbus^out)/bin/dbus-run-session" --config-file="$(outil dbus^out)/share/dbus-1/session.conf" \
  -- nautilus --new-window "$documents" > "$maison/nautilus.txt" 2>&1 & nautilus=$!

voulues=$(find "$documents" -maxdepth 1 -name '*.glucose' | wc -l)
rangees() { find "$maison/cache/thumbnails" -name '*.png' 2>/dev/null; }
for _ in $(seq 24); do [ "$(rangees | wc -l)" -ge "$voulues" ] && break; sleep 0.5; done
sleep 1
"${ici[@]}" WAYLAND_DISPLAY=wayland-1 "$(outil grim)/bin/grim" "$capture"
echo "$voulues document(s) ; $(rangees | grep -vc /fail/) miniature(s), $(rangees | grep -c /fail/ || true) échec(s) que GNOME a retenu(s)"
