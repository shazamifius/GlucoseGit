#!/usr/bin/env bash
# **Deux longs fichiers `.md` posés au milieu d'un document**, dans un vrai Glucose hors écran (🐞 363) : une membrane, des
# notes, et le `README.md` et le `GUIDE.md` du dépôt collés sur elles, d'un coup. Une version d'avant les laisse tomber l'un sur l'autre,
# déroulés sur tout ce qui est dessous. Les captures se regardent ; `Ctrl+Z` doit rendre la première.
#
#   GLUCOSE_EXE=target/essai/glucose-desktop bash outils/pilote/essai_depot_363.sh <dossier neuf>
set -u
D=$(realpath -m "$1"); EXE=$(realpath "${GLUCOSE_EXE:?}"); ici=$(cd "$(dirname "$0")" && pwd); P=$ici/piloter.sh
[ -e "$D" ] && { echo "$D existe déjà : un dossier neuf" >&2; exit 2; }
mkdir -p "$D"; cp "$ici/../../README.md" "$ici/../../GUIDE.md" "$D/"
python3 -I - "$D" <<'P'
import json, sys
n = lambda i, t, x, y, w, h, **k: dict(id=i, type=t, x=x, y=y, width=w, height=h, **k)
json.dump({"nodes": [n("g", "group", 0, 0, 760, 330, label="Mes idées", color="5"), n("a", "text", 40, 40, 320, 50, text="Une note."),
    n("b", "text", 400, 40, 320, 50, text="Une autre."), n("h", "group", 900, 0, 760, 330, label="À lire", color="3"),
    n("c", "text", 940, 40, 320, 50, text="Un livre."), n("d", "text", 0, 420, 320, 50, text="Dehors."),
    n("e", "text", 900, 420, 320, 50, text="Dehors aussi.")], "edges": []}, open(sys.argv[1] + "/Scene.canvas", "w"))
P
p() { PILOTE_ETAT="$D/etat" bash "$P" "$@"; }
trap 'p arreter' EXIT
p demarrer "$D/maison" "$D/sortie" GLUCOSE_EXE="$EXE" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > /dev/null 2>&1
sleep 6; p aller 100 600; sleep 0.5
p ctrlmaj p; sleep 0.8; p taper "importer un document"; sleep 0.7; p touche Return; sleep 1.2; p ctrl a; p taper "$D/Scene.canvas"; sleep 0.4; p touche Return; sleep 2
p alt f; sleep 1.5; p capture "$D/1-avant.png" moitie
p presse-fichiers "$D/README.md" "$D/GUIDE.md"
p aller "${2:-960}" "${3:-560}"; sleep 0.4; p ctrl v; sleep 3; p capture "$D/2-pose.png" moitie
p alt f; sleep 1.5; p capture "$D/3-tout.png" moitie
p ctrl z; sleep 1; p alt f; sleep 1.5; p capture "$D/4-rendu.png" moitie
