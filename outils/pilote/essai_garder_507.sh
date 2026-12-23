#!/usr/bin/env bash
# **L'essai réel de « Choisir tout ce qui est relié » et de « Garder ses photos dans le document »** (fiches 504 et 507), hors écran. Le relié part
# d'UN nœud ; le dossier de photos se garde, se rend en un Ctrl+Z, se refait ; puis le dossier du disque s'efface et le document se rouvre ailleurs.
# Les captures se regardent.
#
#   GLUCOSE_EXE=target/debug/glucose-desktop bash outils/pilote/essai_garder_507.sh <dossier neuf>
set -u
D=$(realpath -m "$1"); EXE=$(realpath "${GLUCOSE_EXE:?}"); P=$(cd "$(dirname "$0")" && pwd)/piloter.sh
[ -e "$D" ] && { echo "$D existe déjà : un dossier neuf" >&2; exit 2; }
mkdir -p "$D/Vacances/Plage"
python3 -I - "$D" <<'P'
import json, struct, sys, zlib
d = sys.argv[1]
textes = ["L'eau", "Le python", "La mer", "Le sel", "Seul"]
n = [dict(id=f"n{i}", type="text", text=t, x=i % 3 * 420, y=i // 3 * 260, width=340, height=120) for i, t in enumerate(textes)]
e = [dict(id=f"f{i}", fromNode=f"n{i}", toNode=f"n{i + 1}", fromSide="right", toSide="left") for i in range(3)]
json.dump({"nodes": n, "edges": e}, open(f"{d}/Cours.canvas", "w"))
def photo(chemin, rvb):
    bloc = lambda t, o: struct.pack(">I", len(o)) + t + o + struct.pack(">I", zlib.crc32(t + o))
    lignes = (b"\0" + bytes(rvb) * 400) * 300
    open(chemin, "wb").write(b"\x89PNG\r\n\x1a\n" + bloc(b"IHDR", struct.pack(">IIBBBBB", 400, 300, 8, 2, 0, 0, 0)) + bloc(b"IDAT", zlib.compress(lignes)) + bloc(b"IEND", b""))
photo(f"{d}/Vacances/rouge.png", (200, 60, 60)); photo(f"{d}/Vacances/verte.png", (60, 180, 90)); photo(f"{d}/Vacances/Plage/bleue.png", (60, 90, 200))
P
p() { PILOTE_ETAT="$D/etat" bash "$P" "$@"; }
trap 'p arreter' EXIT
demarrer() { p demarrer "$D/$1" "$D/sortie-$1" GLUCOSE_EXE="$EXE" DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > /dev/null 2>&1; sleep 7; p aller 100 700; sleep 0.5; }
palette() { p ctrlmaj p; sleep 0.8; p taper "$1"; sleep 0.7; p touche Return; sleep 1.5; }
chemin() { p ctrl a; p taper "$1"; sleep 0.4; p touche Return; sleep 2.5; }
demarrer un
palette "importer un document"; chemin "$D/Cours.canvas"
p clic 360 440; sleep 0.8; p capture "$D/1-un-seul.png" moitie
palette "tout ce qui est relie"; p capture "$D/2-relie.png" moitie
p touche Escape; p touche Escape
# Le dossier se colle dans un coin vide. Un miroir se lit quand on y entre : la commande ne s'offre qu'après.
p presse-fichiers "$D/Vacances"; p aller 1400 640; sleep 0.5; p ctrl v; sleep 3
p double 1540 780; sleep 3; p capture "$D/3-dedans.png" moitie
palette "garder ses photos"; p capture "$D/4-garde.png" moitie
# Un seul Ctrl+Z le rend au disque : la palette offre donc encore la commande, qu'on relance.
p ctrl z; sleep 1.2; p ctrlmaj p; sleep 0.8; p taper "garder ses photos"; sleep 0.7; p capture "$D/5-rendu.png" moitie
p touche Return; sleep 1.5; p ctrlmaj p; sleep 0.8; p taper "garder ses photos"; sleep 0.7; p capture "$D/6-refait.png" moitie; p touche Escape; sleep 0.5
p ctrl s; sleep 3; chemin "$D/Essai.glucose"; p capture "$D/7-enregistre.png" moitie
p arreter; sleep 2; ls -la "$D"/*.glucose
mv "$D/Vacances" "$D/parti"
demarrer deux
# « Ouvrir un document » d'abord, puis « Parcourir ce PC… », sa seule réponse ici.
p ctrl o; sleep 2; p touche Return; sleep 3; chemin "$D/Essai.glucose"; sleep 1; p capture "$D/8-rouvert.png" moitie
