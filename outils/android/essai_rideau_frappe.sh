#!/usr/bin/env bash
# **Coller et écrire au téléphone dans son rideau ouvert à tous, puis le reprendre clavier sorti.** Un Glucose de ce poste (B) crée le
# canevas ; le téléphone (A) le rejoint, écrit dans son rideau, l'ouvre par le globe, y tape pendant que des collages se posent, et le
# reprend sans arrêter de taper. B garde ce qu'il a reçu avant ; rien de ce qui suit ne lui parvient ; A garde tout ce qu'il a écrit.
# `essai_frappe_334.sh` d'abord : il construit le clavier d'essai (`<dossier de cet essai>/clavier.apk`). Efface les données de Glucose
# sur ce téléphone. Environ deux minutes.
#
#   GLUCOSE_TELEPHONE=… bash outils/android/essai_rideau_frappe.sh <dossier> <Glucose de ce poste> <clavier.apk>
set -u
[ $# -eq 3 ] && [ -n "${GLUCOSE_TELEPHONE:-}" ] || { sed -n '2,9p' "$0"; exit 2; }
D=$1; EXE=$2; CLAVIER=$3; ICI=$(cd "$(dirname "$0")" && pwd); PORT=${SALLE_PORT:-8797}; P=com.glucose.app; F=/data/data/$P/files/glucose
rm -rf "$D"; mkdir -p "$D/salle"
T() { bash "$ICI/telephone_virtuel.sh" "$@"; }
sh_() { T adb shell "$@" 2> /dev/null | tr -d '\r'; }
B() { GLUCOSE_EXE=$EXE PILOTE_ETAT=/tmp/glucose-pilote-rideau-tel bash "$ICI/../pilote/piloter.sh" "$@"; }
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 40); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
b_a() { grep -aqrs "$1" "$D/b/state/glucose"; }
a_a() { sh_ "grep -aqrs '$1' $F && echo oui" | grep -q oui; }
b_jamais() { b_a "$1" && echo non || echo oui; }
trace() { T adb logcat -d -s Glucose | grep vue_echelle_ppm= | tail -1 > "$D/trace.txt"; }
viser() { trace; python3 "$ICI/../pilote/viser.py" "$D/trace.txt" "$@"; }
toucher() { sh_ input tap $1 $2; }
languette() { local p; p=$(viser languette "$1") || return 1; toucher $p; sleep 1.5; }
palette() { sh_ "input keycombination 113 59 44; sleep 1.2; input text '$1'; sleep 1.2; input keyevent 66; sleep 1.8"; }
tape() { sh_ "am broadcast -a essai.TAPE --es t $1 --ei ms $2" > /dev/null; }

setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --inspector-port "$(($3 + 1000))" --persist-to "$4"' \
  _ "$D/relais.pid" "$ICI/../porte" "$PORT" "$D/salle" > "$D/relais.txt" 2>&1 &
avant=$(sh_ settings get secure default_input_method)
trap 'B arreter > /dev/null; pkill -s "$(cat "$D/relais.pid")"; sh_ "setprop wrap.$P \"\"; ime set $avant" > /dev/null' EXIT
trap 'exit 143' TERM INT
for _ in $(seq 60); do curl -s -m1 -o /dev/null http://127.0.0.1:$PORT && break; sleep 0.5; done

