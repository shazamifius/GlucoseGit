#!/usr/bin/env bash
# **Un canevas partagé par une version d'avant revient seul** (🐞 270, fiche 530) : son souvenir n'a pas de trace, le contenu
# décide. Une COPIE d'un document est partagée par `AVANT` dans une salle d'essai, puis rouverte par `GLUCOSE_EXE`.
#
#   AVANT=<glucose de la 26> GLUCOSE_EXE=<binaire> bash outils/pilote/essai_revient_seul_270.sh <dossier> <document>
#
# Lance et coupe un relais local (port 8795), sans rien envoyer ailleurs. **La copie et la salle s'effacent en sortant.**
set -u
D=$1; ICI=$(cd "$(dirname "$0")" && pwd); PORT=8795; RELAIS=http://127.0.0.1:$PORT
export GLUCOSE_EXE
rm -rf "$D"; mkdir -p "$D"
A() { PILOTE_ETAT=/tmp/glucose-pilote-grand-a bash "$ICI/piloter.sh" "$@"; }
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 40); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
lit() { "$1" porte lire cherche="$2" 2>/dev/null | grep -q "\"passage\"[^}]*$2"; }
vit() { local c; c=$(cat "/tmp/glucose-pilote-grand-${1,,}/compo") && [ -S "$c/glucose-agents.sock" ] && "$1" porte lire >/dev/null 2>&1; }
collaborer() { "$1" ctrlmaj p; sleep 0.8; "$1" taper collaborer; sleep 0.8; "$1" touche Return; sleep 1.5
  for _ in $(seq 1 "$2"); do "$1" touche Tab; sleep 0.3; done; "$1" touche Return; }
demarrer() { "$1" demarrer "$D/${1,,}" "$D/$2" GLUCOSE_RELAIS="$RELAIS" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part >/dev/null; }
arreter_a() { local p; for p in $(pgrep -f -- "glucose-desktop|$GLUCOSE_EXE"); do
  tr '\0' '\n' < "/proc/$p/environ" 2>/dev/null | grep -qx "HOME=$D/a" && kill -TERM "$p"; done; sleep 4; A arreter; }
# Le relais dans sa propre session : le couper ne touche que lui.
relais() { setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --inspector-port "$(($3 + 1000))" --persist-to "$4"' \
    _ "$D/relais.pid" "$ICI/../porte" "$PORT" "$D/salle" > "$D/relais.txt" 2>&1 &
  for _ in $(seq 60); do curl -s -m1 -o /dev/null "$RELAIS" && return; sleep 0.5; done; }
couper() { pkill -s "$(cat "$D/relais.pid")"; sleep 1.5; }
trap 'A arreter; couper; rm -rf "$D/a" "$D/salle"' EXIT
compter() { A porte lire niveau=plan | python3 -c 'import json,sys; print(sum(1 for _ in json.load(sys.stdin)["noeuds"]))'; }
lance() { GLUCOSE_EXE=$1 demarrer A "$2"; attendre vit A >/dev/null; }
mkdir -p "$D/a/state/glucose/brouillons"; cp -- "$2" "$D/a/state/glucose/brouillons/1766000000000-1-0.glucose"
relais; NEUF=$GLUCOSE_EXE
lance "$AVANT" a1; sleep 8; avant=$(compter)
collaborer A 0; sleep 2; A touche Return; sleep "${ENVOI:-40}"
souvenirs="$D/a/state/glucose/canevas-partages.json"
juge "$([ -s "$souvenirs" ] && ! grep -q trace "$souvenirs" && echo oui || echo non)" "partagé par la version d'avant, sans trace"
GLUCOSE_EXE=$AVANT arreter_a
lance "$NEUF" a2; sleep "${RETOUR:-40}"; apres=$(compter)
juge "$(grep -q 'canevas partagé : revenu' "$D/a2/sortie.txt" && echo oui || echo non)" "il est revenu seul dans sa salle"
juge "$([ "$avant" = "$apres" ] && echo oui || echo non)" "mêmes membranes ($avant, puis $apres)"
grep -h "canevas partagé" "$D"/a?/sortie.txt | tail -5
python3 -c 'import json,sys
for s in json.load(open(sys.argv[1])).values(): print({k: v for k, v in s.items() if k != "code"})' "$souvenirs"
exit $faux
