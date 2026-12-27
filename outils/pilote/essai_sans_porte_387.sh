#!/usr/bin/env bash
# **Un rideau personnel qui a perdu sa porte garde son secret** (🐞 387, fiche 603) : deux vrais Glucose dans un canevas partagé.
# A ouvre un onglet et y pose une membrane ; B y fait un rideau personnel et y écrit « motsecret ». A remonte dans la Time Machine
# avant l'onglet, puis revient après, pendant que l'envoi de B traîne (`mandataire_tard.py`). Le rideau de B devient un onglet : il
# s'ouvre, il y écrit « suitesecret », le renomme « nomsecret », ferme Glucose, le rouvre, y écrit « loinsecret ». Rien chez A.
#
#   GLUCOSE_EXE=<binaire> bash outils/pilote/essai_sans_porte_387.sh <dossier>
#
# Lance son relais local (`PORT`, 8801, et 8802 pour la ligne lente).
set -u
D=$1; ICI=$(cd "$(dirname "$0")" && pwd); PORT=${PORT:-8801}; RELAIS=http://127.0.0.1:$PORT
export GLUCOSE_EXE
rm -rf "$D"; mkdir -p "$D"
A() { PILOTE_ETAT=/tmp/glucose-pilote-387-a bash "$ICI/piloter.sh" "$@"; }
B() { PILOTE_ETAT=/tmp/glucose-pilote-387-b bash "$ICI/piloter.sh" "$@"; }
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 24); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
# Le document et son histoire, tels que son disque les garde.
garde() { grep -aqrs "$2" "$D/${1,,}/state/glucose"; }
lit() { A porte lire cherche="$1" | grep -q "\"passage\""; }
jamais() { garde "$1" "$2" && echo non || echo oui; }
texte() { "$1" touche t; sleep 0.4; "$1" clic "$2" "$3"; sleep 0.8; "$1" taper "$4"; sleep 0.4; "$1" touche Escape; sleep 0.4; }
vit() { local c; c=$(cat "/tmp/glucose-pilote-387-${1,,}/compo") && [ -S "$c/glucose-agents.sock" ] && "$1" porte lire >/dev/null 2>&1; }
collaborer() { "$1" ctrlmaj p; sleep 0.8; "$1" taper collaborer; sleep 0.8; "$1" touche Return; sleep 1.5
  for _ in $(seq 1 "$2"); do "$1" touche Tab; sleep 0.3; done; "$1" touche Return; }
demarrer() { local r=$RELAIS; [ "$1" = B ] && r=http://127.0.0.1:$((PORT + 1))
  "$1" demarrer "$D/${1,,}" "$D/$2" GLUCOSE_RELAIS="$r" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part >/dev/null; }
deux() { "$@" A & local p=$!; "$@" B & wait $p $!; }
trap 'exit 143' TERM INT
trap 'A arreter; B arreter; pkill -s "$(cat "$D/relais.pid")"; kill "$TARD"' EXIT
setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --inspector-port "$(($3 + 1000))" --persist-to "$4"' \
  _ "$D/relais.pid" "$ICI/../porte" "$PORT" "$D/salle" > "$D/relais.txt" 2>&1 &
for _ in $(seq 60); do curl -s -m1 -o /dev/null "$RELAIS" && break; sleep 0.5; done
echo 0 > "$D/retard"; python3 -I "$ICI/mandataire_tard.py" $((PORT + 1)) "$PORT" "$D/retard" & TARD=$!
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

# A remonte tout au début, puis revient à la veille de cette restauration, avant que la membrane reposée par B lui arrive.
echo 9 > "$D/retard"
A touche Escape; A ctrl h; sleep 1.2; A clic 20 153; sleep 0.8; A clic 220 186; sleep 2.5; B capture "$D/b-entre.png" moitie
A clic 262 153; sleep 0.8; A capture "$D/a-veille.png" moitie; A clic 220 186; sleep 2.5
A capture "$D/a-revenu.png" moitie; B capture "$D/b-apres.png" moitie; echo 0 > "$D/retard"
sleep "${ATTENTE:-8}"; B capture "$D/b-stable.png" moitie
[ -n "${ARRET:-}" ] && exit $faux

# L'onglet « Rideau », le troisième : il s'ouvre, le mot est dedans, elle y écrit et le renomme.
B touche Escape; B clic 268 61; sleep 1.2; B capture "$D/b-dedans.png" moitie
texte B 960 700 suitesecret; juge "$(attendre garde B suitesecret)" "B y écrit"
B droit 268 61; sleep 0.8; B capture "$D/b-menu.png" moitie; B clic "${RENOMMER_X:-312}" "${RENOMMER_Y:-78}"; sleep 0.8; B taper nomsecret; B touche Return; juge "$(attendre garde B nomsecret)" "B le renomme"
B aller 900 500; sleep 1.5; B capture "$D/b-renomme.png" moitie
B arreter; demarrer B b2; sleep 5; B capture "$D/b-rouvert.png" moitie
B clic 268 61; sleep 1; texte B 700 850 loinsecret; juge "$(attendre garde B loinsecret)" "rouvert, B y écrit encore"
B capture "$D/b-fin.png" moitie
A porte poser-texte tableau=main id=fin finfin > /dev/null; juge "$(attendre garde B finfin)" "les deux se parlent toujours"
B clic 60 61; sleep 1; texte B 400 900 deuxpublique; juge "$(attendre garde A deuxpub)" "ce que B écrit pour tous arrive chez A"; sleep 1
# Un mot tapé voyage lettre par lettre : son début suffit, comme « deuxpub » vient de le montrer.
for mot in motsec suitesec nomsec loinsec ici-; do juge "$(jamais A $mot)" "A n'a jamais « $mot »"; done
juge "$(attendre lit deuxpub)" "une IA chez A trouve « deuxpub »"
for mot in motsec suitesec nomsec loinsec; do juge "$(A porte lire cherche=$mot | grep -q '"passage"' && echo non || echo oui)" "une IA chez A ne trouve pas « $mot »"; done
A capture "$D/a-fin.png" moitie
grep -h "retenu un envoi\|panicked" "$D"/b1/sortie.txt "$D"/b2/sortie.txt | head -3
exit $faux
