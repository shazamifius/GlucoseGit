#!/usr/bin/env bash
# **Le bloc où l'on écrit, rangé par un autre, au téléphone, clavier ouvert** (🐞 617, fiche 755 § 1). Le téléphone (A) recule, rouvre un
# texte et y écrit ; l'agent d'un Glucose de ce poste (B) le range dans « Archives ». A continue de taper : tout est dans le même bloc,
# rien ailleurs, et `Alt+Z` ramène à la vue d'avant l'approche (613). Puis B supprime un bloc qu'A écrit : le texte continue dans un neuf.
# Efface les données de Glucose sur ce téléphone. Deux minutes. Regarder `2-range.png` (le bloc au-dessus du clavier) et `4-alt-z.png`.
#
#   GLUCOSE_TELEPHONE=… bash outils/android/essai_range_617.sh <dossier> <Glucose de ce poste>
set -u
[ $# -eq 2 ] && [ -n "${GLUCOSE_TELEPHONE:-}" ] || { sed -n '2,8p' "$0"; exit 2; }
D=$1; EXE=$2; ICI=$(cd "$(dirname "$0")" && pwd); PORT=${SALLE_PORT:-8801}; P=com.glucose.app; F=/data/data/$P/files/glucose
rm -rf "$D"; mkdir -p "$D/salle"
T() { bash "$ICI/telephone_virtuel.sh" "$@"; }
sh_() { T adb shell "$@" 2> /dev/null | tr -d '\r'; }
B() { GLUCOSE_EXE=$EXE PILOTE_ETAT=/tmp/glucose-pilote-617-tel bash "$ICI/../pilote/piloter.sh" "$@"; }
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 40); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
a_a() { sh_ "grep -aqrs '$1' $F && echo oui" | grep -q oui; }
toucher() { sh_ input tap $1 $2; }
palette() { sh_ "input keycombination 113 59 44; sleep 1.2; input text '$1'; sleep 1.2; input keyevent 66; sleep 1.8"; }

setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --inspector-port "$(($3 + 1000))" --persist-to "$4"' \
  _ "$D/relais.pid" "$ICI/../porte" "$PORT" "$D/salle" > "$D/relais.txt" 2>&1 &
trap 'B arreter > /dev/null; pkill -s "$(cat "$D/relais.pid")"; sh_ "setprop wrap.$P \"\"" > /dev/null' EXIT
trap 'exit 143' TERM INT
for _ in $(seq 60); do curl -s -m1 -o /dev/null http://127.0.0.1:$PORT && break; sleep 0.5; done

