#!/usr/bin/env bash
# **Les rideaux entre deux versions, au pilote** (🐞 145, fiche 380) : V, d'une version d'avant le
# 🐞 132 (la bêta 12 : elle pose un nœud reçu en entier, et envoie tout, rideaux personnels
# compris), et N, à jour, contre un relais local (`cd outils/porte && npx wrangler dev --ip
# 127.0.0.1 --port 8787`).
#
#   bash outils/porte/essai/essai_rideau_deux_versions.sh <dossier> <binaire à jour> <binaire d'avant> [relais]
#
# V pose une membrane et partage ; N rejoint. Chacun y crée un rideau personnel et y écrit
# (SECRET-V, SECRET-N). Puis chacun change la membrane : V son titre (par sa porte), N sa couleur
# (Ctrl+A, la palette) — un nœud entier chez V. Attendu : chacun garde son rideau (sa languette
# l'ouvre encore : SECRET-V2 et SECRET-N2 s'y écrivent), aucune languette morte (N ne montre pas
# celle de V, que V envoie quand même). Le verdict des rideaux se lit sur les captures en focus
# (l'œil) ; les mots, sur les disques.
set -u
D=$1
NEUF=$(realpath -e "$2") || exit 2
VIEUX=$(realpath -e "$3") || exit 2
RELAIS=${4:-http://127.0.0.1:8787}
ICI=$(cd "$(dirname "$0")" && pwd)
P=$ICI/../../pilote/piloter.sh
rm -rf "$D"; mkdir -p "$D"
V() { GLUCOSE_EXE=$VIEUX PILOTE_ETAT=/tmp/glucose-pilote-alice bash "$P" "$@"; }
N() { GLUCOSE_EXE=$NEUF PILOTE_ETAT=/tmp/glucose-pilote-bob bash "$P" "$@"; }
palette() { local qui=$1; shift; $qui ctrlmaj p; sleep 1; $qui taper "$1"; sleep 0.8; $qui touche Return; }
ecrire() { local qui=$1; $qui touche t; sleep 0.4; $qui clic "$2" "$3"; sleep 1; $qui taper "$4"; $qui touche Escape; sleep 0.4; $qui touche Escape; sleep 0.5; }
compter() { grep -rla -- "$2" "$D/$1/state" 2>/dev/null | wc -l; }
# Le focus sur la membrane, sa capture ; puis la première languette, un mot dans le rideau.
en_focus() { $1 double 1300 700; sleep 2; $1 capture "$D/$2"; }
dans_le_sien() { en_focus "$1" "$2"; $1 clic 1906 417; sleep 2.5; ecrire "$1" 700 300 "$3"; $1 capture "$D/dans-$2"; $1 touche Escape; sleep 1; }

V demarrer "$D/v" "$D/v-sortie" GLUCOSE_RELAIS="$RELAIS" GLUCOSE_EXE="$VIEUX"
N demarrer "$D/n" "$D/n-sortie" GLUCOSE_RELAIS="$RELAIS" GLUCOSE_EXE="$NEUF"
sleep 18
(V porte poser-membrane id=m1 titre="Membrane commune" largeur=900 hauteur=500 >/dev/null 2>&1 &)
sleep 3; V clic 960 604; sleep 3
V porte poser-membrane id=m1 titre="Membrane commune" largeur=900 hauteur=500 >/dev/null
palette V "Tout cadrer"; sleep 2
# V partage, N rejoint.
palette V collaborer; sleep 1.5; V touche Return; sleep 2; V touche Return; sleep 3
V presse-lire > "$D/code.txt"; V touche Escape; sleep 1
N presse-ecrire "$(cat "$D/code.txt")"
palette N collaborer; sleep 1.5; N touche Tab; sleep 0.3; N touche Return; sleep 2
N touche Return; sleep 2; N touche Return; sleep 10; N touche Escape; sleep 1
palette N "Tout cadrer"; sleep 2
# Un rideau de chaque côté.
V double 1300 700; sleep 2; V clic 1906 473; sleep 2.5; ecrire V 700 500 SECRET-V; V touche Escape; sleep 1
N double 1300 700; sleep 2; N clic 1906 473; sleep 2.5; ecrire N 700 500 SECRET-N; N touche Escape; sleep 8
en_focus V 1-v-focus.png; V touche Escape; en_focus N 1-n-focus.png; N touche Escape; sleep 1
# Chacun change la membrane.
V porte poser-membrane id=m1 titre="Membrane de V" largeur=900 hauteur=500 >/dev/null; sleep 6
N ctrl a; sleep 0.5; palette N rouge; sleep 0.5; N touche Escape; sleep 10
# Chacun rentre dans le sien par sa languette, et y écrit.
dans_le_sien V 2-v-focus.png SECRET-V2
dans_le_sien N 2-n-focus.png SECRET-N2
sleep 8
V arreter; N arreter
for m in SECRET-V SECRET-V2; do echo "$m : chez V $(compter v $m), chez N $(compter n $m)"; done
for m in SECRET-N SECRET-N2; do echo "$m : chez N $(compter n $m), chez V $(compter v $m)"; done
echo "les captures : $D (1- avant les changements de la membrane, 2- après ; dans- : dans son rideau)"
