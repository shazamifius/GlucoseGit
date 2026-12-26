#!/usr/bin/env bash
# **Relier au doigt fait entrer, et ce qu'un texte a écarté revient** (🐞 359, fiche 581), au téléphone virtuel, réseau coupé. Un
# Glucose de bureau prépare le document : une membrane, un texte dedans, un autre à cheval sur son bord ; plus bas, un texte et son voisin
# du dessous. Au téléphone : la flèche se tire au doigt, Ctrl+Z ; puis le texte du haut gagne six lignes, et se retire. Les places se
# lisent dans le fichier du téléphone. Glucose y est déjà installé ; ses données s'effacent. Une minute environ.
#
#   GLUCOSE_EXE=<binaire du bureau> GLUCOSE_TELEPHONE=… bash outils/android/essai_poussee_359.sh <dossier>
set -u
[ $# -eq 1 ] && [ -n "${GLUCOSE_TELEPHONE:-}" ] && [ -n "${GLUCOSE_EXE:-}" ] || { sed -n '2,7p' "$0"; exit 2; }
D=$(realpath -m "$1"); mkdir -p "$D"; ICI=$(cd "$(dirname "$0")" && pwd); A=com.glucose.app; F=/data/data/$A/files/glucose
export PILOTE_ETAT=$D/etat; P() { bash "$ICI/../pilote/piloter.sh" "$@"; }
T() { bash "$ICI/telephone_virtuel.sh" "$@"; }
sh_() { T adb shell "$@" 2>/dev/null | tr -d '\r'; }
faux=0; juge() { if [ "$1" = "$2" ]; then echo "OUI  $3"; else echo "NON  $3 : « $1 », voulu « $2 »"; faux=1; fi; }

if [ ! -s "$D/depart.glucose" ]; then
  rm -rf "$D/maison"; P demarrer "$D/maison" "$D/sortie" GLUCOSE_EXE="$GLUCOSE_EXE" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > /dev/null 2>&1; sleep 5
  (P porte lire niveau=plan > /dev/null 2>&1 &); sleep 1.5; P touche Return; sleep 0.8
  P touche Escape; P ctrl a; sleep 0.4; P touche Delete; sleep 0.6 # la note de bienvenue
  P porte poser-membrane id=m titre=Projet x=2000 y=2000 largeur=600 hauteur=400 > /dev/null
  P porte poser-texte id=dedans texte="Le dedans" x=2040 y=2080 largeur=200 dans=m > /dev/null
  P porte poser-texte id=bord texte="Au bord" x=2700 y=1800 largeur=300 > /dev/null
  P porte poser-texte id=haut texte="Le haut" x=2000 y=2700 largeur=400 > /dev/null
  P porte poser-texte id=bas texte="Le bas" x=2000 y=2790 largeur=400 > /dev/null
  P ctrlmaj p; sleep 0.8; P taper "Tout cadrer"; sleep 0.6; P touche Return; sleep 1.5; P touche Escape; sleep 0.3
  # La porte des agents refuse de poser à cheval : la souris y traîne le texte, son centre dehors.
  L() { P porte lire niveau=complet 2>/dev/null | python3 -I -c 'import json, sys; b = [n["boite"] for n in json.load(sys.stdin)["noeuds"] if n["id"] == "bord"][0]; print(b["x"], b["y"], b["largeur"], b["hauteur"])'; }
  set -- $(L); P viser "$1" "$2" "$3" "$4" centre > /dev/null; ou=$(P viser "$1" "$2" "$3" "$4" centre | tail -1)
  vers=$(python3 "$ICI/../pilote/viser.py" "$D/sortie/sortie.txt" 2540 2250 "$3" "$4" centre); sleep 0.3
  P presser; sleep 0.2; P glisser $ou $vers 500 100; sleep 0.8; P relacher; sleep 0.8; P touche Escape; sleep 2; P capture "$D/0-bureau.png" moitie
  P arreter > /dev/null 2>&1; cp "$(ls -t "$D"/maison/state/glucose/brouillons/*.glucose | head -1)" "$D/depart.glucose"
fi

T adb root > /dev/null; sleep 2; T adb wait-for-device; sh_ svc wifi disable; sh_ svc data disable
trap 'sh_ am force-stop $A; sh_ svc wifi enable; sh_ svc data enable; P arreter > /dev/null 2>&1' EXIT
sh_ am force-stop $A; sh_ pm clear $A > /dev/null; sh_ am start -n $A/.MainActivity > /dev/null; sleep 5; sh_ input tap 540 1665; sleep 1
# Un mot écrit fait naître un brouillon ; le document prend sa place.
sh_ input keyevent 48; sleep 0.5; sh_ input tap 300 1300; sleep 1.5; sh_ input text ne; sleep 1; sh_ input keyevent 111; sleep 0.5; sh_ input keyevent 111; sleep 2
sh_ input keyevent 3; sleep 2; sh_ am force-stop $A
nom=$(sh_ "ls -t $F/brouillons/*.glucose" | head -1); [ -n "$nom" ] || { echo "Pas joué : aucun brouillon au téléphone"; exit 2; }
T adb push "$D/depart.glucose" /data/local/tmp/d.glucose > /dev/null 2>&1; sh_ "cat /data/local/tmp/d.glucose > '$nom'"
sh_ am start -n $A/.MainActivity > /dev/null; sleep 5
places() { sleep 2; sh_ "ls -t $F/brouillons/*.glucose" | head -1 > "$D/nom"; T adb pull "$(cat "$D/nom")" "$D/lu.glucose" > /dev/null 2>&1
  python3 -I "$ICI/../format/lire_glucose.py" "$D/lu.glucose" | python3 -I -c '
import json, sys
v = {}
def lire(x):
    if isinstance(x, dict):
        if x.get("id") in ("m", "bord", "haut", "bas"): v[x["id"]] = x
        if x.get("sorte") == "fleche": v["fleche"] = x
        x = list(x.values())
    if isinstance(x, list):
        for y in x: lire(y)
lire(json.load(sys.stdin)); json.dump(v, open(sys.argv[1], "w"), ensure_ascii=False, indent=1)
print(*(f"{i}:{v[i]["x"]:.1f},{v[i]["y"]:.1f},{v[i]["largeur"]:.0f}" for i in ("m", "bord", "haut", "bas") if i in v), "fleche" if "fleche" in v else "")' "$D/lu.json"; }
cadrer() { sh_ input keycombination 113 59 44; sleep 1; sh_ input text "Tout%scadrer"; sleep 0.8; sh_ input keyevent 66; sleep 1.5; }
cadrer
T capture "$D/1-depart.png"; depart=$(places); echo "au départ : $depart"
[ -n "${SEULEMENT_VOIR:-}" ] && exit 0
# Les places à l'écran sont celles de « Tout cadrer » sur ce téléphone (1080 × 2400) : `1-depart.png`.
chez() { python3 -I -c 'import json, sys; print(json.load(open(sys.argv[1]))["bord"].get("membrane") or "-")' "$D/lu.json"; }
juge "$(chez)" "-" "posé sur le bord, il est dehors"
sh_ input keyevent 29; sleep 0.6; sh_ input swipe 900 1162 220 970 700; sleep 1.5; T capture "$D/2-relie.png"
relie=$(places); echo "relié : $relie"; juge "$(chez) $([[ $relie = *fleche* ]] && echo fleche)" "m fleche" "la flèche est là, et il est entré"
sh_ input keycombination 113 54; sleep 1; T capture "$D/3-defait.png"; juge "$(places)" "$depart" "un seul Ctrl+Z rend tout"
# Le texte du haut : un double toucher, six lignes ; puis on le retire ; puis, rendu, on l'écrit court dans une autre saisie.
ecrire() { sh_ "input tap 260 $1; input tap 260 $1"; sleep 1.5; sh_ input keycombination 113 29; sleep 0.4; }
ecrire 1670; sh_ "input text un; for i in 1 2 3 4 5 6; do input keyevent 66; input text ligne; done"; sleep 0.8; T capture "$D/4-long.png"; sh_ input keyevent 111; sleep 0.5; sh_ input keyevent 111
long=$(places); echo "long : $long"; juge "$([ "${long##*bas:}" != "${depart##*bas:}" ] && echo oui)" oui "le texte du haut a écarté celui du bas"
cadrer; sh_ input tap 260 1640; sleep 0.8; sh_ input keyevent 112; sleep 1; T capture "$D/5-parti.png"
juge "$(places | sed 's/ haut:[^ ]*//')" "$(sed 's/ haut:[^ ]*//' <<< "$depart")" "retiré, celui du bas est revenu à sa place"
sh_ input keycombination 113 54; sleep 1; juge "$(places)" "$long" "un seul Ctrl+Z rend le texte et ce qu'il écartait"
sh_ input keyevent 111; sleep 0.4; ecrire 1640; sh_ input text court; sleep 0.8; sh_ input keyevent 111; sleep 0.8; T capture "$D/6-court.png"
juge "$(places)" "$depart" "raccourci, celui du bas est revenu à sa place" # 🐞 373
exit $faux
