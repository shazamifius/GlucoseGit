#!/usr/bin/env bash
# **L'essai réel de « Est-ce le même sujet ? »** (fiche 504) : deux canevas qui portent les mêmes noms de domaines, importés l'un après
# l'autre dans un vrai Glucose hors écran ; puis « choisir tout ce qui est relié », et un dossier de photos gardé. Les captures se regardent.
#
#   GLUCOSE_EXE=target/debug/glucose-desktop bash outils/pilote/essai_sujets_504.sh <dossier neuf>
set -u
D=$(realpath -m "$1"); EXE=$(realpath "${GLUCOSE_EXE:?}"); P=$(cd "$(dirname "$0")" && pwd)/piloter.sh
[ -e "$D" ] && { echo "$D existe déjà : un dossier neuf" >&2; exit 2; }
mkdir -p "$D"
python3 -I - "$D" <<'P'
import json, sys
d = sys.argv[1]
def canevas(nom, textes):
    n = [dict(id=f"n{i}", type="text", text=t, x=i % 3 * 420, y=i // 3 * 260, width=340, height=120,
              **({"glucose": {"domaines": [{"nom": dom, "poids": 1}]}} if dom else {})) for i, (t, dom) in enumerate(textes)]
    e = [dict(id=f"f{i}", fromNode=f"n{i}", toNode=f"n{i + 1}") for i in range(3)]
    doms = [{"nom": x, "couleur": "#53dfdd"} for x in sorted({dom for _, dom in textes if dom})]
    json.dump({"nodes": n, "edges": e, "glucose": {"domaines": doms}}, open(f"{d}/{nom}.canvas", "w"))
canevas("Cours", [("L'eau bout à cent degrés. Suite.", "Eau"), ("Python est un langage de programmation.", "Python"), ("La mer", None), ("Le sel", None), ("Seul", None)])
canevas("Zoo", [("L'eau du bassin se change chaque jour.", "Eau"), ("Le python est un serpent constricteur.", "Python"), ("Le lion", None), ("La savane", None)])
P
p() { PILOTE_ETAT="$D/etat" bash "$P" "$@"; }
trap 'p arreter' EXIT
p demarrer "$D/maison" "$D/sortie" GLUCOSE_EXE="$EXE" DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > /dev/null 2>&1
sleep 7; p aller 100 600; sleep 0.5
palette() { p ctrlmaj p; sleep 0.8; p taper "$1"; sleep 0.7; p touche Return; sleep 1.2; }
importer() { palette "importer un document"; p ctrl a; p taper "$1"; sleep 0.4; p touche Return; sleep 2; }
importer "$D/Cours.canvas"; p capture "$D/1-cours.png" moitie
importer "$D/Zoo.canvas"; p capture "$D/2-question.png" moitie
p touche Tab; p touche Return; sleep 1; p capture "$D/3-preciser.png" moitie
p taper " serpent"; sleep 0.4; p touche Return; sleep 2; p capture "$D/4-importe.png" moitie
p touche Escape; p ctrl a; sleep 0.3; palette "tout ce qui est relie"; p capture "$D/5-relie.png" moitie
