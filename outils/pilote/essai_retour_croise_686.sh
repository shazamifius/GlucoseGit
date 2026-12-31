#!/usr/bin/env bash
# **Ouvrir un autre canevas partagé pendant que le premier revient** (fiche 686, B) : trois vrais Glucose. A partage un canevas, C un
# autre ; B a rejoint les deux, puis s'absente. A et C posent chacun `NOMBRE` textes. B revient, processeur ralenti, sur le second, et
# ouvre le premier sans attendre. Le premier ne doit pas prendre pour lui le retour du second : chacun retrouve tout, personne ne perd rien.
#
#   GLUCOSE_EXE=<binaire> bash outils/pilote/essai_retour_croise_686.sh <dossier>
#
# Lance son relais local (`PORT`, 8861). `PART=100%` : sans brider. Attend que chaque moment arrive, jamais une durée fixe.
set -u
D=$(realpath -m "$1"); ICI=$(cd "$(dirname "$0")" && pwd); PORT=${PORT:-8861}; RELAIS=http://127.0.0.1:$PORT; N=${NOMBRE:-250}
EX=${EXEMPLES:-$ICI/../../target/debug/examples}; export GLUCOSE_EXE
[ -e "$D" ] && { echo "$D existe déjà : un dossier neuf" >&2; exit 2; }
mkdir -p "$D"
A() { PILOTE_ETAT=/tmp/glucose-pilote-croise-$PORT-a bash "$ICI/piloter.sh" "$@"; }
B() { PILOTE_ETAT=/tmp/glucose-pilote-croise-$PORT-b bash "$ICI/piloter.sh" "$@"; }
C() { PILOTE_ETAT=/tmp/glucose-pilote-croise-$PORT-c bash "$ICI/piloter.sh" "$@"; }
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 120); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
vit() { local c; c=$(cat "/tmp/glucose-pilote-croise-$PORT-${1,,}/compo") && [ -S "$c/glucose-agents.sock" ] && "$1" porte lire >/dev/null 2>&1; }
texte() { "$1" touche t; sleep 0.4; "$1" clic "$2" "$3"; sleep 0.8; "$1" taper "$4"; "$1" touche Escape; sleep 0.4; "$1" touche Escape; }
collaborer() { "$1" ctrlmaj p; sleep 0.8; "$1" taper collaborer; sleep 0.8; "$1" touche Return; sleep 1.5
  for _ in $(seq 1 "$2"); do "$1" touche Tab; sleep 0.3; done; "$1" touche Return; }
