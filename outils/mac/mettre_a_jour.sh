#!/usr/bin/env bash
# **La version N devient N+1 toute seule, sur un Mac** : `mettre_a_jour.sh <N.zip> <dossier servi> <VN> <VN1> <dossier neuf>`.
# Le dossier servi porte `latest.json` et la suivante, signée par la clé d'essai que N attend. Glucose se lance par `open`, comme
# d'un double-clic : c'est lui, et non ce script, que macOS voit changer une application. À lancer sur une machine qu'on jette.
set -u
N=$1; SERVI=$2; VN=$3; VN1=$4; D=$5; VU=$D/vu; mkdir -p "$VU"
[ "${GITHUB_ACTIONS:-}" = true ] || { echo "refus : cette épreuve remplace /Applications/Glucose.app"; exit 2; }
R=${GITHUB_STEP_SUMMARY:-$VU/resume.md}; RATE=0; A=/Applications/Glucose.app; P=$A/Contents/MacOS/glucose
dire() { echo "$*" | tee -a "$R"; }
juger() { if [ "$1" = 0 ]; then dire "- **oui** : $2"; else dire "- **NON** : $2"; RATE=1; fi; }
capture() { screencapture -x -C "$VU/$1.png" && sips -Z 1400 "$VU/$1.png" > /dev/null; }
borne() { local s=$1; shift; perl -e 'alarm shift; exec @ARGV' "$s" "$@"; }
installer() { pkill -f "$A/Contents/MacOS/"; sleep 2; rm -rf "$A"; ditto -x -k "$N" /Applications; }
version() { "$P" --version 2> /dev/null; }
# Glucose lancé par le système, avec ces mots, et ce qu'il écrit.
par_open() { local ou=$1; shift; borne 150 open -W -n --stdout "$VU/$ou.txt" --stderr "$VU/$ou.txt" "$A" --args "$@"; capture "$ou"; dire "- ce qu'il dit : $(tail -3 "$VU/$ou.txt" | tr '\n' ' ')"; }
# `python3 -m http.server` cherche le nom de la machine sur le réseau, et macOS demande s'il en a le droit, par-dessus la question de Glucose.
python3 -c 'import functools, http.server, socketserver, sys
socketserver.TCPServer.allow_reuse_address = True
sert = functools.partial(http.server.SimpleHTTPRequestHandler, directory=sys.argv[1])
socketserver.ThreadingTCPServer(("127.0.0.1", 8765), sert).serve_forever()' "$SERVI" > "$VU/serveur.txt" 2>&1 & SERVEUR=$!
trap 'kill $SERVEUR; pkill -f "$A/Contents/MacOS/"' EXIT
for _ in $(seq 50); do curl -sf -o /dev/null http://127.0.0.1:8765/latest.json && break; sleep 0.2; done

dire "# La mise à jour, $(sw_vers -productVersion), $(uname -m)"
installer; [ "$(version)" = "Glucose $VN" ]; juger $? "$VN est dans Applications"
Z=$SERVI/Glucose_${VN1}_mac.zip; cp "$Z" "$D/bon.zip"; printf x >> "$Z"
par_open alteree --mettre-a-jour
[ "$(version)" = "Glucose $VN" ]; juger $? "une archive altérée est refusée, rien ne change"
grep -qi signature "$VU/alteree.txt"; juger $? "et pour sa signature"
cp "$D/bon.zip" "$Z"

suivante() { # <nom> <comment>
  [ "$(version)" = "Glucose $VN1" ]; juger $? "$2 : elle est passée à $VN1"
  codesign --verify --strict "$A" 2>> "$R"; juger $? "$2 : sa signature est entière"
  [ -z "$(find /Applications -maxdepth 1 -name '.Glucose-*')" ]; juger $? "$2 : rien ne reste à côté"
  borne 15 open "$A" > "$VU/$1-ouvre.txt" 2>&1; sleep 12; capture "$1-ouvre"
  pgrep -f "$A/Contents/MacOS/" > /dev/null; juger $? "$2 : la suivante s'ouvre"; }
