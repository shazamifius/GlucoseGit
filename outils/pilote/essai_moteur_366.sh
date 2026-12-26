#!/usr/bin/env bash
# **L'essai du 🐞 366** : le vrai Glucose hors écran, qu'on fait dessiner par OpenGL depuis « Réglages », puis revenir. Un essai
# s'oublie à la relance, « Garder » le retient ; un pilote qui ferme Glucose à l'ouverture n'emporte rien de ce qui se tape, et la
# relance d'après revient à Vulkan. Le moteur se lit dans sa sortie (« [Glucose] carte : … »), l'image à l'œil et au pixel.
#
#   GLUCOSE_EXE=<binaire> PHOTO=<une photo> FILM=<une vidéo> bash outils/pilote/essai_moteur_366.sh <dossier neuf>
#
# Les deux moteurs y sont ceux de Mesa, calculés par le processeur : `wgpu` ne présente rien par OpenGL avec le pilote de NVIDIA
# sous Linux (aucune de ses configurations EGL n'est « NATIVE_RENDERABLE », il l'exige).
set -u
M=/run/opengl-driver/share
MESA=(GLUCOSE_CARTE=rapide LIBGL_ALWAYS_SOFTWARE=1 __EGL_VENDOR_LIBRARY_FILENAMES=$M/glvnd/egl_vendor.d/50_mesa.json
  VK_DRIVER_FILES=$M/vulkan/icd.d/lvp_icd.x86_64.json)
D=$1; P=$(cd "$(dirname "$0")" && pwd)/piloter.sh; RATES=0
[ -e "$D" ] && { echo "$D existe déjà : donner un dossier neuf" >&2; exit 2; }
mkdir -p "$D"; PHOTO=$(realpath "${PHOTO:?}"); FILM=$(realpath "${FILM:?}")
G() { PILOTE_ETAT=/tmp/glucose-pilote-366 bash "$P" "$@"; }
palette() { G ctrlmaj p; sleep 1; G taper "$1"; sleep 0.8; G touche Return; sleep 1.5; }
moteur() { grep -h '^\[Glucose\] carte : ' "$D/$1/sortie.txt" | tail -1 | grep -oE 'Vulkan|Gl\b' || echo aucun; }
dire() { if [ "$2" = "$3" ]; then echo "OUI  $1 : $2"; else echo "NON  $1 : $2, attendu $3"; RATES=$((RATES + 1)); fi; }
# Le bouton du retour, ou celui de l'essai, est l'avant-dernier, « Fermer » le dernier : tant de pas en arrière.
bouton() { for _ in $(seq "$1"); do G touche Up; sleep 0.3; done; G touche Return; sleep 4; }
changer() { palette "Réglages"; G capture "$D/$1.png"; bouton 2; }
fermer() { G touche Escape; sleep 0.5; G aller 20 1000; sleep 2; }
lancer() { G demarrer "$D/maison" "$D/$1" DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part "${MESA[@]}" "${@:2}"; sleep 6; }
trap 'G arreter' EXIT
lancer sortie-1
# Ce que chaque dessin de la carte sait faire : des membranes, des textes et leurs lueurs, des flèches, une photo, une vidéo.
python3 -I - "$D" <<'P'
import json, sys
n = lambda i, t, x, y, w, h, **k: dict(id=i, type=t, x=x, y=y, width=w, height=h, **k)
f = lambda a, b, **k: dict(id=a + b, fromNode=a, toNode=b, **k)
json.dump({"nodes": [n("g", "group", 0, 0, 760, 330, label="Mes idées", color="5"), n("a", "text", 40, 40, 320, 50, text="**Une** note, $x^2$."),
    n("b", "text", 400, 200, 320, 50, text="Une autre.", color="1"), n("h", "group", 900, 0, 760, 330, label="À lire", color="3"),
    n("c", "text", 940, 40, 320, 50, text="Un livre.", color="4"), n("d", "text", 0, 420, 320, 50, text="Dehors.")],
    "edges": [f("a", "b", label="mène à"), f("b", "c", color="2"), f("d", "c"), f("a", "d")]}, open(sys.argv[1] + "/Scene.canvas", "w"))
P
palette "Importer un document"; G ctrl a; G taper "$D/Scene.canvas"; sleep 0.4; G touche Return; sleep 2
G presse-fichiers "$PHOTO" "$FILM"; G aller 700 800; sleep 0.4; G ctrl v; sleep 4; G touche Return; sleep 3; G touche Escape; sleep 0.5   # la vidéo, « Dans le document »
palette "Tout cadrer"; G aller 20 1000; sleep 2; G capture "$D/1-avant.png"
dire "au départ" "$(moteur sortie-1)" Vulkan
changer 2-reglages; dire "à l'essai" "$(moteur sortie-1)" Gl
G capture "$D/3-a-l-essai.png"; fermer; G capture "$D/4-opengl.png"
changer 5-retour; dire "revenu" "$(moteur sortie-1)" Vulkan; fermer; G capture "$D/6-revenu.png"
changer 7-encore; dire "à l'essai de nouveau" "$(moteur sortie-1)" Gl; fermer; G arreter; sleep 2
lancer sortie-2; dire "relancé sans l'avoir gardé" "$(moteur sortie-2)" Vulkan
changer 8-essai; dire "encore à l'essai" "$(moteur sortie-2)" Gl
bouton 3; G capture "$D/9-garde.png"; fermer; G arreter; sleep 2
lancer sortie-3; dire "gardé, relancé" "$(moteur sortie-3)" Gl; G capture "$D/10-garde.png"
changer 11-retour; dire "revenu après l'avoir gardé" "$(moteur sortie-3)" Vulkan; fermer; G arreter; sleep 2
# Le pilote d'OpenGL ferme Glucose à l'ouverture, une phrase à moitié tapée.
lancer sortie-4 GLUCOSE_TOMBER=gl; G touche t; sleep 0.4; G clic 900 850; sleep 0.8; G taper "Phrase pas finie"; sleep 0.6
palette "Réglages"; bouton 2; G capture "$D/12-tombe.png"; G arreter; sleep 2
lancer sortie-5; dire "après la chute" "$(moteur sortie-5)" Vulkan; G capture "$D/13-apres-la-chute.png"
grep -h "n'a montré aucune image" "$D/sortie-5/sortie.txt" || { echo "NON  la chute ne se dit pas"; RATES=$((RATES + 1)); }
exit "$RATES"
