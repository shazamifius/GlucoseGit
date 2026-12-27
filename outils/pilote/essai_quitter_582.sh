#!/usr/bin/env bash
# **« Quitter », puis « Rejoindre » avec son code : ce qu'on y retrouve** (fiche 582, 🐞 402). Deux vrais Glucose dans un canevas partagé.
# B y a un rideau personnel (« secretun »), un jalon, une note, un texte que tous ont (« chezlesdeux »). Son envoi traîne, il écrit
# « pasparti » et quitte aussitôt ; il écrit encore « apresquitter ». Puis il rejoint par le code, au lieu de « Revenir dans sa salle ».
# Glucose lui dit combien de gestes partiront, et il y revient avec ce document : tout y est encore, A reçoit les deux textes, et
# jamais le rideau. Dit, mot par mot, ce que porte chaque document de B.
#
#   GLUCOSE_EXE=<binaire> bash outils/pilote/essai_quitter_582.sh <dossier>
#
# `APART=1` : il choisit « L'ouvrir à part », et « Ne pas enregistrer » l'ancien ; avec `GARDER=1`, il l'enregistre. Lance son relais local (`PORT`, 8861 ; 8862, la ligne
# lente de B) : les deux façons se jouent en même temps, chacune son port. Regarder les captures `b-*.png`.
set -u
D=$1; ICI=$(cd "$(dirname "$0")" && pwd); PORT=${PORT:-8861}; RELAIS=http://127.0.0.1:$PORT; LENTE=http://127.0.0.1:$((PORT + 1))
EX=${EXEMPLES:-$ICI/../../target/debug/examples}; export GLUCOSE_EXE
rm -rf "$D"; mkdir -p "$D"
A() { PILOTE_ETAT=/tmp/glucose-pilote-quitter-$PORT-a bash "$ICI/piloter.sh" "$@"; }
B() { PILOTE_ETAT=/tmp/glucose-pilote-quitter-$PORT-b bash "$ICI/piloter.sh" "$@"; }
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 24); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
copie() { cp "$(ls -t "$D/${1,,}"/state/glucose/brouillons/*.glucose | head -1)" "$D/$1.copie"; }
gestes() { copie "$1" && "$EX/dire_les_gestes" "$D/$1.copie"; }
porte() { copie "$1" && "$EX/dire_les_noeuds" "$D/$1.copie" | grep -q "$2"; }
manque() { ! porte "$@"; }
vit() { local c; c=$(cat "/tmp/glucose-pilote-quitter-$PORT-${1,,}/compo") && [ -S "$c/glucose-agents.sock" ] && "$1" porte lire >/dev/null 2>&1; }
collaborer() { "$1" ctrlmaj p; sleep 0.8; "$1" taper collaborer; sleep 0.8; "$1" touche Return; sleep 1.5
  for _ in $(seq 1 "$2"); do "$1" touche Tab; sleep 0.3; done; "$1" touche Return; }
demarrer() { local r=$RELAIS; [ "$1" = B ] && r=$LENTE
  "$1" demarrer "$D/${1,,}" "$D/$2" GLUCOSE_RELAIS="$r" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part >/dev/null; }
naitre() { demarrer "$1" "${1,,}0"; sleep 4; "$1" touche t; sleep 0.4; "$1" clic 1790 250; sleep 0.8; "$1" taper ne; sleep 0.4
  "$1" touche Escape; sleep 2; "$1" arreter; demarrer "$1" "${1,,}1"; attendre vit "$1" >/dev/null; }
trap 'exit 143' TERM INT
trap 'A arreter; B arreter; pkill -s "$(cat "$D/relais.pid")"; kill "$TARD"' EXIT
setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --inspector-port "$(($3 + 1000))" --persist-to "$4"' \
  _ "$D/relais.pid" "$ICI/../porte" "$PORT" "$D/salle" > "$D/relais.txt" 2>&1 &
for _ in $(seq 60); do curl -s -m1 -o /dev/null "$RELAIS" && break; sleep 0.5; done
echo 0 > "$D/retard"; python3 -I "$ICI/mandataire_tard.py" $((PORT + 1)) "$PORT" "$D/retard" & TARD=$!
naitre A & p=$!; naitre B & wait $p $!; sleep 1
A porte poser-texte publique >/dev/null
collaborer A 0; sleep 1.5; A touche Return; sleep 3; A presse-lire > "$D/code.txt"; A touche Escape
B presse-ecrire "$(cat "$D/code.txt")"
collaborer B 1; sleep 1.5; B touche Return; sleep 1.5; B touche Return; sleep 1.5; B touche Tab; sleep 0.3; B touche Return; sleep 4
B touche Escape; juge "$(attendre porte B publique)" "B a rejoint"; sleep 2

