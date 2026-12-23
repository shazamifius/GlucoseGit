#!/usr/bin/env bash
# **Un texte partagé vers Glucose, au téléphone virtuel** (PARTAGE-3, fiche 512) : Glucose fermé, ouvert, au milieu d'une frappe ; puis un
# très long, et un chemin qui doit rester du texte. Les captures se regardent. Glucose est déjà installé, son premier lancement fait.
#
#   ADB=<adb, ou un script qui le remplace> bash outils/android/essai_partage_texte.sh <dossier>
set -u
D=$1; mkdir -p "$D"; ADB=${ADB:-"bash $(dirname "$0")/telephone_virtuel.sh adb"}
A=com.glucose.app/.MainActivity
partager() { $ADB shell "am start -a android.intent.action.SEND -t text/plain --es android.intent.extra.TEXT \"$1\" -n $A" > /dev/null; sleep "${2:-2}"; }
capture() { $ADB exec-out screencap -p > "$D/$1.png"; }
$ADB shell am force-stop com.glucose.app; sleep 1
partager "Une phrase lue ailleurs, Glucose ferme." 7; capture 1-ferme
$ADB shell input keyevent HOME; sleep 1
partager "\\\"L'eau dort\\\" https://fr.wikipedia.org/wiki/Eau#:~:text=eau%20dort" 3; capture 2-ouvert
$ADB shell input keyevent HOME; sleep 1
partager "/data/local/tmp/secret.png"; capture 3-chemin
python3 -I -c "print('\n'.join(f'Ligne {i} d un tres long texte partage.' for i in range(2800)))" > "$D/long.txt"
$ADB push "$D/long.txt" /data/local/tmp/long.txt > /dev/null
$ADB shell 'am start -a android.intent.action.SEND -t text/plain --es android.intent.extra.TEXT "$(cat /data/local/tmp/long.txt)" -n '$A > /dev/null; sleep 5; capture 4-long
$ADB logcat -d -s Glucose | grep -i 'partage\|panic' | tail -6
