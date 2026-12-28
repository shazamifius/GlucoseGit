#!/usr/bin/env bash
# **Un nœud poussé qui n'a plus où revenir ne fige pas Glucose**, dans un vrai Glucose hors écran, à la main : on écrit dans un
# texte, la note du dessous s'écarte ; on pose dans la place laissée une carte et une grande membrane titrée ; on emporte le texte.
# La beta.38 s'y fige.
#
#   GLUCOSE_EXE=target/essai/glucose-desktop bash outils/pilote/essai_retour_379.sh <dossier neuf>
set -u
D=$(realpath -m "$1"); EXE=$(realpath "${GLUCOSE_EXE:?}"); P=$(cd "$(dirname "$0")" && pwd)/piloter.sh
[ -e "$D" ] && { echo "$D existe déjà" >&2; exit 2; }
mkdir -p "$D"
python3 -I - "$D" <<'P'
import json, sys
n = lambda i, t, x, y, w, h, **k: dict(id=i, type=t, x=x, y=y, width=w, height=h, **k)
json.dump({"nodes": [
    n("t", "text", 0, 0, 320, 50, text="Le texte où j'écris."),
    n("n", "text", 0, 80, 900, 50, text="Une note large, poussée par le texte."),
    n("c", "text", 1100, 0, 200, 120, text="Une carte."),
    n("g", "group", 1100, 300, 1500, 450, label="Groupe", color="5"),
], "edges": []}, open(sys.argv[1] + "/Gel.canvas", "w"))
P
p() { PILOTE_ETAT="$D/etat" bash "$P" "$@"; }
trap 'p arreter >/dev/null 2>&1' EXIT
p demarrer "$D/maison" "$D/sortie" GLUCOSE_EXE="$EXE" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > "$D/dem.txt" 2>&1; sleep 5
p ctrlmaj p; sleep 0.8; p taper "importer un document"; sleep 0.7; p touche Return; sleep 1.2; p ctrl a; p taper "$D/Gel.canvas"; sleep 0.4; p touche Return; sleep 2
p alt f; sleep 1; p clic 877 22; sleep 0.4; p aller 900 700; sleep 0.4; p molette 5; sleep 1
boites() { timeout 5 bash -c "PILOTE_ETAT='$D/etat' bash '$P' porte lire niveau=sommaire" | python3 -I -c '
import json,sys
for n in json.load(sys.stdin)["noeuds"]:
    b=n["boite"]; print(n["id"],n["sorte"],(n.get("debut") or n.get("titre") or "")[:12].replace(" ","_"),b["x"],b["y"],b["largeur"],b["hauteur"])'; }
boite() { boites | grep "$1" | head -1 | awk '{print $4,$5,$6,$7}'; }
ou() { p viser "$1" "$2" 0 0 nw; }          # un point du monde
tirer() { # <x0> <y0> <x1> <y1> du monde
  local a b; a=$(ou $1 $2); b=$(python3 -I "$(dirname "$P")/viser.py" "$D/sortie/sortie.txt" $3 $4 0 0 nw); sleep 0.4
  p presser; sleep 0.2; p glisser $a $b 500 60; sleep 0.8; p relacher; sleep 0.8; }
p porte lire > /dev/null 2>&1; sleep 1; p touche Tab; sleep 0.2; p touche Return; sleep 1   # Autoriser
echo "== départ"; boites; p capture "$D/1.png"
read x y l h < <(boite Le_texte)
a=$(ou $(awk "BEGIN{print $x+$l/2, $y+$h/2}")); p double $a; sleep 0.8; p ctrl End; for i in $(seq 36); do p touche Return; p taper "ligne"; done; sleep 0.5; p touche Escape; sleep 0.4; p touche Escape; sleep 0.8
echo "== écrit"; boites; p capture "$D/2.png"
read nx ny nl nh < <(boite Une_note)
read x y l h < <(boite Une_carte); tirer $(awk "BEGIN{print $x+$l/2,$y+$h/2,$nx+400+$l/2,-20+$h/2}")
read x y l h < <(boite membrane); tirer $(awk "BEGIN{print $x+40,$y-10,$nx+440,207-10}")
echo "== posées"; boites; p capture "$D/3.png"
read x y l h < <(boite Le_texte); tirer $(awk "BEGIN{print $x+$l/2,$y+40,$x+$l/2+100,$y+1240}")
sleep 2; p capture "$D/4.png"
[ -n "$(boite Une_note 2>/dev/null)" ] || { echo "GELÉ : la porte ne répond plus"; exit 1; }
echo "== emporté"; boites
[ "$(boite Le_texte | cut -d' ' -f2 | cut -d. -f1)" -gt 1000 ] || { echo "MANQUÉ : le texte n'est pas parti, l'essai ne dit rien"; exit 2; }
echo "TIENT : emporté, et Glucose répond"
