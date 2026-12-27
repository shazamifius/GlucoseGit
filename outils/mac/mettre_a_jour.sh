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
python3 -m http.server 8765 --bind 127.0.0.1 --directory "$SERVI" > "$VU/serveur.txt" 2>&1 & SERVEUR=$!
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

# Venue d'internet, puis acceptée dans les Réglages : la marque du système le dit, et il surveille qui change cette application.
dire "## Venue d'internet, et acceptée"
installer; xattr -w com.apple.quarantine "00c1;$(printf %x "$(date +%s)");Safari;$(uuidgen)" "$A"
borne 15 open "$A" > "$VU/acceptee.txt" 2>&1; sleep 15; capture acceptee
if pgrep -f "$A/Contents/MacOS/" > /dev/null; then
  # Ouverte, elle cherche et pose la suivante d'elle-même.
  for _ in $(seq 30); do [ "$(version)" = "Glucose $VN1" ] && break; sleep 3; done; capture acceptee-apres
  suivante acceptee "ouverte, d'elle-même"
else
  dire "- pas jouable ici : le système ne l'ouvre pas sans les Réglages, voir la capture"
fi
exit $RATE
