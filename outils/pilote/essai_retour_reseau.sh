#!/usr/bin/env bash
# **Écrire sans réseau, revenir** : deux vrais Glucose dans un canevas partagé. B perd le réseau, met une note devant, la
# glisse, écrit deux textes, et revient. Tout doit être chez les deux. Avant la 2.0.4-beta.27, les deux textes
# disparaissaient sans un mot.
#
#   GLUCOSE_EXE=<binaire> bash outils/pilote/essai_retour_reseau.sh <dossier>
#
# Dans un canevas partagé, un agent ne lit que chez A, qui l'a ouvert ; ce que B voit se regarde.
# Lance et coupe lui-même un relais local (`npx wrangler dev`, port 8791). Regarder `au-loin.png` et `retour.png`.
set -u
D=$1; ICI=$(cd "$(dirname "$0")" && pwd); PORT=8791; RELAIS=http://127.0.0.1:$PORT
export GLUCOSE_EXE
rm -rf "$D"; mkdir -p "$D"
A() { PILOTE_ETAT=/tmp/glucose-pilote-retour-a bash "$ICI/piloter.sh" "$@"; }
B() { PILOTE_ETAT=/tmp/glucose-pilote-retour-b bash "$ICI/piloter.sh" "$@"; }
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 40); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
lit() { "$1" porte lire cherche="$2" 2>/dev/null | grep -q "\"passage\"[^}]*$2"; }
b_ecrit() { grep -aqs "$1" "$D"/b/state/glucose/brouillons/*.glucose; }
texte() { "$1" touche t; sleep 0.4; "$1" clic "$2" "$3"; sleep 0.8; "$1" taper "$4"; "$1" touche Escape; sleep 0.4; "$1" touche Escape; }
vit() { local c; c=$(cat "/tmp/glucose-pilote-retour-${1,,}/compo") && [ -S "$c/glucose-agents.sock" ] && "$1" porte lire >/dev/null 2>&1; }
collaborer() { "$1" ctrlmaj p; sleep 0.8; "$1" taper collaborer; sleep 0.8; "$1" touche Return; sleep 1.5
  for _ in $(seq 1 "$2"); do "$1" touche Tab; sleep 0.3; done; "$1" touche Return; }
demarrer() { "$1" demarrer "$D/${1,,}" "$D/$2" GLUCOSE_RELAIS="$RELAIS" GLUCOSE_PERF=1 >/dev/null; }
# Le SIGTERM de la relance, au seul Glucose de B ; puis son compositeur.
arreter_b() { local p; for p in $(pgrep -f -- "^$GLUCOSE_EXE( |\$)"); do
  tr '\0' '\n' < "/proc/$p/environ" 2>/dev/null | grep -qx "HOME=$D/b" && kill -TERM "$p"; done; sleep 2; B arreter; }
# Le relais dans sa propre session : le couper ne touche que lui.
relais() { setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --persist-to "$4"' \
    _ "$D/relais.pid" "$ICI/../porte" "$PORT" "$D/salle" > "$D/relais.txt" 2>&1 &
  for _ in $(seq 60); do curl -s -m1 -o /dev/null "$RELAIS" && return; sleep 0.5; done; }
couper() { pkill -s "$(cat "$D/relais.pid")"; sleep 1.5; }
trap 'A arreter; B arreter; couper' EXIT
# Où est ce texte, au milieu, à l'écran de B.
ou() { local b; b=$(B porte lire | python3 -c '
import json, sys
for n in json.load(sys.stdin)["noeuds"]:
    if n.get("debut", "").strip() == sys.argv[1]:
        b = n["boite"]; print(b["x"], b["y"], b["largeur"], b["hauteur"]); break' "$1"); B viser $b centre | tail -1; }

relais
# L'accord des agents se retient par document : chacun en a d'abord un, né d'un texte.
naitre() { sleep 4; texte "$1" 1790 250 ne; sleep 2; "$1" arreter; }
demarrer A a0 & demarrer B b0 & wait %2 %3
naitre A & naitre B & wait %2 %3
demarrer A a1 & demarrer B b1 & wait %2 %3
attendre vit A >/dev/null; attendre vit B >/dev/null; sleep 2
A porte poser-texte devant > /dev/null
collaborer A 0; sleep 1.5; A touche Return; sleep 3
A presse-lire > "$D/code.txt"; A touche Escape
B presse-ecrire "$(cat "$D/code.txt")"
# Son nom, le code, puis « Ne pas enregistrer » son document à lui.
collaborer B 1; sleep 1.5; B touche Return; sleep 1.5; B touche Return; sleep 1.5; B touche Tab; sleep 0.3; B touche Return; sleep 5
B touche Escape; sleep 1; texte B 300 850 derriere
juge "$(attendre lit A derriere)" "B a rejoint : A lit ce qu'il écrit"

arreter_b; couper; demarrer B b2; attendre vit B >/dev/null; sleep 3
read -r x y <<< "$(ou devant)"
B clic "$x" "$y"; sleep 0.6; B ctrl bracketright; sleep 0.8; B touche Escape; sleep 0.4
B aller "$x" "$y"; sleep 0.3; B presser; sleep 0.3; B glisser "$x" "$y" "$x" $((y + 260)) 500 60; sleep 0.9; B relacher; sleep 0.5; B touche Escape
texte B 900 850 auloin1; texte B 900 950 auloin2
juge "$(attendre b_ecrit auloin2)" "B écrit sans réseau"; B capture "$D/au-loin.png"
arreter_b; relais; demarrer B b3; attendre vit B >/dev/null; sleep 6
B capture "$D/retour.png"
for t in auloin1 auloin2; do
  juge "$(attendre lit A $t)" "A reçoit $t"
done
grep -h "canevas partagé : revenu" "$D/b3/sortie.txt"
exit $faux
