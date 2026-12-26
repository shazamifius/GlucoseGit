#!/usr/bin/env bash
# **Un détourage se pose sans qu'on touche la souris** (fiche 121) : une image collée, « Retirer le fond uni » ou « Détourer »
# lancé au clavier, puis plus rien. « 2-immobile.png » doit déjà montrer l'image détourée, comme « 3-bouge.png », prise après
# un mouvement de la souris. Il compte aussi les pixels du fond qui restent. Une demi-minute.
#
#   GLUCOSE_EXE=<binaire> [QUOI="détourer"] [ATTENTE=6] bash outils/pilote/essai_detourage_immobile.sh <dossier neuf>
set -u
D=$(realpath -m "$1"); EXE=$(realpath "${GLUCOSE_EXE:?}"); ici=$(cd "$(dirname "$0")" && pwd); P=$ici/piloter.sh
[ -e "$D" ] && { echo "$D existe déjà : un dossier neuf" >&2; exit 2; }
mkdir -p "$D"
# Un disque bleu sur un fond vert vif, écrit sans bibliothèque.
python3 -I - "$D/image.png" <<'P'
import struct, sys, zlib
l, h = 900, 600
lignes = b"".join(b"\0" + b"".join(b"\x20\x40\xf0" if (x - 450) ** 2 + (y - 300) ** 2 < 200 ** 2 else b"\x10\xe0\x30" for x in range(l)) for y in range(h))
m = lambda t, d: struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))
open(sys.argv[1], "wb").write(b"\x89PNG\r\n\x1a\n" + m(b"IHDR", struct.pack(">IIBBBBB", l, h, 8, 2, 0, 0, 0)) + m(b"IDAT", zlib.compress(lignes)) + m(b"IEND", b""))
P
p() { PILOTE_ETAT="$D/etat" bash "$P" "$@"; }
trap 'p arreter' EXIT
p demarrer "$D/maison" "$D/sortie" GLUCOSE_EXE="$EXE" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > /dev/null 2>&1
sleep 5; p presse-image "$D/image.png"; p aller 960 640; sleep 0.4; p ctrl v; sleep 2; p capture "$D/1-avant.png"
p ctrlmaj p; sleep 0.8; p taper "${QUOI:-retirer le fond uni}"; sleep 0.8; p touche Return
sleep "${ATTENTE:-6}"; p capture "$D/2-immobile.png"
p aller 300 900; sleep 1.5; p capture "$D/3-bouge.png"
for f in 1-avant 2-immobile 3-bouge; do echo "$f : $(nix run nixpkgs#imagemagick -- "$D/$f.png" -fuzz 20% -fill black +opaque 'rgb(16,224,48)' -fill white -opaque 'rgb(16,224,48)' -format '%[fx:round(mean*w*h)]' info:) pixels du fond"; done
