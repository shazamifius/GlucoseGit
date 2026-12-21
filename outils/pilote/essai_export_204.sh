#!/usr/bin/env bash
# **L'export cadre ce qu'il dessine** (🐞 204, fiche 444) : le vrai Glucose hors écran, un texte arrêté
# par une photo verrouillée ; la photo retirée, on exporte par Ctrl+E en PNG et en SVG. Rend la taille
# des deux : le bas du texte (796 de haut) doit y être. Avec un binaire d'avant, elles sont coupées.
#   ABIMER=<abimer_un_document> DOC=<un document à copier> bash outils/pilote/essai_export_204.sh <dossier> <binaire>
set -u
D=$1; exe=$2; ici=$(cd "$(dirname "$0")" && pwd); P=$ici/piloter.sh
export PILOTE_ETAT=$D/etat
G() { bash "$P" "$@"; }
trap 'G arreter >/dev/null 2>&1' EXIT
mkdir -p "$D/docs" "$D/maison/state/glucose/brouillons"
"$ABIMER" "$DOC" "$D/docs/a.glucose" mur && "$ABIMER" "$D/docs/a.glucose" "$D/docs/carnet.glucose" basse || exit 1
printf '%s' "$D/docs/carnet.glucose" > "$D/maison/state/glucose/brouillons/dernier-document.txt"
G demarrer "$D/maison" "$D/sortie" GLUCOSE_EXE="$exe" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part >/dev/null 2>&1
# Sans l'attendre, la commande `glucose` en lancerait un second.
for _ in $(seq 60); do [ -n "$(ls "$D/maison/state/glucose/attention" 2>/dev/null)" ] && break; sleep 0.5; done; sleep 3
G porte lire tableau=board-1 > "$D/avec.json" 2>&1
G porte retirer ids=mur tableau=board-1 > "$D/retirer.txt" 2>&1; sleep 1
G porte lire tableau=board-1 > "$D/sans.json" 2>&1
G capture "$D/ecran.png"
for f in png svg; do
  G touche Escape; G ctrl e; sleep 1.5; G capture "$D/question-$f.png"
  # Le nom proposé finit par « .png » : on n'en change que la fin.
  [ $f = png ] || { for _ in 1 2 3; do G touche BackSpace; done; G taper $f; sleep 0.5; }
  G touche Return
  # Une seconde question, la taille des photos : le choix proposé.
  sleep 1; G touche Return
  for _ in $(seq 20); do [ -s "$D/maison/carnet.$f" ] && break; sleep 0.5; done; sleep 1
done
python3 -Ic "import struct,sys; print(\"PNG\", struct.unpack(\">II\", open(sys.argv[1],\"rb\").read(24)[16:]))" "$D/maison/carnet.png"; grep -o '<svg[^>]*>' "$D/maison/carnet.svg" | head -1