texte() { "$1" touche t; sleep 0.4; "$1" clic "$2" "$3"; sleep 0.8; "$1" taper "$4"; "$1" touche Escape; sleep 0.4; "$1" touche Escape; sleep 0.4; }
palette() { "$1" ctrlmaj p; sleep 0.8; "$1" taper "$2"; sleep 0.8; "$1" touche Return; sleep 1.5; }
A porte poser-membrane id=porte titre=porte x=100 y=700 largeur=900 hauteur=600 >/dev/null; attendre porte B '"porte"' >/dev/null
b=$(A porte lire | python3 -c 'import json,sys
for n in json.load(sys.stdin)["noeuds"]:
    if n["id"]=="porte": b=n["boite"]; print(b["x"],b["y"],b["largeur"],b["hauteur"])')
B touche f; sleep 1; read -r x y <<< "$(B viser $b centre | tail -1)"; B clic "$x" "$y"; sleep 1
palette B "entrer dans la membrane"; B languette creer && { sleep 0.5; B presser; sleep 0.2; B relacher; sleep 1.5; }
texte B 960 400 secretun; B capture "$D/b-rideau.png" moitie; B touche Escape; sleep 0.5; B touche Escape; sleep 1
texte B 300 900 chezlesdeux
juge "$(attendre porte A chezlesdeux)" "A a le texte commun"
B ctrl h; sleep 1.5; B clic 162 265; sleep 0.8; B taper monjalon; B touche Return; sleep 1
B clic 60 153; sleep 1; B clic 162 313; sleep 0.8; B taper manote; B touche Return; sleep 1; B capture "$D/b-jalon.png" moitie
B clic 70 186; sleep 1; B ctrl h; sleep 0.8
echo 30 > "$D/retard"; texte B 1300 900 pasparti
palette B collaborer; B capture "$D/b-avant-quitter.png" moitie; for _ in $(seq "${RANG:-0}"); do B touche Tab; sleep 0.3; done; B touche Return; sleep 1.5; B capture "$D/b-quitte.png" moitie; B touche Escape; sleep 0.5
juge "$(manque A pasparti && echo oui)" "« pasparti » n'est pas arrivé chez A"
texte B 1000 950 apresquitter; echo 0 > "$D/retard"; sleep 2
juge "$(manque A apresquitter && echo oui)" "« apresquitter » reste chez B"
ls "$D/b/state/glucose/brouillons" > "$D/avant.txt"; cp -r "$D/b/state/glucose" "$D/etat-avant"

collaborer B 1; sleep 1.5; B capture "$D/b-code.png" moitie; B touche Return; sleep 1.5; B capture "$D/b-question.png" moitie
if [ -z "${APART:-}" ]; then
  B touche Return; sleep 5; B touche Escape; sleep 1; B capture "$D/b-revenu.png" moitie
  juge "$(attendre porte A pasparti)" "A reçoit « pasparti »"; juge "$(attendre porte A apresquitter)" "A reçoit « apresquitter »"
  juge "$(manque A secretun && echo oui)" "le rideau personnel n'arrive pas chez A"
  for m in publique chezlesdeux secretun pasparti apresquitter; do juge "$(attendre porte B $m)" "le document de B porte « $m »"; done
  for m in monjalon manote; do juge "$(grep -aq $m "$D/B.copie" && echo oui)" "le document de B porte « $m »"; done
  juge "$([ "$(ls "$D/b/state/glucose/brouillons" | grep -c 'glucose$')" = "$(grep -c 'glucose$' "$D/avant.txt")" ] && echo oui)" "B n'a pas de second document"
else
  B touche Tab; sleep 0.3; B touche Return; sleep 1.5; B capture "$D/b-efface.png" moitie
  # La réponse à l'ancien document : `GARDER=1` l'enregistre, sinon « Ne pas enregistrer ».
  [ -n "${GARDER:-}" ] || { B touche Tab; sleep 0.3; }; B touche Return; sleep 2; B capture "$D/b-reponse.png" moitie
  [ -z "${GARDER:-}" ] || { B taper ancien; B touche Return; }; sleep 5; B touche Escape; sleep 1; B capture "$D/b-revenu.png" moitie
fi
B ctrl h; sleep 1.5; B capture "$D/b-machine.png" moitie; B ctrl h
echo "les documents de B, et ce que chacun porte :"
find "$D/b" -name '*.glucose' -size +0 | while read -r f; do cp "$f" "$D/un.copie"
  echo "  ${f#"$D/b/"} : $("$EX/dire_les_gestes" "$D/un.copie" 2>/dev/null | wc -l) gestes"
  "$EX/dire_les_noeuds" "$D/un.copie" > "$D/noeuds.txt" 2>/dev/null
  for m in publique chezlesdeux secretun pasparti apresquitter; do grep -q "$m" "$D/noeuds.txt" && echo "     porte $m" || echo "     n'a pas $m"; done
  for m in monjalon manote; do grep -aq "$m" "$D/un.copie" && echo "     porte $m" || echo "     n'a pas $m"; done
done
grep -h "panicked" "$D"/*[0-9]/sortie.txt | head -5; exit $faux
