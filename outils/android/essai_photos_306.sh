#!/usr/bin/env bash
# **Plus de photos que la mémoire n'en prend, au téléphone virtuel** (🐞 306) : douze photos de 27 Mo choisies dans
# Fichiers et partagées d'un coup vers Glucose ouvert, puis douze autres, énormes et minuscules mêlées. Toutes arrivent, dans l'ordre, et Glucose
# reste ouvert. Puis un texte se colle, et la suite se tape aussitôt.
# Glucose est déjà installé. **Efface les données de Glucose sur ce téléphone.** Les captures se regardent : les numéros le long de
# la cascade, de 1 à 12, puis ce qu'un seul Ctrl+Z a retiré.
#
#   GLUCOSE_TELEPHONE=… bash outils/android/essai_photos_306.sh <dossier>
set -u
[ $# -eq 1 ] && [ -n "${GLUCOSE_TELEPHONE:-}" ] || { sed -n '2,8p' "$0"; exit 2; }
command -v magick > /dev/null || exec nix shell --inputs-from "$(realpath "$(dirname "$0")/../..")" nixpkgs#imagemagick -c bash "$0" "$@"
D=$1; mkdir -p "$D"; ICI=$(cd "$(dirname "$0")" && pwd); A=com.glucose.app; L=/sdcard/Download/lot306; faux=0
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

# Une photo de 9 mégapixels, son numéro dans les deux coins que la cascade laisse voir : le mot d'accueil en couvre un. Du bruit, qui ne se compresse pas : 27 Mo en 8 bits, 54 en 16 ;
# ou une couleur, quelques Ko.
photo() { local serre=0 bruit=(magick -size 3000x3000 "xc:hsl($((10#$1 * 30)),60%,40%)")
  [ "$2" = 0 ] && serre=9 || bruit=(magick -size 3000x3000 -depth "$2" rgb:-)
  head -c $((27000000 * $2 / 8)) /dev/urandom | "${bruit[@]}" -gravity northwest -undercolor white -fill black -pointsize 130 \
    -annotate +6+0 "$1" -gravity southwest -annotate +6+0 "$1" -define png:compression-level=$serre "$3" 2> /dev/null; }
# Partage d'un coup les photos de ces profondeurs, dans l'ordre de leurs numéros, vers Glucose neuf et ouvert ; puis « Tout cadrer », et un Ctrl+Z.
essayer() { local nom=$1 i=0 n avant apres; shift; n=$#; rm -rf "$D/$nom"; mkdir -p "$D/$nom"
  for bits in "$@"; do i=$((i + 1)); photo "$(printf %02d $i)" "$bits" "$D/$nom/photo-$(printf %02d $i).png" & [ $((i % 4)) = 0 ] && wait; done; wait
  echo "le lot « $nom » : $(du -sm "$D/$nom" | cut -f1) Mo"
  sh_ "rm -rf $L; mkdir -p $L"; T adb push "$D/$nom/." "$L/" > /dev/null
  juge "$([ "$(sh_ "ls $L | wc -l")" = "$n" ] && echo oui)" "$n photos sur le téléphone"
  sh_ pm clear $A > /dev/null; T adb logcat -c
  sh_ "monkey -p $A -c android.intent.category.LAUNCHER 1" > /dev/null; sleep 4; avant=$(sh_ pidof $A)
  sh_ input tap 540 1665; sleep 1  # « Journal technique ? » : non
  sh_ "am force-stop com.google.android.documentsui; am force-stop com.android.documentsui"
  sh_ "am start -a android.intent.action.VIEW -t vnd.android.document/directory -d content://com.android.externalstorage.documents/document/primary%3ADownload%2Flot306" > /dev/null; sleep 2
  presser 'photo-01\.png' && toucher 'More options|Plus d.options' && toucher 'Select all|Tout sélectionner' && toucher 'Share|Partager' && sleep 2
  for _ in 1 2 3; do [ -n "$(ou Glucose)" ] && break; sh_ input swipe 540 1900 540 700 300; sleep 0.8; done; toucher Glucose
  juge "$(attendre 'partage : ')" "le lot est arrivé"; journal | grep 'partage : ' | tail -1 | sed 's/.*partage/  partage/'
  sleep 6; sh_ 'input keycombination 113 59 44; sleep 1; input text "tout%scadrer"; sleep 1; input keyevent 66'; sleep 3
  T capture "$D/$nom.png"; apres=$(sh_ pidof $A)
  juge "$([ -n "$avant" ] && [ "$avant" = "$apres" ] && echo oui)" "Glucose est resté ouvert ($avant, $apres)"
  sh_ dumpsys meminfo $A | grep -E 'TOTAL PSS|TOTAL:' | head -1
  sh_ input keycombination 113 54; sleep 2; T capture "$D/$nom-ctrl-z.png"
  rm -rf "${D:?}/$nom"; }
essayer grandes 8 8 8 8 8 8 8 8 8 8 8 8
# Des énormes et des petites, une énorme en premier, une en dernier.
essayer melange 16 0 16 0 16 0 16 0 16 0 16 16
sh_ "rm -rf $L"

# Coller, puis taper aussitôt : la suite part 50 ms après `Ctrl+V`, plus vite qu'une main. La capture dit « motmotsuite ». En deçà de 20 ms, ce que
# Glucose confie au clavier peut croiser la lettre, et la perdre.
sh_ pm clear $A > /dev/null; T adb logcat -c
sh_ "monkey -p $A -c android.intent.category.LAUNCHER 1" > /dev/null; sleep 4; sh_ input tap 540 1665; sleep 1
sh_ 'input tap 540 1500; input tap 540 1500'; sleep 1; sh_ input tap 130 208; sleep 2  # le vide deux fois, « Écrire ici »
juge "$(sh_ dumpsys input_method | grep -q 'mImeWindowVis=3' && echo oui)" "on écrit dans un texte neuf"
sh_ 'input text mot; sleep 0.3; input keycombination 113 29; sleep 0.3; input keycombination 113 31; sleep 0.3; input keyevent 123'; sleep 1
sh_ 'input keycombination 113 50; sleep 0.05; input text suite'; sleep 2; T capture "$D/2-colle-puis-ecrit.png"
exit $faux
