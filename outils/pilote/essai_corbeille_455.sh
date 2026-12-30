#!/usr/bin/env bash
# **Le document mis à la corbeille pendant qu'on y écrit** (🐞 455), par le vrai Glucose : il le dit, le bouton le remet, la
# corbeille se vide sans rien emporter. Puis déplacé dans un dossier : il est suivi sans un mot, son titre change (`suivi.png`).
#
#   GLUCOSE_EXE=<binaire> [BOUTON="x y"] bash outils/pilote/essai_corbeille_455.sh <dossier>
#
# Regarder `jete.png` (le message, son bouton, le témoin) et `remis.png`. Sans BOUTON, c'est `Ctrl+S` qui le remet.
set -u
D=$1; ICI=$(cd "$(dirname "$0")" && pwd); export GLUCOSE_EXE
rm -rf "$D"; mkdir -p "$D/docs" "$D/docs/.Trash-1000/files" "$D/ranges"
A() { PILOTE_ETAT=/tmp/glucose-pilote-corbeille bash "$ICI/piloter.sh" "$@"; }
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 30); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
vit() { local c; c=$(cat /tmp/glucose-pilote-corbeille/compo) && [ -S "$c/glucose-agents.sock" ] && A porte lire >/dev/null 2>&1; }
lit() { A porte lire cherche="$1" 2>/dev/null | grep -q "\"passage\"[^}]*$1"; }
demarrer() { A demarrer "$D/a" "$D/$1" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part >/dev/null; attendre vit >/dev/null; }
DOC=$D/docs/carnet.glucose; JETE=$D/docs/.Trash-1000/files/carnet.glucose; RANGE=$D/ranges/journal.glucose
dans() { grep -aqs "$1" "$2"; }
trap 'A arreter' EXIT

# L'accord des agents se retient par document : il en naît d'abord un.
A demarrer "$D/a" "$D/a0" DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part >/dev/null; sleep 4
A touche t; sleep 0.4; A clic 1790 250; sleep 0.8; A taper ne; A touche Escape; sleep 0.4; A touche Escape; sleep 2; A arreter
demarrer a1; sleep 1
A presse-ecrire "$DOC"; A ctrl s; sleep 2; A ctrl a; A ctrl v; sleep 0.5; A touche Return; sleep 1.5
A porte poser-texte avant >/dev/null; juge "$(attendre dans avant "$DOC")" "le document vit"
mv "$DOC" "$JETE"
A porte poser-texte pendant >/dev/null; juge "$(attendre dans pendant "$JETE")" "jeté, il s'écrit toujours, dans la corbeille"
sleep 1; A capture "$D/jete.png"
if [ -n "${BOUTON:-}" ]; then A clic $BOUTON; else A ctrl s; fi
juge "$(attendre dans pendant "$DOC")" "remis à sa place, entier"
sleep 0.6; A capture "$D/remis.png"
rm "$JETE"
A porte poser-texte ensuite >/dev/null; juge "$(attendre dans ensuite "$DOC")" "la corbeille vidée, la suite s'écrit à sa place"
mv "$DOC" "$RANGE"
A porte poser-texte deplace >/dev/null; juge "$(attendre dans deplace "$RANGE")" "déplacé, il est suivi"
sleep 1; A capture "$D/suivi.png"; A ctrl s; sleep 1.5
juge "$([ -e "$DOC" ] && echo non || echo oui)" "rien ne renaît à l'ancienne place"
A arreter; demarrer a2; sleep 1
for t in avant pendant ensuite deplace; do juge "$(attendre lit $t)" "rouvert, « $t » est là"; done
exit $faux
