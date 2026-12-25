#!/usr/bin/env bash
# **Plus de photos que la mémoire n'en prend, au téléphone virtuel** (🐞 306) : douze photos de 27 Mo, 320 Mo en tout, choisies dans
# Fichiers et partagées d'un coup vers Glucose ouvert. Toutes arrivent, dans l'ordre, et Glucose reste ouvert. Puis un texte se colle, et la
# suite se tape aussitôt.
# Glucose est déjà installé. **Efface les données de Glucose sur ce téléphone.** Les captures se regardent : les numéros, de 1 à 12.
#
#   GLUCOSE_TELEPHONE=… bash outils/android/essai_photos_306.sh <dossier>
set -u
[ $# -eq 1 ] && [ -n "${GLUCOSE_TELEPHONE:-}" ] || { sed -n '2,8p' "$0"; exit 2; }
command -v magick > /dev/null || exec nix shell --inputs-from "$(realpath "$(dirname "$0")/../..")" nixpkgs#imagemagick -c bash "$0" "$@"
D=$1; mkdir -p "$D/lot"; ICI=$(cd "$(dirname "$0")" && pwd); A=com.glucose.app; L=/sdcard/Download/lot306; faux=0
T() { bash "$ICI/telephone_virtuel.sh" "$@"; }
sh_() { T adb shell "$@" 2> /dev/null | tr -d '\r'; }
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
journal() { T adb logcat -d -s Glucose 2> /dev/null | tr -d '\r'; }
attendre() { for _ in $(seq 60); do journal | grep -q "$1" && { echo oui; return; }; sleep 0.5; done; echo non; }
ou() { sh_ 'uiautomator dump /sdcard/vue.xml > /dev/null; cat /sdcard/vue.xml' | python3 -I -c '
import re, sys
for n in re.findall(r"<node [^>]*>", sys.stdin.read()):
    if any(re.fullmatch(sys.argv[1], d) for d in re.findall(r"(?:text|content-desc)=\"([^\"]*)\"", n)):
        a, b, c, d = map(int, re.search(r"bounds=\"\[(\d+),(\d+)\]\[(\d+),(\d+)\]", n).groups())
        print((a + c) // 2, (b + d) // 2); break' "$1"; }
toucher() { local p; for _ in $(seq 8); do p=$(ou "$1"); [ -n "$p" ] && { sh_ input tap $p; sleep 0.7; return 0; }; sleep 0.4; done; echo "introuvable à l'écran : $1" >&2; T capture "$D/introuvable.png"; return 1; }
presser() { local p; for _ in $(seq 8); do p=$(ou "$1"); [ -n "$p" ] && { sh_ input swipe $p $p 900; sleep 0.7; return 0; }; sleep 0.4; done; echo "introuvable à l'écran : $1" >&2; return 1; }

# Du bruit, qui ne se compresse pas, et le numéro au milieu.
for i in $(seq -w 12); do
  { head -c 27000000 /dev/urandom | magick -size 3000x3000 -depth 8 rgb:- -gravity center -undercolor white -fill black -pointsize 1500 \
    -annotate 0 "$i" -define png:compression-level=0 "$D/lot/photo-$i.png"; } &
  [ $((10#$i % 4)) = 0 ] && wait
done; wait
echo "le lot : $(du -sm "$D/lot" | cut -f1) Mo"
sh_ "rm -rf $L; content delete --uri content://media/external/file --where \"_data LIKE '%/lot306/%'\"; mkdir -p $L"
T adb push "$D/lot/." "$L/" > /dev/null
juge "$([ "$(sh_ "ls $L | wc -l")" = 12 ] && echo oui)" "douze photos sur le téléphone"
sh_ pm clear $A > /dev/null; T adb logcat -c
sh_ "monkey -p $A -c android.intent.category.LAUNCHER 1" > /dev/null; sleep 4; avant=$(sh_ pidof $A)
sh_ input tap 540 1665; sleep 1  # « Journal technique ? » : non
sh_ "am force-stop com.google.android.documentsui; am force-stop com.android.documentsui"
sh_ "am start -a android.intent.action.VIEW -t vnd.android.document/directory -d content://com.android.externalstorage.documents/document/primary%3ADownload%2Flot306" > /dev/null; sleep 2
presser 'photo-01\.png' && toucher 'More options|Plus d.options' && toucher 'Select all|Tout sélectionner' && toucher 'Share|Partager' && sleep 2
for _ in 1 2 3; do [ -n "$(ou Glucose)" ] && break; sh_ input swipe 540 1900 540 700 300; sleep 0.8; done; toucher Glucose
juge "$(attendre 'partage : ')" "le lot est arrivé"; journal | grep 'partage : ' | tail -2
# La palette : « Tout cadrer ».
sleep 8; sh_ 'input keycombination 113 59 44; sleep 1; input text "tout%scadrer"; sleep 1; input keyevent 66'; sleep 3; T capture "$D/1-photos.png"; apres=$(sh_ pidof $A)
juge "$([ -n "$avant" ] && [ "$avant" = "$apres" ] && echo oui)" "Glucose est resté ouvert ($avant, $apres)"
sh_ dumpsys meminfo $A | grep -E 'TOTAL PSS|TOTAL:' | head -1

# Coller, puis taper aussitôt : la suite part 50 ms après `Ctrl+V`, plus vite qu'une main. La capture dit « motmotsuite ». En deçà de 20 ms, ce que
# Glucose confie au clavier peut croiser la lettre, et la perdre.
sh_ pm clear $A > /dev/null; T adb logcat -c
sh_ "monkey -p $A -c android.intent.category.LAUNCHER 1" > /dev/null; sleep 4; sh_ input tap 540 1665; sleep 1
sh_ 'input tap 540 1500; input tap 540 1500'; sleep 1; sh_ input tap 130 208; sleep 2  # le vide deux fois, « Écrire ici »
juge "$(sh_ dumpsys input_method | grep -q 'mImeWindowVis=3' && echo oui)" "on écrit dans un texte neuf"
sh_ 'input text mot; sleep 0.3; input keycombination 113 29; sleep 0.3; input keycombination 113 31; sleep 0.3; input keyevent 123'; sleep 1
sh_ 'input keycombination 113 50; sleep 0.05; input text suite'; sleep 2; T capture "$D/2-colle-puis-ecrit.png"
exit $faux