dire "## À la demande"; par_open demande --mettre-a-jour; suivante demande "à la demande"

# Venue d'internet, acceptée dans les Réglages, puis glissée dans Applications par le Finder, le seul geste qui compte : sans lui,
# le système l'ouvre depuis une copie cachée, et Glucose demande seulement qu'on l'y glisse. La marque se lit avant et après ; si le
# Finder n'obéit pas ici, elle s'écrit à la main, et la réponse le dit.
dire "## Venue d'internet, acceptée, et glissée dans Applications"
pkill -f "$A/Contents/MacOS/"; sleep 2; rm -rf "$A"; T=$HOME/Downloads; mkdir -p "$T"; rm -rf "$T/Glucose.app"; ditto -x -k "$N" "$T"
xattr -w com.apple.quarantine "00c1;$(printf %x "$(date +%s)");Safari;$(uuidgen)" "$T/Glucose.app"
marque() { xattr -p com.apple.quarantine "$1" 2>&1 | cut -c1-60; }
dire "- la marque avant : $(marque "$T/Glucose.app")"
borne 60 osascript -e 'on run a' -e 'tell application "Finder" to move (POSIX file (item 1 of a) as alias) to (POSIX file "/Applications/" as alias)' \
  -e 'end run' "$T/Glucose.app" > "$VU/finder.txt" 2>&1
if [ ! -d "$A" ]; then
  dire "- le Finder n'a pas obéi ici ($(tail -1 "$VU/finder.txt" | cut -c1-120)) : la marque est écrite à la main"
  ditto "$T/Glucose.app" "$A"; xattr -w com.apple.quarantine "01c1;$(printf %x "$(date +%s)");Safari;$(uuidgen)" "$A"
fi
dire "- la marque après : $(marque "$A")"
# Un Finder conduit par un script déplace l'application sans poser le drapeau du vrai glisser (0100, « ne pas ouvrir d'une copie
# cachée »), lu le 27/12 sur les trois Mac. On le pose, et la réponse le dit : ce geste-là, seule une main le prouve.
if [ "$(( 0x$(marque "$A" | cut -d';' -f1) & 0x100 ))" = 0 ]; then
  xattr -w com.apple.quarantine "01c1;$(marque "$A" | cut -d';' -f2-)" "$A"
  dire "- le Finder n'a pas posé la marque du glisser à la main : elle est écrite ($(marque "$A"))"
fi
borne 15 open "$A" > "$VU/acceptee.txt" 2>&1; sleep 15; capture acceptee
if pgrep -f "$A/Contents/MacOS/" > /dev/null; then
  # Glucose ne pose jamais rien sans un oui. Le `pkill` d'avant lui fait poser sa question par le système, avant sa fenêtre.
  swift "$(dirname "$0")/oui.swift" | tee -a "$R"; juger "${PIPESTATUS[0]}" "elle propose la suivante, et on répond oui"
  # Qui a tardé, Glucose ou macOS ? L'heure où chacun s'est lancé, et les premiers mots du programme qui montre la question.
  dire "- lancés : $(ps -axo lstart=,comm= | grep -E 'UserNotificationCenter|Contents/MacOS/glucose' | tr -s ' ' | tr '\n' ';')"
  log show --last 6m --style compact --predicate 'process == "UserNotificationCenter" OR process BEGINSWITH "glucose"' 2>/dev/null | grep -avE "Retrieve User|activating connection" | tail -2000 > "$VU/qui-tarde.txt"
  for _ in $(seq 30); do [ "$(version)" = "Glucose $VN1" ] && break; sleep 3; done; sleep 10; capture acceptee-apres
  pgrep -f "$A/Contents/MacOS/" > /dev/null; juger $? "ouverte, sur un oui : elle se relance seule"
  suivante acceptee "ouverte, sur un oui"
else
  ailleurs=$(pgrep -fl 'Contents/MacOS/glucose' | head -1)
  juger 1 "elle s'ouvre depuis Applications (${ailleurs:-pas ouverte}), voir la capture"
fi
exit $RATE
