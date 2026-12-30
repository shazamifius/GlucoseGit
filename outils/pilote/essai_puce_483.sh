#!/usr/bin/env bash
# **Une puce où Vulkan fige l'appareil** (🐞 483), jouée : `GLUCOSE_PUCE` dit son nom. Glucose doit s'ouvrir par OpenGL, ou par le
# processeur si OpenGL ne s'ouvre pas ; Vulkan seulement une fois demandé, dans « Réglages », sous la phrase qui dit le risque. Un
# essai de Vulkan s'oublie à la relance. Une autre puce garde Vulkan. L'image d'OpenGL se compare à celle de Vulkan.
#
#   GLUCOSE_EXE=<binaire> bash outils/pilote/essai_puce_483.sh <dossier neuf>
#
# Les deux moteurs sont ceux de Mesa, calculés par le processeur (voir `essai_moteur_366.sh`).
set -u
M=/run/opengl-driver/share
MESA=(GLUCOSE_CARTE=rapide LIBGL_ALWAYS_SOFTWARE=1 __EGL_VENDOR_LIBRARY_FILENAMES=$M/glvnd/egl_vendor.d/50_mesa.json
  VK_DRIVER_FILES=$M/vulkan/icd.d/lvp_icd.x86_64.json)
D=$1; P=$(cd "$(dirname "$0")" && pwd)/piloter.sh; RATES=0; BXM="GLUCOSE_PUCE=PowerVR B-Series BXM-8-256"
[ -e "$D" ] && { echo "$D existe déjà : donner un dossier neuf" >&2; exit 2; }
mkdir -p "$D"
G() { PILOTE_ETAT=/tmp/glucose-pilote-483 bash "$P" "$@"; }
palette() { G ctrlmaj p; sleep 1; G taper "$1"; sleep 0.8; G touche Return; sleep 1.5; }
# La dernière présentation que la sortie nomme : chaque carte essayée se dit, puis le processeur s'il n'en reste aucune.
moteur() { grep -hE '^\[Glucose\] (carte : |.*présentation par le processeur)' "$D/$1/sortie.txt" | tail -1 | grep -oE 'Vulkan|Gl\b|processeur$' | tail -1 | grep . || echo aucun; }
dire() { if [ "$2" = "$3" ]; then echo "OUI  $1 : $2"; else echo "NON  $1 : $2, attendu $3"; RATES=$((RATES + 1)); fi; }
bouton() { for _ in $(seq "$1"); do G touche Up; sleep 0.3; done; G touche Return; sleep 4; }
fermer() { G touche Escape; sleep 0.5; G aller 20 1000; sleep 2; }
lancer() { G demarrer "$D/maison" "$D/$1" DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part "${MESA[@]}" "${@:2}"; sleep 6; }
trap 'G arreter' EXIT
lancer 1-cxt "GLUCOSE_PUCE=PowerVR C-Series CXT-48-1536"
python3 -I - "$D" <<'P'
import json, sys
n = lambda i, t, x, y, w, h, **k: dict(id=i, type=t, x=x, y=y, width=w, height=h, **k)
json.dump({"nodes": [n("g", "group", 0, 0, 760, 330, label="Mes idées", color="5"), n("a", "text", 40, 40, 320, 50, text="**Une** note, $x^2$."),
    n("b", "text", 400, 200, 320, 50, text="Une autre.", color="1"), n("d", "text", 0, 420, 320, 50, text="Dehors.")],
    "edges": [dict(id="ab", fromNode="a", toNode="b", label="mène à"), dict(id="ad", fromNode="a", toNode="d")]}, open(sys.argv[1] + "/Scene.canvas", "w"))
P
palette "Importer un document"; G ctrl a; G taper "$D/Scene.canvas"; sleep 0.4; G touche Return; sleep 2
palette "Tout cadrer"; fermer; G capture "$D/vulkan.png"; dire "une bonne série" "$(moteur 1-cxt)" Vulkan; G arreter; sleep 2
lancer 2-bxm "$BXM"; palette "Tout cadrer"; fermer; G capture "$D/opengl.png"; dire "la BXM" "$(moteur 2-bxm)" Gl
grep -h "peut figer l'appareil" "$D/2-bxm/sortie.txt" | head -1 || { echo "NON  le refus ne se dit pas"; RATES=$((RATES + 1)); }
palette "Réglages"; G capture "$D/reglages.png"; bouton 2; dire "Vulkan demandé" "$(moteur 2-bxm)" Vulkan; G capture "$D/reglages-essai.png"
fermer; G arreter; sleep 2
lancer 3-relance "$BXM"; dire "relancé sans l'avoir gardé" "$(moteur 3-relance)" Gl; G arreter; sleep 2
lancer 4-sans-opengl "$BXM" __EGL_VENDOR_LIBRARY_FILENAMES=/nulle-part; dire "sans OpenGL" "$(moteur 4-sans-opengl)" processeur
palette "Tout cadrer"; fermer; G capture "$D/processeur.png"; palette "Réglages"; G capture "$D/reglages-processeur.png"; G arreter; sleep 1
python3 -I "$(dirname "$0")/comparer_captures.py" "$D/vulkan.png" "$D/opengl.png" || RATES=$((RATES + 1))
exit "$RATES"
