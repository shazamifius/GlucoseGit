#!/usr/bin/env bash
# **Un `Ctrl+Z` vaut pour tous, ou pour personne** (🐞 392, fiche 603) : deux vrais Glucose dans un canevas partagé.
# A ouvre un onglet et y pose une membrane ; B y fait un rideau personnel et y écrit « motsecret ». A remonte dans la Time Machine
# avant l'onglet : la membrane revient chez B, dans le premier onglet. A fait `Ctrl+Z`, et la
# réponse de la salle traîne (`mandataire_tard.py`) ; pendant ce temps B ouvre son rideau à tous. À la fin, la membrane est au même endroit chez les deux, une seule fois.
#
#   GLUCOSE_EXE=<binaire> bash outils/pilote/essai_ecartee_392.sh <dossier>
#
# Lance son relais local (`PORT`, 8811, et 8812 pour la ligne lente).
set -u
D=$1; ICI=$(cd "$(dirname "$0")" && pwd); PORT=${PORT:-8811}; RELAIS=http://127.0.0.1:$PORT
export GLUCOSE_EXE
rm -rf "$D"; mkdir -p "$D"
A() { GLUCOSE_EXE=${EXE_A:-$GLUCOSE_EXE} PILOTE_ETAT=/tmp/glucose-pilote-392-$PORT-a bash "$ICI/piloter.sh" "$@"; }
B() { GLUCOSE_EXE=${EXE_B:-$GLUCOSE_EXE} PILOTE_ETAT=/tmp/glucose-pilote-392-$PORT-b bash "$ICI/piloter.sh" "$@"; }
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 24); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
# Le document et son histoire, tels que son disque les garde.
garde() { grep -aqrs "$2" "$D/${1,,}/state/glucose"; }
lit() { A porte lire cherche="$1" | grep -q "\"passage\""; }
jamais() { garde "$1" "$2" && echo non || echo oui; }
texte() { "$1" touche t; sleep 0.4; "$1" clic "$2" "$3"; sleep 0.8; "$1" taper "$4"; sleep 0.4; "$1" touche Escape; sleep 0.4; }
vit() { local c; c=$(cat "/tmp/glucose-pilote-392-$PORT-${1,,}/compo") && [ -S "$c/glucose-agents.sock" ] && "$1" porte lire >/dev/null 2>&1; }
collaborer() { "$1" ctrlmaj p; sleep 0.8; "$1" taper collaborer; sleep 0.8; "$1" touche Return; sleep 1.5
  for _ in $(seq 1 "$2"); do "$1" touche Tab; sleep 0.3; done; "$1" touche Return; }
demarrer() { local r=$RELAIS; [ "$1" = A ] && r=http://127.0.0.1:$((PORT + 1))
  "$1" demarrer "$D/${1,,}" "$D/$2" GLUCOSE_RELAIS="$r" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part >/dev/null; }
deux() { "$@" A & local p=$!; "$@" B & wait $p $!; }
trap 'exit 143' TERM INT
trap 'A arreter; B arreter; pkill -s "$(cat "$D/relais.pid")"; kill "$TARD"' EXIT
setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --inspector-port "$(($3 + 1000))" --persist-to "$4"' \
  _ "$D/relais.pid" "$ICI/../porte" "$PORT" "$D/salle" > "$D/relais.txt" 2>&1 &
for _ in $(seq 60); do curl -s -m1 -o /dev/null "$RELAIS" && break; sleep 0.5; done
echo 0 > "$D/retard"; python3 -I "$ICI/mandataire_tard.py" $((PORT + 1)) "$PORT" "$D/retard" "$D/retenir" & TARD=$!
naitre() { demarrer "$1" "${1,,}0"; sleep 4; texte "$1" 1790 250 ne; sleep 2; "$1" arreter; demarrer "$1" "${1,,}1"; attendre vit "$1" >/dev/null; }
deux naitre; sleep 1
A porte poser-texte publique >/dev/null
collaborer A 0; sleep 1.5; A touche Return; sleep 3
A presse-lire > "$D/code.txt"; A touche Escape
B presse-ecrire "$(cat "$D/code.txt")"
collaborer B 1; sleep 1.5; B touche Return; sleep 1.5; B touche Return; sleep 1.5; B touche Tab; sleep 0.3; B touche Return; sleep 4
B touche Escape; juge "$(attendre garde B publique)" "B a rejoint"

