#!/usr/bin/env bash
# **Un appareil lent, tué pendant qu'il écrit son retour, finit-il par ouvrir ?** (fiche 582) Deux vrais Glucose dans un canevas
# partagé. B ferme ; A pose `NOMBRE` textes (400). B revient avec un cinquième d'un seul cœur, et se fait tuer net trois fois de
# suite pendant l'écriture : au premier octet, puis de plus en plus tard. La quatrième fois, on le laisse finir : tout y est, une fois.
#
#   GLUCOSE_EXE=<binaire> bash outils/pilote/essai_absence_lente_582.sh <dossier>
#
# Lance son relais local (`PORT`, 8891). `PART=100%` : sans brider. `ECRAN_B=720x1600 ECHELLE_B=2` : B finit son retour sur un écran
# de téléphone, pour juger si le message s'y lit ; `COUPS=` (vide) ne le tue pas avant, `PART_FIN=5%` laisse le temps d'une capture.
# `RECRIRE=oui` : les textes étaient déjà là, tous à l'écran de B, et A les récrit tous ; à la fin, les images les plus longues de B
# (🐞 407 : l'image d'après le retour).
set -u
D=$1; ICI=$(cd "$(dirname "$0")" && pwd); PORT=${PORT:-8891}; RELAIS=http://127.0.0.1:$PORT; LENTE=http://127.0.0.1:$((PORT + 1))
EX=${EXEMPLES:-$ICI/../../target/debug/examples}; export GLUCOSE_EXE
rm -rf "$D"; mkdir -p "$D"
A() { PILOTE_ETAT=/tmp/glucose-pilote-lente-$PORT-a bash "$ICI/piloter.sh" "$@"; }
B() { PILOTE_ETAT=/tmp/glucose-pilote-lente-$PORT-b bash "$ICI/piloter.sh" "$@"; }
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 24); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
copie() { cp "$(ls -t "$D/${1,,}"/state/glucose/brouillons/*.glucose | head -1)" "$D/$1.copie"; }
gestes() { copie "$1" && "$EX/dire_les_gestes" "$D/$1.copie"; }
porte() { copie "$1" && "$EX/dire_les_noeuds" "$D/$1.copie" | grep -q "$2"; }
memes() { copie A; copie B; diff <("$EX/dire_les_noeuds" "$D/A.copie") <("$EX/dire_les_noeuds" "$D/B.copie") > "$D/ecart.txt" && echo oui; }
manque() { ! porte "$@"; }
vit() { local c; c=$(cat "/tmp/glucose-pilote-lente-$PORT-${1,,}/compo") && [ -S "$c/glucose-agents.sock" ] && "$1" porte lire >/dev/null 2>&1; }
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

N=${NOMBRE:-400}; export -f A; export D ICI PORT
poser() { seq "$N" | xargs -P 8 -I{} bash -c 'A porte poser-texte id=abs{} "'"$1"'{} : quelques mots, sur deux lignes, comme une vraie note." >/dev/null'; }
[ -n "${RECRIRE:-}" ] && { poser avant; juge "$(attendre porte B "avant$N")" "B a les $N textes"; B clic 960 540; B alt f; sleep 4; }
B arreter; gestes B > "$D/b-avant.txt"; poser pendant
juge "$(attendre porte A "pendant$N")" "A a posé $N textes"; sleep 3
document() { ls -t "$D"/b/state/glucose/brouillons/*.glucose | head -1; }
# B, dans sa propre part de processeur, bridée dès que Glucose vit.
bride() { local u=glucose-lente-$PORT-$1; export -f B; export GLUCOSE_EXE
  systemd-run --user --scope --quiet --unit "$u" bash -c "B demarrer '$D/b' '$D/$1' GLUCOSE_RELAIS=$LENTE GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part" >/dev/null 2>&1 &
  until pid=$(pgrep -f "^$GLUCOSE_EXE" | while read -r p; do tr '\0' '\n' < "/proc/$p/environ" 2>/dev/null | grep -q "^HOME=$D/b\$" && echo "$p"; done | head -1); [ -n "$pid" ]; do sleep 0.05; done
  systemctl --user set-property --runtime "$u.scope" CPUQuota="${PART:-20%}"; }
base=$(stat -c %s "$(document)"); plein=$((N * 110))
for k in ${COUPS-0 1 2}; do
  bride "b-tue$k"
  # Il retire d'abord ce que le retour coupé avait laissé : on ne compte qu'à partir de là. Trente secondes au plus.
  python3 -I -c 'import os, signal, sys, time
f, pid, laisse, seuil = sys.argv[1], *map(int, sys.argv[2:]); debut, tailles, propre = time.time(), [], False
while time.time() - debut < 30:
    t = os.stat(f).st_size
    if tailles[-1:] != [t]: tailles.append(t)
    propre |= t < laisse
    if propre and t > seuil: os.kill(pid, signal.SIGKILL); break
print("tué" if propre and t > seuil else "PAS TUÉ", round((time.time() - debut) * 1000), "ms après son départ ; le fichier :", min(tailles), "puis", tailles[-1], "octets")
' "$(document)" "$pid" "${laisse:-$((base + 1))}" $((base + plein * k / 3)) | tee "$D/tue$k.txt" | sed "s/^/     $((k + 1)) : /"
  juge "$(grep -q ^tué "$D/tue$k.txt" && grep -q en_cours "$D/b/state/glucose/canevas-partages.json" && echo oui)" "tué pendant l'écriture, sa promesse en cours"
  laisse=$(stat -c %s "$(document)"); B arreter >/dev/null 2>&1; sleep 0.5
done
# Ce que l'écran montre pendant ce temps : le message du retour doit s'y lire (`vue.mkv` ; `ffmpeg -i` le sépare).
# Filmé, pas photographié : une image d'un instant échappe aux captures. Le film commence quand l'écran existe.
(until B capture "$D/ecran.png" moitie; do sleep 0.1; done; B filmer "$D/vue.mkv" 40) >/dev/null 2>&1 &
[ -n "${ECRAN_B:-}" ] && export PILOTE_ECRAN=$ECRAN_B PILOTE_ECHELLE=${ECHELLE_B:-1}
PART=${PART_FIN:-${PART:-20%}}
bride b-fin; debut=$(date +%s%N); juge "$(for _ in 1 2 3; do [ "$(attendre porte B "pendant$N")" = oui ] && { echo oui; break; }; done)" "la quatrième fois, il ouvre et a tout"
touch "$D/fini"; echo "     en $(( ($(date +%s%N) - debut) / 1000000 )) ms"; sleep 4; juge "$(memes)" "les mêmes nœuds chez les deux"
gestes B > "$D/b-apres.txt"; gagnes=$(($(wc -l < "$D/b-apres.txt") - $(wc -l < "$D/b-avant.txt")))
juge "$([ "$gagnes" = "$N" ] && echo oui)" "$gagnes gestes de plus pour $N posés : ni trou, ni double"
juge "$([ "$(grep -c en_cours "$D/b/state/glucose/canevas-partages.json")" = 0 ] && echo oui)" "plus aucune promesse en cours"
[ -n "${RECRIRE:-}" ] && grep -h 'frame #' "$D/b-fin/sortie.txt" | sed -E 's/.*total=([0-9.]+).*/\1 &/' | sort -rn | head -4 | cut -c1-400
grep -hoE "image[^,]*[0-9]+ ms" "$D/b-fin/sortie.txt" | tail -2; grep -h "panicked" "$D"/*[0-9]/sortie.txt "$D/b-fin/sortie.txt" | head -5; exit $faux
