#!/usr/bin/env bash
# **L'essai réel du choix d'une adresse** (fiche 523), hors écran et sur le vrai réseau : une page collée, ses quatre formes, un seul
# Ctrl+Z, et le dernier choix retenu au lancement suivant. Les captures se regardent.
#
#   GLUCOSE_EXE=<binaire> bash outils/pilote/essai_choix_523.sh <dossier neuf> [adresse]
set -u
D=$(realpath -m "$1"); EXE=$(realpath "${GLUCOSE_EXE:?}"); P=$(cd "$(dirname "$0")" && pwd)/piloter.sh
A=${2:-https://fr.wikipedia.org/wiki/Glucose}
[ -e "$D" ] && { echo "$D existe déjà : un dossier neuf" >&2; exit 2; }
mkdir -p "$D"
p() { PILOTE_ETAT="$D/etat" bash "$P" "$@"; }
trap 'p arreter' EXIT
p demarrer "$D/maison" "$D/sortie" GLUCOSE_EXE="$EXE" PILOTE_RESEAU=oui DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > /dev/null 2>&1; sleep 6
p aller 100 700; sleep 0.5; p ctrl a; p touche Delete; sleep 0.8
p presse-ecrire "$A"; p aller 700 300; sleep 0.4; p ctrl v; sleep 0.3; p capture "$D/1-lien.png" moitie
sleep 5; p capture "$D/2-apercu.png" moitie
echo "Les boutons se lisent sur la capture ; les places suivantes les suivent : D=$D"
# Un bouton : `essai_choix_523.sh` ne devine pas leur place, il la prend de l'environnement (x,y séparés par des espaces).
n=3
for ou in ${BOUTONS:-}; do p clic "${ou%,*}" "${ou#*,}"; sleep "${ATTENTE:-6}"; p capture "$D/$n.png" moitie; n=$((n + 1)); done
p ctrl z; sleep 1; p capture "$D/$n-ctrl-z.png" moitie
