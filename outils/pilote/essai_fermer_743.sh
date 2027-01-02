#!/usr/bin/env bash
# **Fermer ne demande rien** (fiche 743), par le vrai Glucose et sa vraie croix : en pleine frappe, sans un mot, à deux processus à la
# fois, et trois vieux brouillons au lancement. Rien ne s'écrit hors du dossier donné.
#
#   GLUCOSE_EXE=<binaire> bash outils/pilote/essai_fermer_743.sh <dossier neuf>
#
# Regarder `liste.png` (le document en tête de Ctrl+O), `deux-c.png` et `brouillons.png` (ce que le lancement en dit).
set -u
D=$(realpath -m -- "$1"); ICI=$(cd "$(dirname "$0")" && pwd); export GLUCOSE_EXE
[ -e "$D" ] && { echo "$D existe déjà : un dossier neuf" >&2; exit 2; }
mkdir -p "$D"
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
si() { "$@" && echo oui || echo non; }
attendre() { for _ in $(seq 40); do "$@" && { echo oui; return; }; sleep 0.25; done; echo non; }
G() { local q=$1; shift; PILOTE_ETAT=/tmp/glucose-pilote-743-$q bash "$ICI/piloter.sh" "$@"; }
# demarrer <pilote> <maison> <sortie> [VAR=…]
demarrer() { local q=$1 m=$2 s=$3; shift 3; SORTIE[$q]=$D/$s
  G "$q" demarrer "$D/$m" "$D/$s" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part "$@" >/dev/null
  for _ in $(seq 60); do grep -q 'frame #1 ' "$D/$s/sortie.txt" 2>/dev/null && break; sleep 0.5; done; sleep 2; }
declare -A SORTIE
ferme() { grep -q '^CODE' "${SORTIE[$1]}/sortie.txt"; }
glucose() { local p; for p in $(pgrep -f -- "^$GLUCOSE_EXE( |\$)"); do
  tr '\0' '\n' < "/proc/$p/environ" 2>/dev/null | grep -qx "XDG_RUNTIME_DIR=$(cat /tmp/glucose-pilote-743-$1/compo)" && echo "$p"; done; }