demarrer() { "$1" demarrer "$D/${1,,}" "$D/$2" GLUCOSE_RELAIS="$RELAIS" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part >/dev/null; }
# Ce que porte un document : celui de A et de C est leur brouillon, ceux de B ont un nom.
sien() { ls -t "$D/$1"/state/glucose/brouillons/*.glucose | head -1; }
noeuds() { cp "$1" "$D/copie.$2" && "$EX/dire_les_noeuds" "$D/copie.$2" > "$D/noeuds.$2"; }
porte() { noeuds "$1" "$2" && grep -q "$3" "$D/noeuds.$2"; }
trap 'exit 143' TERM INT
LA=; trap 'A arreter; B arreter; C arreter; kill $LA; pkill -s "$(cat "$D/relais.pid")"' EXIT
setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --inspector-port "$(($3 + 1000))" --persist-to "$4"' \
  _ "$D/relais.pid" "$ICI/../porte" "$PORT" "$D/salle" > "$D/relais.txt" 2>&1 &
for _ in $(seq 60); do curl -s -m1 -o /dev/null "$RELAIS" && break; sleep 0.5; done

# L'accord des agents se retient par document : chacun en a d'abord un, né d'un texte.
naitre() { demarrer "$1" "${1,,}0"; sleep 4; texte "$1" 1790 250 ne; sleep 2; "$1" arreter; demarrer "$1" "${1,,}1"; attendre vit "$1" >/dev/null; }
naitre A & a=$!; naitre B & b=$!; naitre C & wait $a $b $!; sleep 1
partager() { "$1" porte poser-texte "$2" >/dev/null; collaborer "$1" 0; sleep 1.5; "$1" touche Return; sleep 3; "$1" presse-lire > "$D/code-$1.txt"; "$1" touche Escape; }
partager A premiere & a=$!; partager C seconde & wait $a $!
# La première fois, une question de plus : une seconde fois, y répondre appuierait sur « Quitter ».
rejoindre() { B presse-ecrire "$(cat "$D/code-$1.txt")"; collaborer B 1; sleep 1.5; B touche Return; sleep 1.5; B touche Return; sleep 1.5
  [ "$1" = A ] && { B touche Tab; sleep 0.3; B touche Return; }; sleep 4; B capture "$D/rejoint-$1.png" moitie; B touche Escape; sleep 0.5; }
dedans() { python3 -I -c 'import json,sys; sys.exit(not json.load(open(sys.argv[1]))[sys.argv[2]]["dedans"])' "$D/b/state/glucose/canevas-partages.json" "$D/b/$1.glucose" 2>/dev/null; }
dernier() { grep -q "/$1.glucose" "$D/b/state/glucose/brouillons/dernier-document.txt"; }
# Ouvrir par la palette, redemandé tant qu'une fenêtre qui vient de naître n'a pas pris les touches.
# Ce que la salle envoie est retenu jusque-là, et le second compté juste avant de lâcher : le retour du second et l'ouverture du premier partent au même instant.
ouvrir() { for _ in 1 2 3 4; do B touche Escape; B ctrl o; sleep 1; B taper "$1"; sleep 0.7; B capture "$D/ouvrir-$1.png" moitie; [ -e "$D/retenir" ] && noeuds "$D/b/second.glucose" pendant; B touche Return; rm -f "$D/retenir"; sleep 1; dernier "$1" && return; done; }
# La demande du nom tarde sur une machine occupée : on la refait tant que le fichier n'est pas né.
nommer() { for _ in 1 2 3; do B presse-ecrire "$1"; B ctrl s; sleep 2.5; B ctrl a; B ctrl v; sleep 0.5; B touche Return; sleep 2; [ -e "$1" ] && return; B touche Escape; sleep 0.5; done; }
rejoindre A; nommer "$D/b/premier.glucose"; juge "$(attendre porte "$D/b/premier.glucose" bp premiere)" "B a rejoint le canevas de A"
B ctrl n; sleep 1.5; B touche Return; sleep 2
rejoindre C; nommer "$D/b/second.glucose"; juge "$(attendre porte "$D/b/second.glucose" bs seconde)" "B a rejoint celui de C"
for c in premier second; do juge "$(attendre dedans "$c")" "B se souvient d'être dans le $c"; done
[ $faux = 0 ] || { B capture "$D/pas-jouee.png"; echo "Pas jouée : B n'a pas rejoint les deux"; exit 2; }
B arreter

export -f A C; export D ICI PORT
seq "$N" | xargs -P 6 -I{} bash -c 'A porte poser-texte id=pa{} chezA{} >/dev/null' & a=$!
seq "$N" | xargs -P 6 -I{} bash -c 'C porte poser-texte id=pc{} chezC{} >/dev/null' & wait $a $!
juge "$(attendre porte "$(sien a)" a "chezA$N")" "A a posé $N textes"; juge "$(attendre porte "$(sien c)" c "chezC$N")" "C a posé $N textes"; sleep 3

# B, dans sa propre part de processeur, revient sur le second, le dernier ouvert ; et ouvre le premier sans attendre.
u=glucose-croise-$PORT-$$; export -f B
echo 0 > "$D/retard"; touch "$D/retenir"; LIGNE=$((PORT + 1)); python3 -I "$ICI/mandataire_tard.py" "$LIGNE" "$PORT" "$D/retard" "$D/retenir" & LA=$!; sleep 0.5
systemd-run --user --scope --quiet --unit "$u" bash -c "B demarrer '$D/b' '$D/b2' GLUCOSE_RELAIS=http://127.0.0.1:$LIGNE GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part" >/dev/null 2>&1
systemctl --user set-property --runtime "$u.scope" CPUQuota="${PART:-60%}"
ouvrir premier
pendant=$(grep -c chezC "$D/noeuds.pendant")
juge "$([ "$pendant" -lt "$N" ] && echo oui)" "le second n'était pas encore revenu quand on a demandé le premier ($pendant sur $N)"
juge "$(attendre porte "$D/b/premier.glucose" bp "chezA$N")" "le premier revient avec tout ce que A a fait"
B capture "$D/premier.png" moitie; texte B 300 850 deB; juge "$(attendre porte "$(sien a)" a deB)" "A reçoit ce que B écrit ensuite"
ouvrir second
juge "$(attendre porte "$D/b/second.glucose" bs "chezC$N")" "rouvert, le second a tout ce que C a fait"; sleep 4
for c in "a bp premier" "c bs second"; do set -- $c; noeuds "$(sien "$1")" "$1"; noeuds "$D/b/$3.glucose" "$2"
  juge "$(diff "$D/noeuds.$1" "$D/noeuds.$2" > "$D/ecart-$3.txt" && echo oui)" "le $3 : les mêmes nœuds chez les deux"; done
juge "$([ "$(grep -c chezC "$D/noeuds.bp")$(grep -c chezA "$D/noeuds.bs")" = 00 ] && echo oui)" "rien d'un canevas n'est passé dans l'autre"
juge "$([ "$(grep -c chezA "$D/noeuds.a")" -ge "$N" ] && [ "$(grep -c chezC "$D/noeuds.c")" -ge "$N" ] && echo oui)" "ni A ni C n'a perdu un texte"
grep -h panicked "$D"/*[0-9]/sortie.txt | head -5; exit $faux
