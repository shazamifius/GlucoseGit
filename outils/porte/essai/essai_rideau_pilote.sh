#!/usr/bin/env bash
# **L'essai à deux du 🐞 137 et du 🐞 145** (fiches 374, 380) : deux vrais Glucose hors écran
# contre un relais local (`cd outils/porte && npx wrangler dev --ip 127.0.0.1 --port 8787`). Le
# verdict se lit sur leurs disques ; les images restent pour l'œil.
#
#   bash outils/porte/essai/essai_rideau_pilote.sh <dossier> [racine du relais]
#
# Alice pose une membrane, y crée un rideau (double-clic dans son vide, « + » du rail), y écrit
# SECRET-ALICE, partage ; Bob rejoint et écrit BOB-ICI ; Alice écrit SECRET-DEUX dans son rideau,
# Bob BOB-DEUX. Attendu : le commun et les mots de Bob chez les deux, les secrets chez Alice seule
# — et la fiche de son rideau aussi (🐞 145) : aucun de ses identifiants n'est sur le disque de
# Bob, dont la capture en focus ne montre aucune languette (à l'œil).
# Les places sont celles d'un écran de 1920 × 1080 (le pilote) et d'un Glucose neuf.
set -u
D=$1
RELAIS=${2:-http://127.0.0.1:8787}
ICI=$(cd "$(dirname "$0")" && pwd)
P=$ICI/../../pilote/piloter.sh
rm -rf "$D"; mkdir -p "$D"
A() { PILOTE_ETAT=/tmp/glucose-pilote-alice bash "$P" "$@"; }
B() { PILOTE_ETAT=/tmp/glucose-pilote-bob bash "$P" "$@"; }
palette() { local qui=$1; shift; $qui ctrlmaj p; sleep 1; $qui taper "$1"; sleep 0.8; $qui touche Return; }
ecrire() { local qui=$1; $qui touche t; sleep 0.4; $qui clic "$2" "$3"; sleep 1; $qui taper "$4"; $qui touche Escape; sleep 0.4; $qui touche Escape; sleep 0.5; }
compter() { grep -rla -- "$2" "$D/$1/state" 2>/dev/null | wc -l; }

A demarrer "$D/alice" "$D/alice-sortie" GLUCOSE_RELAIS="$RELAIS"
B demarrer "$D/bob" "$D/bob-sortie" GLUCOSE_RELAIS="$RELAIS"
sleep 18
# Alice : la membrane, par sa porte (l'accord d'abord), puis tout cadrer.
(A porte poser-membrane id=m1 titre="Membrane commune" largeur=900 hauteur=500 >/dev/null 2>&1 &)
sleep 3; A clic 960 604; sleep 3
A porte poser-membrane id=m1 titre="Membrane commune" largeur=900 hauteur=500 >/dev/null
A porte poser-texte id=t2 texte="COMMUN-DANS" dans=m1 >/dev/null
palette A "Tout cadrer"; sleep 2
# Le rideau : le focus, son « + », un secret ; puis le canevas.
A double 1300 700; sleep 2; A clic 1906 473; sleep 2.5
ecrire A 700 500 SECRET-ALICE; A touche Escape; sleep 0.5
A capture "$D/1-alice-rideau.png"
# Le partage : son nom gardé, le code d'écriture copié.
palette A collaborer; sleep 1.5; A touche Return; sleep 3; A touche Return; sleep 4
A presse-lire > "$D/code.txt"; A touche Escape; sleep 1
# Bob rejoint : son nom gardé, le code collé.
B presse-ecrire "$(cat "$D/code.txt")"
palette B collaborer; sleep 1.5; B touche Tab; sleep 0.3; B touche Return; sleep 2
B touche Return; sleep 2; B touche Return; sleep 8; B touche Escape; sleep 1
ecrire B 1300 750 BOB-ICI
# Alice écrit encore dans son rideau, la salle ouverte ; Bob encore sur le canevas.
A double 1300 700; sleep 2; A clic 1906 417; sleep 2.5
ecrire A 700 300 SECRET-DEUX; sleep 2
ecrire B 1100 820 BOB-DEUX; sleep 25
B double 1300 600; sleep 2; B capture "$D/2-bob-en-focus.png"
A arreter; B arreter
ok=1
for m in COMMUN-DANS BOB-ICI BOB-DEUX; do
  for qui in alice bob; do [ "$(compter $qui $m)" -gt 0 ] || { echo "NON : $m manque chez $qui"; ok=0; }; done
done
for m in SECRET-ALICE SECRET-DEUX; do
  [ "$(compter alice $m)" -gt 0 ] || { echo "NON : $m manque chez Alice"; ok=0; }
  [ "$(compter bob $m)" -eq 0 ] || { echo "NON : $m est parti chez Bob"; ok=0; }
done
fiches=$(grep -rhoa -- "curtain-[A-Za-z0-9_-]*" "$D/alice/state" 2>/dev/null | sort -u)
[ -n "$fiches" ] || { echo "NON : aucune fiche de rideau chez Alice"; ok=0; }
for c in $fiches; do
  [ "$(compter bob "$c")" -eq 0 ] || { echo "NON : la fiche $c est partie chez Bob"; ok=0; }
done
[ $ok = 1 ] && echo "OUI : le rideau et sa fiche restent chez Alice, le reste passe dans les deux sens"
echo "les images : $D"
[ $ok = 1 ]