# B : un document né d'un texte (l'accord des agents se retient par document), une membrane, un canevas partagé.
b_vit() { local c; c=$(cat /tmp/glucose-pilote-617-tel/compo) && [ -S "$c/glucose-agents.sock" ] && B porte lire > /dev/null 2>&1; }
b_brouillon() { ls "$D"/b/state/glucose/brouillons/*.glucose > /dev/null 2>&1; }
b_demarre() { B demarrer "$D/b" "$D/b$1" GLUCOSE_RELAIS=http://127.0.0.1:$PORT GLUCOSE_PERF=1 > /dev/null; }
B arreter > /dev/null 2>&1; b_demarre 0; sleep 5; B touche t; sleep 0.4; B clic 1790 250; sleep 0.8; B taper ne; sleep 0.4; B touche Escape
attendre b_brouillon > /dev/null; sleep 1; B arreter > /dev/null; b_demarre 1; attendre b_vit > /dev/null
B porte poser-texte motduposte617 > /dev/null
B ctrlmaj p; sleep 0.8; B taper collaborer; sleep 0.8; B touche Return; sleep 1.5; B touche Return; sleep 1.5; B touche Return; sleep 3
code=$(B presse-lire); B touche Escape; [ -n "$code" ] || { echo "aucun code"; exit 1; }

# A : le code passe par son presse-papiers, écrit puis coupé dans un nœud.
T adb root > /dev/null; sleep 2; T adb wait-for-device; T adb logcat -G 16M
T adb reverse tcp:$PORT tcp:$PORT > /dev/null  # une salle sans https ne se rejoint que sur son propre appareil
sh_ "am force-stop $P; pm clear $P; setprop wrap.$P 'GLUCOSE_RELAIS=http://127.0.0.1:$PORT GLUCOSE_PERF=1'" > /dev/null
T adb logcat -c; sh_ am start -n $P/.MainActivity > /dev/null; sleep 7; toucher 540 1665; sleep 1
T capture "$D/a-ouvert.png"; sh_ 'input keyevent 48; sleep 0.5; input tap 540 1500'; sleep 2
sh_ "input text '$code'; sleep 0.5; input keycombination 113 29; sleep 0.3; input keycombination 113 52"; sleep 0.5
T capture "$D/b-coupe.png"; sh_ 'input keyevent 111; sleep 0.7'; palette collaborer; T capture "$D/c-collaborer.png"
sh_ 'input keyevent 61; sleep 0.3; input keyevent 66; sleep 2; input keyevent 66; sleep 2; input keyevent 66; sleep 3'
T capture "$D/d-entre.png"
juge "$(attendre a_a motduposte617)" "A a rejoint"

id_de() { B porte lire cherche="$@" | python3 -I -c 'import json, sys; n = json.load(sys.stdin)["noeuds"]; print(n[0]["id"] if n else "")'; }
# Le bloc reste choisi quand le clavier rentre : « Écrire », dans sa barre, le rouvre où que la vue l'ait laissé.
ECRIRE=${ECRIRE:-input tap 527 2105}
b_lit() { [ -n "$(id_de "$1")" ]; }
sh_ 'input keyevent 111; sleep 0.5; input keyevent 111'; sleep 1
for _ in 1 2 3; do sh_ input keycombination 113 69; sleep 0.4; done; sleep 1.5
sh_ 'input keyevent 48; sleep 0.5; input tap 540 1700; sleep 2; input text avantrange; sleep 1; input keyevent 4; sleep 1; input keyevent 4'; sleep 2.5
juge "$(attendre b_lit avantrange)" "le texte d'A est chez B"; BLOC=$(id_de avantrange); T capture "$D/0-de-loin.png"
sh_ "$ECRIRE; sleep 2.5; input keycombination 113 123; input text milieu"; sleep 1; T capture "$D/1-ecrit.png"
B porte ranger ids="$BLOC" nouveau=Archives > "$D/ranger.txt"; sleep 2; T capture "$D/2-range.png"
sh_ 'input text apres'; sleep 1.5; T capture "$D/3-suite.png"
sh_ 'input keyevent 4; sleep 1; input keyevent 4'; sleep 2
# Lu par sa porte, jamais dans les octets du fichier : il n'y garde que ce que chaque geste ajoute (« apres »), et les deux dernières
# questions ont répondu non trois fois pour un texte entier (02/01).
entier() { [ -n "$(id_de avantrangemilieuapres tableau="$ARCHIVES")" ]; }
ARCHIVES=$(grep -o '"ouvre":"[^"]*' "$D/ranger.txt" | cut -d'"' -f4)
juge "$(attendre entier)" "tout ce qu'A a tapé est dans le même bloc, chez B aussi"
sh_ input keycombination 57 54; sleep 2; T capture "$D/4-alt-z.png"

# Supprimé sous ses doigts : la suite va dans un bloc neuf, avec ce qui était déjà tapé.
sh_ 'input keyevent 48; sleep 0.5; input tap 540 1400; sleep 2; input text seconde; sleep 1; input keyevent 4; sleep 1; input keyevent 4'; sleep 2.5
juge "$(attendre b_lit seconde)" "le second texte est chez B"; BLOC=$(id_de seconde)
sh_ "$ECRIRE; sleep 2.5; input keycombination 113 123; input text encore"; sleep 1
B porte retirer ids="$BLOC" > "$D/retirer.txt"; sleep 2; T capture "$D/5-supprime.png"
sh_ 'input text toujours'; sleep 1.5; T capture "$D/6-suite.png"; sh_ 'input keyevent 4; sleep 1; input keyevent 4'; sleep 2
juge "$(attendre b_lit secondeencoretoujours)" "supprimé pendant qu'A l'écrit : rien de ce qu'il a tapé ne se perd"
T capture "$D/7-fin.png"; T adb logcat -d -s Glucose > "$D/journal.txt"; grep -i panic "$D/journal.txt" && faux=1
sh_ am force-stop $P; exit $faux
