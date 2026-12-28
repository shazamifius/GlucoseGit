#!/usr/bin/env bash
# **Relié à la main, le texte du bord entre dans sa membrane** (🐞 359), au vrai Glucose sans écran : une membrane, un texte
# dedans, un autre à cheval sur son bord, un voisin plus loin. La flèche se tire à la souris, puis un seul Ctrl+Z.
#   bash outils/pilote/essai_fleche_359.sh <binaire> <dossier des captures>
set -u
exe=$(realpath "$1"); S=$(realpath -m "$2"); mkdir -p "$S"; P=$(cd "$(dirname "$0")" && pwd)/piloter.sh
faux=0; juge() { if [ "$1" = "$2" ]; then echo "OUI  $3"; else echo "NON  $3 : « $1 », voulu « $2 »"; faux=1; fi; }
G() { bash "$P" "$@"; }
D=$(mktemp -d /tmp/gp.f359.XXXX); export PILOTE_ETAT=$D/etat; trap 'G arreter >/dev/null 2>&1; rm -rf "$D"' EXIT
G demarrer "$D/maison" "$D/sortie" GLUCOSE_EXE="$exe" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > /dev/null 2>&1
for _ in $(seq 40); do [ "$(grep -ac 'frame #' "$D/sortie/sortie.txt" 2>/dev/null)" -gt 3 ] && break; sleep 0.25; done; sleep 1
(G porte lire niveau=plan > /dev/null 2>&1 &); sleep 1; G touche Tab; sleep 0.2; G touche Return; sleep 0.5   # l'accord que l'écran demande
G porte poser-membrane id=m titre=Projet x=2000 y=2000 largeur=600 hauteur=400 > "$D/pose" 2>&1 || cat "$D/pose"
G porte poser-texte id=dedans texte="Le dedans" x=2040 y=2080 largeur=200 dans=m > "$D/pose" 2>&1 || cat "$D/pose"
G porte poser-texte id=voisin texte="Le voisin" x=2900 y=2160 largeur=200 > "$D/pose" 2>&1 || cat "$D/pose"
G porte poser-texte id=bord texte="Au bord" x=2700 y=1850 largeur=300 > "$D/pose" 2>&1 || cat "$D/pose"
dit() { G porte lire niveau=complet 2>/dev/null | python3 -I -c '
import json, sys
n = {x["id"]: x for x in json.load(sys.stdin)["noeuds"]}; b = lambda i: " ".join(str(round(n[i]["boite"][k])) for k in ("x", "y", "largeur", "hauteur"))
dits = {"chez": n["bord"].get("membrane") or "-", "fleches": sum(x["sorte"] == "fleche" for x in n.values()), "places": " | ".join(map(b, ("m", "voisin", "bord")))}
print(dits[sys.argv[1]] if sys.argv[1] in dits else b(sys.argv[1]))' "$1"; }
G ctrlmaj p; sleep 0.8; G taper "Tout cadrer"; sleep 0.6; G touche Return; sleep 1.5; G touche Escape; sleep 0.3; G viser $(dit bord) centre > /dev/null; sleep 0.3
# Il part du haut, loin du bord de la fenêtre, qui ferait défiler la vue. À la souris, à cheval sur le bord droit, le centre dehors : la porte des agents refuserait cette place.
set -- $(dit bord); depart=$(G viser "$1" "$2" "$3" "$4" centre); arrivee=$(G viser 2540 2270 "$3" "$4" centre); G viser "$1" "$2" "$3" "$4" centre > /dev/null; sleep 0.3
G presser; sleep 0.2; G glisser $depart $arrivee 500 100; sleep 0.8; G relacher; sleep 0.8; G aller 30 1000; G touche Escape; sleep 0.3
G capture "$S/1-avant.png" moitie; avant="$(dit places)"; echo "avant : $avant"
juge "$(dit chez)" "-" "posé sur le bord, il est dehors"
# L'outil Flèche, puis de l'un à l'autre.
G touche a; sleep 0.3; de=$(G viser $(dit bord) centre); vers=$(python3 "$(dirname "$P")/viser.py" "$D/sortie/sortie.txt" $(dit dedans) centre); sleep 0.3
G presser; sleep 0.2; G glisser $de $vers 400 100; sleep 0.7; G relacher; sleep 1
G capture "$S/2-relie.png" moitie; echo "relié : $(dit places)"
juge "$(dit fleches)" 1 "la flèche est là"; juge "$(dit chez)" m "il est entré"
G ctrl z; sleep 1; G capture "$S/3-defait.png" moitie
juge "$(dit chez) $(dit fleches)" "- 0" "un seul Ctrl+Z"; juge "$(dit places)" "$avant" "tout est revenu"
G arreter > /dev/null 2>&1
exit $faux