A porte ouvrir-tableau nom=Neuf > "$D/neuf.json"; T=$(grep -oE 'board-[A-Za-z0-9-]+' "$D/neuf.json" | head -1)
A porte poser-membrane tableau="$T" id=porte titre=porte x=100 y=100 largeur=900 hauteur=600 >/dev/null
juge "$(attendre garde B "$T")" "B reçoit l'onglet $T"; sleep 1
b=$(A porte lire tableau="$T" | python3 -c 'import json,sys
for n in json.load(sys.stdin)["noeuds"]:
    if n["id"]=="porte": b=n["boite"]; print(b["x"],b["y"],b["largeur"],b["hauteur"])')
palette() { "$1" ctrlmaj p; sleep 0.8; "$1" taper "$2"; sleep 0.8; "$1" touche Return; sleep 1.5; }
languette() { "$1" languette "$2" && { sleep 0.5; "$1" presser; sleep 0.2; "$1" relacher; sleep 1.5; }; }
B clic 184 61; sleep 0.8; B touche f; sleep 1
read -r x y <<< "$(B viser $b centre | tail -1)"; B clic "$x" "$y"; sleep 1
palette B "entrer dans la membrane"; languette B creer
texte B 960 400 motsecret; juge "$(attendre garde B motsecret)" "B écrit dans son rideau"; B capture "$D/b-rideau.png" moitie
B touche Escape; sleep 0.4; B touche Escape; sleep 1; juge "$(jamais A motsec)" "sa porte là, A n'en a rien"

# Chez B, un agent n'entre qu'avec l'accord de l'administrateur : on lit chaque document là où il s'écrit.
DIRE=${DIRE:-$ICI/../../target/debug/examples/dire_les_noeuds}
ou_est() { local c="$D/$1.copie"; cp "$(ls -t "$D/${1,,}"/state/glucose/brouillons/*.glucose | head -1)" "$c" && "$DIRE" "$c" | grep 'Membrane { id: "porte"' | cut -d' ' -f1 | tr '\n' ' '; }
PREMIER=main
A touche Escape; A ctrl h; sleep 1.2; A clic 20 153; sleep 0.8; A clic 220 186; sleep 4
juge "$([[ $(ou_est A) == *$PREMIER* ]] && echo oui || echo non)" "la membrane revenue de B est chez A, dans le premier onglet"
A capture "$D/a-avant.png" moitie; B touche Escape; B clic 60 61; sleep 1
b=$(A porte lire tableau=main | python3 -c 'import json,sys
for n in json.load(sys.stdin)["noeuds"]:
    if n["id"]=="porte": b=n["boite"]; print(b["x"],b["y"],b["largeur"],b["hauteur"])')
B touche f; sleep 1; read -r x y <<< "$(B viser $b centre | tail -1)"; B clic "$x" "$y"; sleep 1
palette B "entrer dans la membrane"; languette B ouvrir; B capture "$D/b-dedans.png" moitie
touch "$D/retenir"; A touche Escape; A aller 900 500; A ctrl z; sleep 2; A capture "$D/a-defait.png" moitie
B languette partager > /dev/null 2>&1 || languette B ouvrir; languette B partager; B touche Tab; sleep 0.3; B touche Return; sleep 3
juge "$(jamais A motsec)" "B ouvre son rideau pendant que A n'entend plus rien"
rm "$D/retenir"; juge "$(attendre garde A motsec)" "tout arrive chez A d'un coup"; sleep "${ATTENTE:-6}"
A capture "$D/a-fin.png" moitie; B capture "$D/b-fin.png" moitie
a=$(ou_est A); b=$(ou_est B); echo "la membrane, chez A : $a; chez B : $b"
juge "$([ "$a" = "$b" ] && echo oui || echo non)" "les deux écrans disent la même chose"
juge "$([ "$(wc -w <<< "$b")" = 1 ] && echo oui || echo non)" "la membrane n'est qu'une fois chez B"
A porte poser-texte tableau=main id=fin finfin > /dev/null; juge "$(attendre garde B finfin)" "les deux se parlent toujours"
juge "$(attendre garde B motsec)" "le mot de B est toujours chez lui"
grep -h "retenu un envoi\|panicked\|empreinte\|diff[èe]re" "$D"/*1/sortie.txt | head -5
exit $faux
