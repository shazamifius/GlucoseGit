#!/usr/bin/env bash
# **Des heures sans réseau, un rideau personnel** : deux vrais Glucose dans un canevas partagé. A a un rideau personnel dans
# la membrane commune, et y a écrit « secretun ». Le réseau tombe : A retire la membrane, la rend par Ctrl+Z, écrit
# « secretdeux » dans son rideau ; B écrit de son côté. Le réseau revient. Les deux mots sont dans le rideau de A, et aucun
# chez B. Avant la 2.0.4-beta.27, « secretdeux » disparaissait.
#
#   bash outils/pilote/essai_rideau_sans_reseau.sh <dossier> <Glucose de A> <Glucose de B> [celui où A rouvre, sans réseau]
#
# Le quatrième joue la mise à jour : A ferme sa version, encore sans réseau, et rouvre avec celui-là.
# Regarder `a-rideau.png` (à la fin : les deux mots), `a-fin.png` et `b-fin.png`. Lance son relais local (port 8792).
set -u
D=$1; ICI=$(cd "$(dirname "$0")" && pwd); EXA=$2; EXB=$3; APRES=${4:-}; PORT=8792; RELAIS=http://127.0.0.1:$PORT
rm -rf "$D"; mkdir -p "$D"
A() { GLUCOSE_EXE=$EXA PILOTE_ETAT=/tmp/glucose-pilote-mixte-a bash "$ICI/piloter.sh" "$@"; }
B() { GLUCOSE_EXE=$EXB PILOTE_ETAT=/tmp/glucose-pilote-mixte-b bash "$ICI/piloter.sh" "$@"; }
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 40); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
lit() { "$1" porte lire cherche="$2" 2>/dev/null | grep -q "\"passage\"[^}]*$2"; }
b_ecrit() { grep -aqs "$1" "$D"/b/state/glucose/brouillons/*.glucose; }
texte() { "$1" touche t; sleep 0.4; "$1" clic "$2" "$3"; sleep 0.8; "$1" taper "$4"; "$1" touche Escape; sleep 0.4; "$1" touche Escape; }
vit() { local c; c=$(cat "/tmp/glucose-pilote-mixte-${1,,}/compo") && [ -S "$c/glucose-agents.sock" ] && "$1" porte lire >/dev/null 2>&1; }
collaborer() { "$1" ctrlmaj p; sleep 0.8; "$1" taper collaborer; sleep 0.8; "$1" touche Return; sleep 1.5
  for _ in $(seq 1 "$2"); do "$1" touche Tab; sleep 0.3; done; "$1" touche Return; }
demarrer() { "$1" demarrer "$D/${1,,}" "$D/$2" GLUCOSE_RELAIS="$RELAIS" GLUCOSE_PERF=1 >/dev/null; }
# Le SIGTERM de la relance, au seul Glucose de A ; puis son compositeur.
arreter_a() { local p; for p in $(pgrep -f -- "^$EXA( |\$)"); do
  tr '\0' '\n' < "/proc/$p/environ" 2>/dev/null | grep -qx "HOME=$D/a" && kill -TERM "$p"; done; sleep 2; A arreter; }
# Le relais dans sa propre session : le couper ne touche que lui.
relais() { setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --persist-to "$4"' \
    _ "$D/relais.pid" "$ICI/../porte" "$PORT" "$D/salle" > "$D/relais.txt" 2>&1 &
  for _ in $(seq 60); do curl -s -m1 -o /dev/null "$RELAIS" && return; sleep 0.5; done; }
couper() { pkill -s "$(cat "$D/relais.pid")"; sleep 1.5; }
trap 'A arreter; B arreter; couper' EXIT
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

palette() { "$1" ctrlmaj p; sleep 0.8; "$1" taper "$2"; sleep 0.8; "$1" touche Return; sleep 1.5; }
A porte poser-membrane id=porte titre=porte x=100 y=700 largeur=900 hauteur=600 >/dev/null; sleep 2
b=$(A porte lire | python3 -c 'import json,sys
for n in json.load(sys.stdin)["noeuds"]:
    if n["id"]=="porte": b=n["boite"]; print(b["x"],b["y"],b["largeur"],b["hauteur"])')
prendre() { A touche f; sleep 1; read -r x y <<< "$(A viser $b centre | tail -1)"; A clic "$x" "$y"; sleep 1; }
a_ecrit() { grep -aqs "$1" "$D"/a/state/glucose/brouillons/*.glucose; }
prendre; palette A "entrer dans la membrane"
A languette creer && { sleep 0.5; A presser; sleep 0.2; A relacher; sleep 1.5; }
texte A 960 400 secretun; sleep 1.5; juge "$(attendre a_ecrit secretun)" "A écrit dans son rideau"
A capture "$D/a-secretun.png"; A touche Escape; sleep 0.5; A touche Escape; sleep 3

couper; sleep 2
prendre; A touche Delete; sleep 1; A capture "$D/a-retiree.png"
A ctrl z; sleep 1.5; A capture "$D/a-rendue.png"
prendre; palette A "entrer dans la membrane"
A languette ouvrir && { sleep 0.5; A presser; sleep 0.2; A relacher; sleep 1.5; }
texte A 960 700 secretdeux; sleep 1.5; juge "$(attendre a_ecrit secretdeux)" "A y écrit sans réseau"
A capture "$D/a-secretdeux.png"; A touche Escape; sleep 0.5; A touche Escape; sleep 1
texte B 300 950 debob
if [ -n "$APRES" ]; then arreter_a; EXA=$APRES; demarrer A a2; attendre vit A >/dev/null; sleep 3; fi
relais; juge "$(attendre lit A debob)" "le réseau revient : A lit ce que B a écrit"; sleep 6
A porte poser-texte id=fin fin >/dev/null; sleep 4
juge "$(b_ecrit fin && echo oui || echo non)" "B reçoit encore"
juge "$(b_ecrit secret && echo non || echo oui)" "rien du rideau de A chez B"
A touche f; sleep 1; A capture "$D/a-fin.png"; B touche f; sleep 1; B capture "$D/b-fin.png"
prendre; palette A "entrer dans la membrane"
A languette ouvrir && { sleep 0.5; A presser; sleep 0.2; A relacher; sleep 1.5; }
A capture "$D/a-rideau.png"
grep -h "canevas partagé : revenu" "$D"/a*/sortie.txt
exit $faux
