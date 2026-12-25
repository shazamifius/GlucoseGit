#!/usr/bin/env bash
# **Le vrai clavier de l'écran, ses touches touchées une à une** (🐞 334) : Gboard compose et suggère, pendant que `Ctrl+V` pose « # »
# dans le même texte. À la fin, un clavier d'essai (`clavier_essai/`) dit ce que le champ tient : chaque mot tapé y est, une fois.
# Glucose est déjà installé, et `essai_frappe_334.sh` est passé (il a installé le clavier d'essai et mis « # » au presse-papiers).
# **Efface les données de Glucose sur ce téléphone.**
#
# CLAVIER=helium314.keyboard touche HeliBoard à la place (un clavier libre, de F-Droid, à installer d'abord) ;
# CLAVIER=branche écrit les mots par `input text`, comme un clavier branché : des touches, sans composition.
#
#   GLUCOSE_TELEPHONE=… [CLAVIER=…] bash outils/android/essai_gboard_334.sh <dossier> [tours de la phrase] [collages : 1 ou 0]
set -u
[ $# -ge 1 ] && [ -n "${GLUCOSE_TELEPHONE:-}" ] || { sed -n '2,11p' "$0"; exit 2; }
D=$(realpath -m "$1"); N=${2:-6}; COLLE=${3:-1}; mkdir -p "$D"; ICI=$(cd "$(dirname "$0")" && pwd); A=com.glucose.app
GBOARD=com.google.android.inputmethod.latin/com.android.inputmethod.latin.LatinIME
CLAVIER=${CLAVIER:-com.google.android.inputmethod.latin}
T() { bash "$ICI/telephone_virtuel.sh" "$@"; }
sh_() { T adb shell "$@" 2> /dev/null | tr -d '\r'; }
rendre() { sh_ "ime set $GBOARD; settings delete secure stylus_handwriting_enabled" > /dev/null; }; trap rendre EXIT
# Sans cela, Gboard se réduit à une barre pour stylet : le téléphone virtuel en annonce un.
ime=$(sh_ 'ime list -a -s' | grep "^$CLAVIER/"); ime=${ime:-$GBOARD}
sh_ "settings put secure stylus_handwriting_enabled 0; ime enable $ime; ime set $ime; pm clear $A; am force-stop ${ime%%/*}" > /dev/null
sh_ "monkey -p $A -c android.intent.category.LAUNCHER 1" > /dev/null; sleep 4; sh_ input tap 540 1665; sleep 1
sh_ 'input tap 540 1500; input tap 540 1500'; sleep 1; sh_ input tap 130 208; sleep 3  # le vide deux fois, « Écrire ici »
# Rentré, il ressort d'un toucher ; sorti, il couvre le texte, et ce toucher tomberait dans sa barre.
sh_ 'dumpsys input_method' | grep -q 'mInputShown=true' || { sh_ input tap 560 1555; sleep 2; }
sh_ 'input keycombination 113 29'; sleep 1
T capture "$D/avant.png"
phrase="the quick brown fox jumps over the lazy dog "
touches=$(python3 -I - "$phrase" "$N" "$COLLE" "$CLAVIER" <<'P'
import sys
phrase, tours, colle = sys.argv[1], int(sys.argv[2]), sys.argv[3] == "1"
ou = {" ": (592, 2180)}
for rang, (x, y) in {"qwertyuiop": (54, 1716), "asdfghjkl": (112, 1870), "zxcvbnm": (217, 2025)}.items():
    ou |= {l: (x + 107 * i, y) for i, l in enumerate(rang)}
if sys.argv[4] == "branche":  # deux lettres par commande : un collage tombe aussi au milieu d'un mot
    tout = (phrase * tours).replace(" ", "_")
    for i in range(0, len(tout), 2):
        print("input text %s;" % tout[i:i + 2].replace("_", "%s"), end=" ")
        if colle and i % 14 == 6: print("input keycombination 113 50 &", end=" ")
    sys.exit(print("wait"))
for i, l in enumerate(phrase * tours):
    print("input tap %d %d;" % ou[l], end=" ")
    # Un collage au milieu d'un mot, jamais au même endroit : 7 ne divise pas la phrase.
    if colle and i % 7 == 6: print("input keycombination 113 50 &", end=" ")
print("wait")
P
)
sh_ "$touches"; sleep 2; T capture "$D/fin.png"
T adb logcat -c; sh_ 'ime set essai.clavier/.Compose' > /dev/null; sleep 2; sh_ 'am broadcast -a essai.DIS' > /dev/null; sleep 1
T adb logcat -d -s ESSAI | tr -d '\r' > "$D/journal.txt"
python3 -I - "$D/journal.txt" "$phrase" "$N" "$COLLE" <<'P'
import re, sys
vus = re.findall(r"tient \[(.*?)\]", open(sys.argv[1], errors="replace").read(), re.S)
if not vus: sys.exit("NON  le champ n'a rien dit")
if sys.argv[4] == "1" and "#" not in vus[-1]: sys.exit("NON  aucun collage : le presse-papiers est vide (Android l'efface au bout d'une heure)")
texte, voulu = vus[-1].replace("#", "").lower().split(), (sys.argv[2] * int(sys.argv[3])).split()
print(f"{len(voulu)} mots tapés, {vus[-1].count('#')} collages : " + ("chacun y est, une fois" if texte == voulu else "NON"))
if texte != voulu: print(vus[-1])
sys.exit(texte != voulu)
P
