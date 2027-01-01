#!/usr/bin/env bash
# **Revenir au téléphone après une longue absence** (🐞 407, fiche 610). Un Glucose de ce poste (B) crée le canevas, le téléphone (A) le
# rejoint, puis s'en va. B écrit N textes (400) ; A, loin de la salle, en écrit un. A revient, est tué en plein retour, revient encore.
# Tout doit être chez les deux, une seule fois ; et l'écran d'A dit ce que ses images ont coûté pendant le retour.
# Efface les données de Glucose sur ce téléphone. Environ trois minutes.
#
#   GLUCOSE_TELEPHONE=… [N=400] bash outils/android/essai_retour_407.sh <dossier> <Glucose de ce poste>
set -u
[ $# -eq 2 ] && [ -n "${GLUCOSE_TELEPHONE:-}" ] || { sed -n '2,8p' "$0"; exit 2; }
D=$1; EXE=$2; N=${N:-400}; ICI=$(cd "$(dirname "$0")" && pwd); PORT=${SALLE_PORT:-8799}; P=com.glucose.app; F=/data/data/$P/files/glucose
rm -rf "$D"; mkdir -p "$D/salle"
T() { bash "$ICI/telephone_virtuel.sh" "$@"; }
sh_() { T adb shell "$@" 2> /dev/null | tr -d '\r'; }
B() { GLUCOSE_EXE=$EXE PILOTE_ETAT=/tmp/glucose-pilote-retour-tel bash "$ICI/../pilote/piloter.sh" "$@"; }
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 40); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
b_a() { grep -aqrs "$1" "$D/b/state/glucose"; }
a_a() { sh_ "grep -aqrs '$1' $F && echo oui" | grep -q oui; }
toucher() { sh_ input tap $1 $2; }
palette() { sh_ "input keycombination 113 59 44; sleep 1.2; input text '$1'; sleep 1.2; input keyevent 66; sleep 1.8"; }

setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --inspector-port "$(($3 + 1000))" --persist-to "$4"' \
  _ "$D/relais.pid" "$ICI/../porte" "$PORT" "$D/salle" > "$D/relais.txt" 2>&1 &
trap 'B arreter > /dev/null; pkill -s "$(cat "$D/relais.pid")"; sh_ "setprop wrap.$P \"\"" > /dev/null' EXIT
trap 'exit 143' TERM INT
for _ in $(seq 60); do curl -s -m1 -o /dev/null http://127.0.0.1:$PORT && break; sleep 0.5; done

