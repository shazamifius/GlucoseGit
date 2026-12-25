#!/usr/bin/env bash
# **Coller ce qu'une application figée a copié** (🐞 305) : celle qui a copié est arrêtée net (`SIGSTOP`), `Ctrl+V` ne tient pas l'écran —
# la palette s'ouvre pendant qu'il attend —, puis elle repart et le texte se pose. Puis dans un
# texte : ce qu'on tape sans l'attendre vient après lui. Les captures se regardent.
#
#   GLUCOSE_EXE=target/debug/glucose-desktop bash outils/pilote/essai_muette_305.sh <dossier neuf>
set -u
D=$(realpath -m "$1"); EXE=$(realpath "${GLUCOSE_EXE:?}"); P=$(cd "$(dirname "$0")" && pwd)/piloter.sh
[ -e "$D" ] && { echo "$D existe déjà : un dossier neuf" >&2; exit 2; }
mkdir -p "$D"
p() { PILOTE_ETAT="$D/etat" bash "$P" "$@"; }
COPIE=
trap '[ -n "$COPIE" ] && kill -CONT "$COPIE" 2>/dev/null; p arreter' EXIT
p demarrer "$D/maison" "$D/sortie" GLUCOSE_EXE="$EXE" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > /dev/null 2>&1
sleep 4
# Copie ce texte, puis fige celle qui le sert à ce pilote, et elle seule : son compositeur est dans son environnement.
copier_et_figer() {
  p presse-ecrire "$1"; sleep 0.5; COPIE=
  for c in $(pgrep -u "$(id -u)" wl-copy); do
    tr '\0' '\n' < "/proc/$c/environ" 2>/dev/null | grep -qxF "XDG_RUNTIME_DIR=$(cat "$D/etat/compo")" && COPIE=$c
  done
  [ -n "$COPIE" ] || { echo "aucune application ne sert le presse-papiers"; exit 1; }
  kill -STOP "$COPIE"
}
copier_et_figer "venu d'une application figee"
images() { grep -ac 'frame #' "$D/sortie/sortie.txt"; }
p aller 700 500; sleep 0.3; p ctrl v; sleep 0.3; avant=$(images)
p ctrlmaj p; sleep 0.8; p taper "aligner"; sleep 1; apres=$(images); p capture "$D/1-attend.png" moitie
echo "images dessinées pendant l'attente : $((apres - avant))"
[ $((apres - avant)) -gt 3 ] || { echo "RATÉ : l'écran est figé"; exit 1; }
p touche Escape; sleep 0.4; kill -CONT "$COPIE"; sleep 1; p capture "$D/2-pose.png" moitie
grep -a 'presse-papiers' "$D/sortie/sortie.txt" | tail -3
# Dans un texte, la suite se tape sans l'attendre et vient après lui (COLLER-5) : le document le dit.
p touche t; sleep 0.3; p clic 700 700; sleep 0.6; p taper "avant "; sleep 0.3
copier_et_figer COLLE
p ctrl v; sleep 0.3; p taper " la suite"; sleep 0.5; p capture "$D/3-suite.png" moitie
kill -CONT "$COPIE"; sleep 1; p capture "$D/4-lu.png" moitie; p touche Escape; sleep 1.5
# Le document se compresse : le début suffit, « la suite » s'y abrège.
grep -qa "avant COLLE la" "$D"/maison/state/glucose/brouillons/*.glucose || { echo "RATÉ : l'ordre des gestes n'est pas gardé"; exit 1; }
echo "bon : la suite tapée vient après le collage"
