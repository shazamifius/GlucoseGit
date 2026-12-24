#!/usr/bin/env bash
# **Restaurer un état dans un canevas partagé ne dit pas ce qu'on avait effacé** (🐞 283) : deux vrais Glucose. A écrit
# « motprive », l'efface, partage ; B rejoint. A restaure par la Time Machine l'état d'avant ses textes. Rien de
# « motprive » ne doit se trouver dans ce que B garde sur son disque ; et `Ctrl+Z` chez A rend tout, chez les deux.
#
#   GLUCOSE_EXE=<binaire> bash outils/pilote/essai_restaurer_283.sh <dossier>
#
# L'écran de B se regarde, sa porte est fermée aux agents : `b-restaure.png` sans « publique », `b-rendu.png` avec.
# Lance un relais local (`PORT`, 8798 : deux essais ensemble en prennent deux).
set -u
D=$1; ICI=$(cd "$(dirname "$0")" && pwd); PORT=${PORT:-8798}; RELAIS=http://127.0.0.1:$PORT
export GLUCOSE_EXE
rm -rf "$D"; mkdir -p "$D"
A() { PILOTE_ETAT=/tmp/glucose-pilote-283-$PORT-a bash "$ICI/piloter.sh" "$@"; }
B() { PILOTE_ETAT=/tmp/glucose-pilote-283-$PORT-b bash "$ICI/piloter.sh" "$@"; }
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 20); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
lit() { "$1" porte lire cherche="$2" 2>/dev/null | grep -q "\"passage\"[^}]*$2"; }
ne_lit_plus() { ! lit "$@"; }
garde() { grep -aqs "$2" "$D/$1"/*.glucose "$D/$1"/state/glucose/brouillons/*.glucose; }
texte() { "$1" touche t; sleep 0.4; "$1" clic "$2" "$3"; sleep 0.8; "$1" taper "$4"; "$1" touche Escape; sleep 0.4; }
# La prise d'abord : sans elle, la porte ouvrirait un second Glucose dans le même pilote.
vit() { local c; c=$(cat "/tmp/glucose-pilote-283-$PORT-${1,,}/compo") && [ -S "$c/glucose-agents.sock" ] && "$1" porte lire >/dev/null 2>&1; }
collaborer() { "$1" ctrlmaj p; sleep 0.8; "$1" taper collaborer; sleep 0.8; "$1" touche Return; sleep 1.5
  for _ in $(seq 1 "$2"); do "$1" touche Tab; sleep 0.3; done; "$1" touche Return; }
demarrer() { "$1" demarrer "$D/${1,,}" "$D/$2" GLUCOSE_RELAIS="$RELAIS" DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part >/dev/null; }
couper() { pkill -s "$(cat "$D/relais.pid")"; }
trap 'A arreter; B arreter; couper' EXIT
setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --inspector-port "$(($3 + 1000))" --persist-to "$4"' \
  _ "$D/relais.pid" "$ICI/../porte" "$PORT" "$D/salle" > "$D/relais.txt" 2>&1 &
for _ in $(seq 60); do curl -s -m1 -o /dev/null "$RELAIS" && break; sleep 0.5; done

# L'accord des agents se retient par document : chacun en a d'abord un, né d'un texte.
naitre() { sleep 4; texte "$1" 1790 250 ne; "$1" touche Escape; sleep 2; "$1" arreter; }
demarrer A a0 & demarrer B b0 & wait %2 %3
naitre A & naitre B & wait %2 %3
demarrer A a1 & demarrer B b1 & wait %2 %3
attendre vit A >/dev/null; attendre vit B >/dev/null; sleep 2
texte A 700 300 motprive; sleep 1; juge "$(attendre lit A motprive)" "A écrit « motprive »"
A touche Delete; juge "$(attendre ne_lit_plus A motprive)" "A l'efface"
A touche Escape; texte A 700 700 publique; A touche Escape; sleep 1
collaborer A 0; sleep 1.5; A touche Return; sleep 3
A presse-lire > "$D/code.txt"; A touche Escape
B presse-ecrire "$(cat "$D/code.txt")"
# Son nom, le code, puis « Ne pas enregistrer » son document à lui.
collaborer B 1; sleep 1.5; B touche Return; sleep 1.5; B touche Return; sleep 1.5; B touche Tab; sleep 0.3; B touche Return; sleep 5
B touche Escape
juge "$(attendre garde b publique)" "B a rejoint, et garde « publique »"
garde b motprive && juge non "en rejoignant, B n'a pas « motprive »" || juge oui "en rejoignant, B n'a pas « motprive »"

# La Time Machine, reculée jusqu'avant les deux textes.
A touche Escape; A ctrl h; sleep 1.5;
# Le début de la réglette, puis « Restaurer cet état », dans un écran de 1920x1080.
A clic 20 153; sleep 1; A capture "$D/passe.png" moitie
A clic 220 186; sleep 2; A capture "$D/restaure.png" moitie
juge "$(attendre ne_lit_plus A publique)" "A a restauré : « publique » n'y est plus"
sleep 3; B capture "$D/b-restaure.png" moitie
garde b motprive && juge non "B n'a pas reçu « motprive »" || juge oui "B n'a pas reçu « motprive »"
garde a motprive && juge oui "la Time Machine de A le garde" || juge non "la Time Machine de A le garde"
A ctrl h; sleep 0.5; A ctrl z; sleep 1
juge "$(attendre lit A publique)" "Ctrl+Z le rend chez A"
sleep 3; B capture "$D/b-rendu.png" moitie
exit $faux