tuer() { kill -KILL $(glucose "$1"); sleep 0.5; G "$1" arreter; }
sway=$(nix build --inputs-from "$ICI/../.." nixpkgs#sway --print-out-paths --no-link 2>/dev/null | head -1)
croix() { local c; c=$(cat "/tmp/glucose-pilote-743-$1/compo")
  XDG_RUNTIME_DIR=$c "$sway/bin/swaymsg" -s "$(ls "$c"/sway-ipc.* | head -1)" '[app_id=".*"] kill' >/dev/null; }
# Au deuxième lancement, Glucose propose sa nouvelle interface : sa fenêtre prenait ce qu'on tapait, et aucun brouillon ne naissait.
ecrire() { G "$1" touche Escape; sleep 0.5; G "$1" touche t; sleep 0.4; G "$1" clic 1500 250; sleep 0.8; G "$1" taper "$2"; sleep 0.8; G "$1" capture "$D/tape-$2.png" moitie; }
documents() { ls "$1"/Glucose/*.glucose 2>/dev/null | wc -l; }
brouillons() { ls "$D/$1"/state/glucose/brouillons/*.glucose 2>/dev/null | wc -l; }
dans() { grep -aqs "$1" "$2"; }
trap 'for q in a c d; do G $q arreter 2>/dev/null; done' EXIT

echo "— La croix en pleine frappe"
demarrer a a a0; ecrire a "ma liste"
croix a; juge "$(attendre ferme a)" "la fenêtre se ferme sans rien demander"
G a capture "$D/apres-croix.png" 2>/dev/null; G a arreter
DOC="$D/a/Glucose/ma liste.glucose"
juge "$(si test -s "$DOC")" "il est dans ~/Glucose, sous ses premiers mots"
# Sans ses deux dernières lettres : « Nouveau texte » les a aussi, et le fichier n'écrit que ce qui change.
juge "$(si dans 'ma lis' "$DOC")" "et ce qu'on tapait y est"
juge "$(si test "$(brouillons a)" = 0)" "aucun brouillon ne reste"
demarrer a a a1; G a capture "$D/rouvert.png"
G a ctrl o; sleep 1.5; G a capture "$D/liste.png"; G a touche Escape; sleep 0.5
croix a; attendre ferme a >/dev/null; G a arreter
juge "$(si test "$(documents "$D/a")" = 1)" "rouvert puis refermé : toujours un seul document"

echo "— Sans un mot"
demarrer a vide v0; G a touche t; sleep 0.4; G a clic 1500 250; sleep 1
croix a; juge "$(attendre ferme a)" "une carte ouverte sans un mot : la fenêtre se ferme"; G a arreter
juge "$(si test "$(documents "$D/vide")$(brouillons vide)" = 00)" "et rien ne reste, ni document ni brouillon"

echo "— Deux vrais processus, les mêmes premiers mots, le même dossier personnel"
mkdir -p "$D/commun"
demarrer c c c0 HOME="$D/commun" & p=$!; demarrer d d d0 HOME="$D/commun"; wait $p
SORTIE[c]=$D/c0; SORTIE[d]=$D/d0
ecrire c "ma liste"; G c touche Escape; ecrire d "ma liste"; G d touche Escape; sleep 1
ecrire c "celui de c"; ecrire d "celui de d"
croix c & croix d; wait $!
juge "$(attendre ferme c)" "le premier se ferme"; juge "$(attendre ferme d)" "le second aussi"
G c arreter; G d arreter
juge "$(si test "$(documents "$D/commun")" = 2)" "deux documents : $(ls "$D/commun/Glucose" 2>/dev/null | tr '\n' '|')"
unis=0; for f in "$D"/commun/Glucose/*.glucose; do
  dans 'celui de c' "$f" && dans 'celui de d' "$f" && unis=1; done
juge "$(si test $unis = 0)" "aucun ne mêle les deux"
juge "$(si test "$(grep -al 'celui de [cd]' "$D"/commun/Glucose/*.glucose | wc -l)" = 2)" "chacun a le sien"

echo "— Trois vieux brouillons au lancement, dont un qui porte une frappe"
B=$D/e/state/glucose/brouillons; C=$D/de-cote; mkdir -p "$C"
# Ce que porte le dossier à chaque pas : un brouillon qui manque n'est jamais né, ou a disparu ; ce n'est pas la même faute.
la() { echo "     $1 : $(ls "$B" 2>/dev/null | tr '\n' ' ')"; }
for n in frappe ancien recent; do
  demarrer a e "e-$n"; la "$n, lancé"; ecrire a "brouillon $n"; la "$n, tapé"; [ $n = frappe ] || G a touche Escape
  sleep 2; la "$n, avant de le tuer"; tuer a; la "$n, tué"
  rm -f "$B/dernier-document.txt"; [ $n = recent ] || mv "$B"/* "$C"/; la "$n, mis de côté"; done
mv "$C"/* "$B"/; la "tous remis"
juge "$(si test "$(brouillons e)" = 3)" "la prémisse : trois brouillons"
demarrer a e e1; G a capture "$D/brouillons.png"
juge "$(si test "$(documents "$D/e")" = 1)" "un seul se range : $(ls "$D/e/Glucose" 2>/dev/null)"
juge "$(si dans 'brouillon ancien' "$D"/e/Glucose/*.glucose)" "c'est l'ancien, entier"
juge "$(si test "$(brouillons e)" = 2)" "celui qui porte une frappe reste, le récent est à l'écran"
croix a; attendre ferme a >/dev/null; G a arreter
juge "$(si test -s "$D/e/Glucose/brouillon recent.glucose")" "quitté, le récent se range sous ses mots"
demarrer a e e2; sleep 1; G a capture "$D/frappe.png"; croix a; attendre ferme a >/dev/null; G a arreter
juge "$(si dans 'brouillon frapp' "$D/e/Glucose/brouillon frappe.glucose")" "au lancement suivant, la frappe revient, et se range entière"
exit $faux