# B : un document né d'un texte (l'accord des agents se retient par document), une membrane, un canevas partagé.
b_vit() { local c; c=$(cat /tmp/glucose-pilote-rideau-tel/compo) && [ -S "$c/glucose-agents.sock" ] && B porte lire > /dev/null 2>&1; }
b_brouillon() { ls "$D"/b/state/glucose/brouillons/*.glucose > /dev/null 2>&1; }
b_demarre() { B demarrer "$D/b" "$D/b$1" GLUCOSE_RELAIS=http://127.0.0.1:$PORT GLUCOSE_PERF=1 > /dev/null; }
B arreter > /dev/null 2>&1; b_demarre 0; sleep 5; B touche t; sleep 0.4; B clic 1790 250; sleep 0.8; B taper ne; sleep 0.4; B touche Escape
attendre b_brouillon > /dev/null; sleep 1; B arreter > /dev/null; b_demarre 1; attendre b_vit > /dev/null
B porte poser-texte devant > /dev/null; B porte poser-membrane id=porte titre=porte x=100 y=700 largeur=900 hauteur=600 > /dev/null
boite=$(B porte lire | python3 -c 'import json, sys
for n in json.load(sys.stdin)["noeuds"]:
    if n["id"] == "porte": b = n["boite"]; print(b["x"], b["y"], b["largeur"], b["hauteur"])')
B ctrlmaj p; sleep 0.8; B taper collaborer; sleep 0.8; B touche Return; sleep 1.5; B touche Return; sleep 1.5; B touche Return; sleep 3
code=$(B presse-lire); B touche Escape; [ -n "$code" ] || { echo "aucun code"; exit 1; }

# A : le code passe par son presse-papiers, écrit puis coupé dans un nœud.
T adb root > /dev/null; sleep 2; T adb wait-for-device; T adb logcat -G 16M
T adb reverse tcp:$PORT tcp:$PORT > /dev/null  # une salle sans https ne se rejoint que sur son propre appareil
T adb install -r "$CLAVIER" > /dev/null; sleep 1
sh_ "am force-stop $P; pm clear $P; setprop wrap.$P 'GLUCOSE_RELAIS=http://127.0.0.1:$PORT GLUCOSE_PERF=1'; ime enable essai.clavier/.Compose; ime set essai.clavier/.Compose" > /dev/null
T adb logcat -c; sh_ am start -n $P/.MainActivity > /dev/null; sleep 7; toucher 540 1665; sleep 1
sh_ 'input tap 540 1500; input tap 540 1500'; sleep 1; toucher 130 208; sleep 1.5
sh_ "input text '$code'; sleep 0.5; input keycombination 113 29; sleep 0.3; input keycombination 113 52"; sleep 0.5
sh_ 'input keyevent 111; sleep 0.7'; palette collaborer
sh_ 'input keyevent 61; sleep 0.3; input keyevent 66; sleep 2; input keyevent 66; sleep 2; input keyevent 66; sleep 3'
juge "$(attendre a_a devant)" "A a rejoint"

# Son rideau, fermé d'abord ; « # » dans le presse-papiers, à la place du code.
ecrire_ici() { sh_ "input keyevent 48; sleep 0.5; input tap 540 $1; sleep 1.2"; }  # l'outil Texte : un double toucher se rate, machine chargée
sh_ 'input keyevent 111; sleep 0.7; input keyevent 34; sleep 1.5'; toucher $(viser $boite centre); sleep 1
palette 'entrer%sdans%sla%smembrane'; languette creer; ecrire_ici 800
sh_ "input text '#'; sleep 0.3; input keycombination 113 29; sleep 0.3; input keycombination 113 52"
tape fermeun 30; sleep 1; sh_ input keyevent 111; sleep 3
juge "$(attendre a_a fermeun)" "A écrit dans son rideau fermé"; juge "$(b_jamais fermeun)" "fermé, B n'en a rien"

# Ouvert : B le reçoit. Puis A tape, des collages se posent, et le globe se touche sans que la frappe s'arrête.
languette partager; sh_ 'input keyevent 61; sleep 0.3; input keyevent 66'; juge "$(attendre b_a fermeun)" "ouvert, B le reçoit"
globe=$(viser languette partager); ecrire_ici 1200
mots=$(python3 -c 'print("_".join(f"mot{i:02}" for i in range(60)))')
sh_ "am broadcast -a essai.TAPE --es t $mots --ei ms 40; for i in 1 2 3 4 5 6 7 8 9 10; do input keycombination 113 50; sleep 0.25; done
  input tap $globe; sleep 0.6; input keycombination 113 50; input keyevent 61; sleep 0.3; input keyevent 66" > /dev/null
sleep 1; T capture "$D/repris.png"; sleep 10
# Repris : ce qui s'y écrit ne sort plus.
ecrire_ici 500; tape zoulou_tango 40; sh_ 'sleep 0.2; input keycombination 113 50'; sleep 2; T capture "$D/apres.png"; sh_ input keyevent 111; sleep 3
B porte poser-texte tableau=main id=fin finfin > /dev/null; juge "$(attendre a_a finfin)" "A reçoit encore B"
plus_long() { grep -aohE 'm[0-9# mot]{5,900}' | sed 's/ *$//' | awk '{ if (length > length(m)) m = $0 } END { print m }'; }
chez_a=$(sh_ "cat $F/brouillons/*.glucose" | plus_long); chez_b=$(cat "$D"/b/state/glucose/brouillons/*.glucose | plus_long)
echo "A : $chez_a"; echo "B : $chez_b"
python3 -I - "$chez_a" "$mots" <<'P' && juge oui "chaque lettre tapée avant le globe est chez A, une fois, dans l'ordre" || juge non "des lettres manquent chez A"
import sys
a, mots = sys.argv[1].replace("#", ""), sys.argv[2].replace("_", " ")
sys.exit(not (len(a) > 40 and mots.startswith(a) and "#" in sys.argv[1]))
P
juge "$([ -n "$chez_b" ] && [ "${chez_a#"$chez_b"}" != "$chez_a" ] && echo oui || echo non)" "B n'a que ce qui était écrit avant la reprise"
juge "$(attendre a_a zoulou)" "A garde ce qu'il écrit ensuite"; juge "$(b_jamais zoulou)" "B n'en a rien"
exit $faux
