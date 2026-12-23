#!/usr/bin/env bash
# **L'essai réel de « Garder ses photos » sans entrer dans le dossier, et de la photo changée ensuite** (fiche 512, 🐞 242), hors écran.
# Clic droit sur le dossier qu'on vient de poser ; Garder ; on y entre ; Ctrl+Z ; la photo rouge devient bleue sur le disque ; on revient dans
# le dossier : elle est bleue ; Garder encore, le dossier du disque part, le document rouvert la montre bleue. Les captures se regardent.
#
#   GLUCOSE_EXE=<binaire> bash outils/pilote/essai_garder_512.sh <dossier neuf>
set -u
D=$(realpath -m "$1"); EXE=$(realpath "${GLUCOSE_EXE:?}"); P=$(cd "$(dirname "$0")" && pwd)/piloter.sh
[ -e "$D" ] && { echo "$D existe déjà : un dossier neuf" >&2; exit 2; }
mkdir -p "$D/Vacances" "$D/Vide"; echo "# Rien à voir" > "$D/Vide/note.md"
photo() { python3 -I - "$1" "$2" "$3" "$4" <<'P'
import struct, sys, zlib
c, *rvb = sys.argv[1], *map(int, sys.argv[2:5])
bloc = lambda t, o: struct.pack(">I", len(o)) + t + o + struct.pack(">I", zlib.crc32(t + o))
open(c, "wb").write(b"\x89PNG\r\n\x1a\n" + bloc(b"IHDR", struct.pack(">IIBBBBB", 400, 300, 8, 2, 0, 0, 0)) + bloc(b"IDAT", zlib.compress((b"\0" + bytes(rvb) * 400) * 300)) + bloc(b"IEND", b""))
P
}
photo "$D/Vacances/a.png" 200 60 60; photo "$D/Vacances/b.png" 60 180 90
p() { PILOTE_ETAT="$D/etat" bash "$P" "$@"; }
trap 'p arreter' EXIT
demarrer() { p demarrer "$D/$1" "$D/sortie-$1" GLUCOSE_EXE="$EXE" DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > /dev/null 2>&1; sleep 6; p aller 100 700; sleep 0.5; }
palette() { p ctrlmaj p; sleep 0.8; p taper "$1"; sleep 0.7; p touche Return; sleep 1.5; }
chemin() { p ctrl a; p taper "$1"; sleep 0.4; p touche Return; sleep 2.5; }
demarrer un
p ctrl a; p touche Delete; sleep 0.8
p presse-fichiers "$D/Vide"; p aller 1400 300; sleep 0.4; p ctrl v; sleep 1.5
p droit 1500 400; sleep 0.8; p capture "$D/1-menu-vide.png" moitie; p touche Escape; sleep 0.4
p clic 1500 400; sleep 0.5; palette "garder ses photos"; p capture "$D/2-aucune-photo.png" moitie
p presse-fichiers "$D/Vacances"; p aller 700 500; sleep 0.4; p ctrl v; sleep 1.5
p droit 800 600; sleep 0.8; p capture "$D/3-menu.png" moitie; p touche Escape; sleep 0.4
p clic 800 600; sleep 0.5; palette "garder ses photos"; p capture "$D/4-garde.png" moitie
p double 800 600; sleep 2; p capture "$D/5-dedans.png" moitie
p ctrl z; sleep 1; photo "$D/Vacances/a.png" 60 90 220
p alt Left; sleep 1; p capture "$D/6-dehors.png" moitie
p double 800 600; sleep 2.5; p capture "$D/7-retouchee.png" moitie
palette "garder ses photos"; p capture "$D/8-regardee.png" moitie
p ctrl s; sleep 2.5; chemin "$D/Essai.glucose"
p arreter; sleep 2; ls -la "$D"/*.glucose; mv "$D/Vacances" "$D/parti"
demarrer deux
p ctrl o; sleep 2; p touche Return; sleep 2.5; chemin "$D/Essai.glucose"; sleep 1; p capture "$D/9-rouvert.png" moitie
