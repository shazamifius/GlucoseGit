#!/usr/bin/env bash
# **Coller des nœuds d'un autre document qui porte un domaine du même nom** : copier dans un document, en ouvrir un neuf qui a son
# propre domaine « Eau », coller. La question se lit ; « le même sujet » colle. Puis un canevas entre par le bouton d'import, avec la
# teinte de ses tuiles. Les captures se regardent ; le zoom est celui que la dernière ligne dit.
#
#   GLUCOSE_EXE=target/debug/glucose-desktop bash outils/pilote/essai_collage_506.sh <dossier neuf>
set -u
D=$(realpath -m "$1"); EXE=$(realpath "${GLUCOSE_EXE:?}"); P=$(cd "$(dirname "$0")" && pwd)/piloter.sh
[ -e "$D" ] && { echo "$D existe déjà : un dossier neuf" >&2; exit 2; }
mkdir -p "$D"
python3 -I - "$D" <<'P'
import json, sys
for nom, texte in [("Cours", "L'eau bout à cent degrés. Suite."), ("Zoo", "L'eau du bassin se change chaque jour.")]:
    n = [dict(id="a", type="text", text=texte, x=0, y=0, width=340, height=120, glucose={"domaines": [{"nom": "Eau", "poids": 1}]}),
         dict(id="b", type="text", text="Un voisin", x=420, y=0, width=340, height=120)]
    json.dump({"nodes": n, "edges": [dict(id="f", fromNode="a", toNode="b")], "glucose": {"domaines": [{"nom": "Eau", "couleur": "#53dfdd"}]}},
              open(f"{sys.argv[1]}/{nom}.canvas", "w"))
P
p() { PILOTE_ETAT="$D/etat" bash "$P" "$@"; }
trap 'p arreter' EXIT
p demarrer "$D/maison" "$D/sortie" GLUCOSE_EXE="$EXE" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > /dev/null 2>&1
sleep 5; p aller 100 600; sleep 0.5
palette() { p ctrlmaj p; sleep 0.8; p taper "$1"; sleep 0.7; p touche Return; sleep 1.2; }
importer() { palette "importer un document"; p ctrl a; p taper "$1"; sleep 0.4; p touche Return; sleep 2; }
importer "$D/Cours.canvas"; p ctrl a; sleep 0.3; p ctrl c; sleep 1; p capture "$D/1-copie.png" moitie
palette "nouveau document"; p capture "$D/2-quitter.png" moitie; p touche Tab; p touche Return; sleep 2
importer "$D/Zoo.canvas"; p capture "$D/3-neuf.png" moitie
p aller 900 800; p ctrl v; sleep 1.5; p capture "$D/4-question.png" moitie
p touche Return; sleep 1.5; p capture "$D/5-colle.png" moitie
grep -a 'frame #' "$D/sortie/sortie.txt" | tail -1 | grep -oaE 'vue_echelle_ppm=[0-9]+'
