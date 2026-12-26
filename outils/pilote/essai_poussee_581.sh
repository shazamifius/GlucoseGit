#!/usr/bin/env bash
# **Ce qu'un texte a écarté revient quand on l'emporte**, dans un vrai Glucose hors écran : on écrit dans un texte, ses voisins
# s'écartent et sa membrane grandit ; on ferme, on rouvre, on tire le texte ailleurs, tout reprend sa place ; `Ctrl+Z` défait
# les deux d'un coup. Les captures se regardent.
#
#   GLUCOSE_EXE=target/essai/glucose-desktop bash outils/pilote/essai_poussee_581.sh <dossier neuf>
set -u
D=$(realpath -m "$1"); EXE=$(realpath "${GLUCOSE_EXE:?}"); P=$(cd "$(dirname "$0")" && pwd)/piloter.sh
[ -e "$D" ] && { echo "$D existe déjà : un dossier neuf" >&2; exit 2; }
mkdir -p "$D"
python3 -I - "$D" <<'P'
import json, sys
n = lambda i, t, x, y, w, h, **k: dict(id=i, type=t, x=x, y=y, width=w, height=h, **k)
json.dump({"nodes": [
    n("g", "group", 0, 0, 760, 330, label="Mes idées", color="5"),
    n("t", "text", 40, 40, 320, 50, text="Le texte où j'écris."),
    n("a", "text", 40, 110, 320, 50, text="Première note dessous."),
    n("b", "text", 40, 180, 320, 50, text="Deuxième note."),
    n("c", "text", 400, 40, 320, 50, text="À côté, rien ne bouge."),
    n("d", "text", 0, 370, 320, 50, text="Sous la membrane."),
    n("e", "text", 360, 370, 320, 50, text="Sous la membrane aussi."),
], "edges": []}, open(sys.argv[1] + "/Idees.canvas", "w"))
P
p() { PILOTE_ETAT="$D/etat" bash "$P" "$@"; }
trap 'p arreter' EXIT
ouvrir() { p demarrer "$D/maison" "$1" GLUCOSE_EXE="$EXE" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > /dev/null 2>&1; sleep 6; p aller 100 600; sleep 0.5; }
ouvrir "$D/sortie"
p ctrlmaj p; sleep 0.8; p taper "importer un document"; sleep 0.7; p touche Return; sleep 1.2; p ctrl a; p taper "$D/Idees.canvas"; sleep 0.4; p touche Return; sleep 2
p alt f; sleep 1.5; p capture "$D/1-avant.png" moitie
[ $# -ge 3 ] || { echo "la place du texte se lit sur 1-avant.png : relancer avec <dossier neuf> <x> <y>"; exit 0; }
X=$2; Y=$3
p double "$X" "$Y"; sleep 0.8; p touche End
for i in 1 2 3 4 5 6; do p touche Return; p taper "encore une ligne"; done; sleep 0.6
p touche Escape; sleep 0.6; p touche Escape; sleep 0.4; p capture "$D/2-ecrit.png" moitie
p arreter; sleep 1; ouvrir "$D/sortie-2"; p alt f; sleep 1.5; p capture "$D/3-rouvert.png" moitie
[ $# -ge 5 ] || { echo "la place du texte se lit sur 3-rouvert.png : relancer avec <dossier neuf> <x> <y> <x rouvert> <y rouvert>"; exit 0; }
p aller "$4" "$5"; sleep 0.3; p presser; sleep 0.2; p glisser "$4" "$5" $(($4 + 640)) $(($5 + 160)) 500 60; sleep 0.8; p relacher; sleep 1.2; p capture "$D/4-emporte.png" moitie
p ctrl z; sleep 1.2; p capture "$D/5-defait.png" moitie
