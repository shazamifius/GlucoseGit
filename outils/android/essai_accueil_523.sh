#!/usr/bin/env bash
# **Les cinq premières minutes et une adresse partagée, au téléphone virtuel** (fiche 523) : la carte de bienvenue d'un premier
# lancement, « Écrire ici » au menu du vide, puis une page partagée et sa barre de choix. Les captures se regardent. Glucose vient d'être
# installé, jamais lancé. Le réseau est vrai.
#
#   [GLUCOSE_TELEPHONE=… GLUCOSE_ANDROID=…] bash outils/android/essai_accueil_523.sh <dossier> [adresse]
set -u
[ $# -ge 1 ] || { sed -n '2,6p' "$0"; exit 2; }
D=$1; mkdir -p "$D"; U=${2:-https://www.gnome.org/}
T="bash $(dirname "$0")/telephone_virtuel.sh"
A=com.glucose.app
n=0
image() { n=$((n + 1)); $T capture "$D/$n-$1.png" > /dev/null; }
partager() { $T adb shell "am start -a android.intent.action.SEND -t text/plain --es android.intent.extra.TEXT \"$1\" -n $A/.MainActivity" > /dev/null; }
$T adb shell monkey -p $A -c android.intent.category.LAUNCHER 1 > /dev/null 2>&1; sleep 9; image question
$T adb shell input tap 540 1665; sleep 2; image bienvenue
$T adb shell "input tap 540 1900; input tap 540 1900"; sleep 1.5; image menu
$T adb shell input keyevent 4; sleep 1
$T adb shell input keyevent HOME; sleep 1
partager "$U"; sleep 0.8; image lien; sleep 7; image apercu
$T adb logcat -d | grep -i '\[Glucose\] \(partage\|page\|depot\)\|panicked' | tail -6 | cut -c1-160