# B : un document né d'un texte (l'accord des agents se retient par document), une membrane, un canevas partagé.
b_vit() { local c; c=$(cat /tmp/glucose-pilote-retour-tel/compo) && [ -S "$c/glucose-agents.sock" ] && B porte lire > /dev/null 2>&1; }
b_brouillon() { ls "$D"/b/state/glucose/brouillons/*.glucose > /dev/null 2>&1; }
b_demarre() { B demarrer "$D/b" "$D/b$1" GLUCOSE_RELAIS=http://127.0.0.1:$PORT GLUCOSE_PERF=1 > /dev/null; }
B arreter > /dev/null 2>&1; b_demarre 0; sleep 5; B touche t; sleep 0.4; B clic 1790 250; sleep 0.8; B taper ne; sleep 0.4; B touche Escape
attendre b_brouillon > /dev/null; sleep 1; B arreter > /dev/null; b_demarre 1; attendre b_vit > /dev/null
B porte poser-texte devant > /dev/null
B ctrlmaj p; sleep 0.8; B taper collaborer; sleep 0.8; B touche Return; sleep 1.5; B touche Return; sleep 1.5; B touche Return; sleep 3
code=$(B presse-lire); B touche Escape; [ -n "$code" ] || { echo "aucun code"; exit 1; }

# A : le code passe par son presse-papiers, écrit puis coupé dans un nœud.
T adb root > /dev/null; sleep 2; T adb wait-for-device; T adb logcat -G 16M
T adb reverse tcp:$PORT tcp:$PORT > /dev/null  # une salle sans https ne se rejoint que sur son propre appareil
sh_ "am force-stop $P; pm clear $P; setprop wrap.$P 'GLUCOSE_RELAIS=http://127.0.0.1:$PORT GLUCOSE_PERF=1'" > /dev/null
T adb logcat -c; sh_ am start -n $P/.MainActivity > /dev/null; sleep 7; toucher 540 1665; sleep 1
sh_ 'input tap 540 1500; input tap 540 1500'; sleep 1; toucher 130 208; sleep 1.5
sh_ "input text '$code'; sleep 0.5; input keycombination 113 29; sleep 0.3; input keycombination 113 52"; sleep 0.5
sh_ 'input keyevent 111; sleep 0.7'; palette collaborer
sh_ 'input keyevent 61; sleep 0.3; input keyevent 66; sleep 2; input keyevent 66; sleep 2; input keyevent 66; sleep 3'
juge "$(attendre a_a devant)" "A a rejoint"

# L'absence : B écrit N textes pendant qu'A n'y est plus. Puis A, sans salle, en écrit un.
lance() { T adb logcat -c; sh_ am start -n $P/.MainActivity > /dev/null; }
dit() { T adb logcat -d -s Glucose 2> /dev/null | grep -q "$1"; }
sh_ input keyevent 111; sleep 1; sh_ am force-stop $P
for k in $(seq "$N"); do B porte poser-texte id="loin$k" "absent${k}fin" > /dev/null; done
juge "$(attendre b_a "absent${N}fin")" "B a écrit ses $N textes"
T adb reverse --remove tcp:$PORT > /dev/null; lance; sleep 7
toucher 540 1715; sleep 1  # « Journal technique ? » se demande à la deuxième ouverture : non
sh_ 'input keyevent 48; sleep 0.5; input tap 540 1500; sleep 1.2; input text ecritloin; sleep 1; input keyevent 111'; sleep 3
juge "$(attendre a_a ecritloin)" "A écrit loin de la salle"; juge "$(a_a "absent${N}fin" && echo non || echo oui)" "et n'a encore rien reçu"
sh_ am force-stop $P; T adb reverse tcp:$PORT tcp:$PORT > /dev/null

# Le retour, tué dès qu'il commence ; puis entier.
lance; juge "$(attendre dit 'revient dans sa salle')" "A revient"; sh_ am force-stop $P; T adb logcat -d -s Glucose > "$D/tue.txt"
grep -q 'revenu au n' "$D/tue.txt" && echo "     (tué trop tard : ce retour-là était fini)"
lance; juge "$(attendre dit 'revenu au n')" "tué en plein retour, A revient encore"; sleep 5
T capture "$D/revenu.png"; T adb logcat -d -s Glucose > "$D/revenu.txt"; grep 'revenu au n' "$D/revenu.txt" | sed 's/.*\] /     /'
juge "$(attendre b_a ecritloin)" "B a ce qu'A a écrit loin de la salle"
sh_ input keyevent 3; sleep 3; sh_ am force-stop $P; B arreter > /dev/null
nom=$(sh_ "ls -t $F/brouillons/*.glucose" | head -1); T adb pull "$nom" "$D/a.glucose" > /dev/null 2>&1
cp "$(ls -t "$D"/b/state/glucose/brouillons/*.glucose | head -1)" "$D/b.glucose"
for q in a b; do python3 -I "$ICI/../format/lire_glucose.py" "$D/$q.glucose" > "$D/$q.json"; done
python3 -I - "$D/a.json" "$D/b.json" "$N" <<'P' && juge oui "les deux documents portent chaque texte, une seule fois" || juge non "les deux documents diffèrent"
import json, re, sys
from collections import Counter
def textes(chemin):
    trouves = Counter()
    def lire(x):
        if isinstance(x, dict): x = list(x.values())
        if isinstance(x, list):
            for y in x: lire(y)
        elif isinstance(x, str) and re.fullmatch(r"absent\d+fin|ecritloin|devant", x.strip()): trouves[x.strip()] += 1
    lire(json.load(open(chemin)))
    return trouves
a, b, n = textes(sys.argv[1]), textes(sys.argv[2]), int(sys.argv[3])
voulus = {f"absent{k}fin" for k in range(1, n + 1)} | {"ecritloin", "devant"}
for nom, t in (("A", a), ("B", b)):
    print(f"     {nom} : {len(t)} textes voulus sur {len(voulus)}, en double : {[k for k, c in t.items() if c > 1][:5]}, manquent : {sorted(voulus - set(t))[:5]}")
sys.exit(not (a == b and set(a) == voulus and max(a.values()) == 1))
P
exit $faux
