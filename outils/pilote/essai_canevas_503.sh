#!/usr/bin/env bash
# **L'essai réel de l'import d'un canevas d'Obsidian** (fiche 503) : un coffre fabriqué, importé par la palette dans un vrai
# Glucose hors écran, puis un canevas de 20 000 nœuds. Les captures se regardent ; la trace dit la plus longue image.
#
#   GLUCOSE_EXE=target/debug/glucose-desktop bash outils/pilote/essai_canevas_503.sh <dossier neuf>
set -u
D=$(realpath -m "$1"); EXE=$(realpath "${GLUCOSE_EXE:?}"); P=$(cd "$(dirname "$0")" && pwd)/piloter.sh
[ -e "$D" ] && { echo "$D existe déjà : un dossier neuf" >&2; exit 2; }
mkdir -p "$D/Coffre/.obsidian" "$D/Coffre/eau" "$D/Coffre/tableaux"; echo SECRET > "$D/secret.md"
printf '# Le cycle\n\nL’eau s’évapore, se condense, retombe : $H_2O$ ne se perd pas.\n' > "$D/Coffre/eau/cycle.md"
echo faux > "$D/Coffre/eau/rapport.pdf"
python3 -I - "$D" <<'P'
import json, struct, sys, zlib
d = sys.argv[1]; l, h = 320, 200
brut = b"".join(b"\0" + bytes(c for x in range(l) for c in (20, 90 + y // 2, 120 + x // 3)) for y in range(h))
m = lambda t, o: struct.pack(">I", len(o)) + t + o + struct.pack(">I", zlib.crc32(t + o))
open(d + "/Coffre/eau/mer.png", "wb").write(b"\x89PNG\r\n\x1a\n" + m(b"IHDR", struct.pack(">IIBBBBB", l, h, 8, 2, 0, 0, 0)) + m(b"IDAT", zlib.compress(brut)) + m(b"IEND", b""))
n = lambda i, t, x, y, w, hh, **k: dict(id=i, type=t, x=x, y=y, width=w, height=hh, **k)
e = lambda i, a, b, **k: dict(id=i, fromNode=a, toNode=b, fromSide="right", toSide="left", **k)
json.dump({"nodes": [
    n("g", "group", -40, -60, 1300, 620, label="L'eau", color="5"),
    n("t", "text", 0, 0, 320, 120, text="## Question\n\nD'où vient la **pluie** ?", color="1"),
    n("c", "file", 440, 0, 340, 200, file="eau/cycle.md"),
    n("m", "file", 880, 0, 320, 200, file="eau/mer.png"),
    n("r", "file", 440, 300, 300, 160, file="eau/rapport.pdf"),
    n("s", "file", 0, 300, 300, 100, file="../secret.md"),
    n("l", "link", 1400, 0, 320, 100, url="https://fr.wikipedia.org/wiki/Cycle_de_l'eau"),
], "edges": [e("a", "t", "c", label="répond"), e("b", "c", "m", fromEnd="arrow"), e("k", "m", "l", color="6")]}, open(d + "/Coffre/tableaux/Eau.canvas", "w"))
k = 20_000
json.dump({"nodes": [n(f"n{i}", "text", i % 200 * 300, i // 200 * 200, 250, 60, text=f"note {i}") for i in range(k)],
           "edges": [dict(id=f"f{i}", fromNode=f"n{i}", toNode=f"n{i + 1}") for i in range(0, k - 1, 4)]}, open(d + "/Gros.canvas", "w"))
P
p() { PILOTE_ETAT="$D/etat" bash "$P" "$@"; }
trap 'p arreter' EXIT
p demarrer "$D/maison" "$D/sortie" GLUCOSE_EXE="$EXE" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > /dev/null 2>&1
sleep 7; p aller 100 600; sleep 0.5
importer() { p ctrlmaj p; sleep 0.8; p taper "importer un document"; sleep 0.7; p touche Return; sleep 1.2; p ctrl a; p taper "$1"; sleep 0.4; p touche Return; sleep 1.5; }
importer "$D/Coffre/tableaux/Eau.canvas"; p capture "$D/1-question.png" moitie
p touche Return; sleep 2; p capture "$D/2-importe.png" moitie; p alt f; sleep 1.5; p capture "$D/3-cadre.png" moitie
importer "$D/Gros.canvas"; sleep 3; p capture "$D/4-gros.png" moitie
grep -c -a SECRET "$D"/maison/state/glucose/brouillons/*.glucose
