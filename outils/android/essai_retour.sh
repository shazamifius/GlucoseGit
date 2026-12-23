#!/usr/bin/env bash
# **Le geste retour, au téléphone virtuel** (🐞 249, fiche 516) : ce qui est ouvert se referme d'abord, un à la
# fois ; plus rien d'ouvert, Android quitte Glucose. Glucose est déjà installé, son premier lancement fait.
#
#   bash outils/android/essai_retour.sh <dossier des captures>
#
# Entre deux retours, on lit chez Android lui-même si Glucose reste devant, et s'il a dit prendre le suivant.
set -u
D=$1; mkdir -p "$D"
T="bash $(dirname "$0")/telephone_virtuel.sh"
A=com.glucose.app
echec=0; n=0
devant() { $T adb shell dumpsys window | grep mCurrentFocus | grep -q "$A"; }
# Le dernier rappel que Glucose a donné à Android : le sien (priorité 0), ou celui d'Android, qui quitte.
prend() {
    case "$($T adb logcat -d | grep CoreBackPreview | grep "$A" | tail -1)" in
        *mPriority=0*) echo prend ;; *) echo laisse ;;
    esac
}
annonce() { # annonce <prend|laisse> <quoi>
    ici=$(prend)
    if [ "$ici" = "$1" ]; then echo "$2 : Glucose $ici le retour"; else echo "TOMBE : $2 : Glucose $ici le retour"; echec=1; fi
}
image() { n=$((n + 1)); $T capture "$D/$n-$1.png"; }
retour() { $T adb shell input keyevent 4; sleep 1.5; }
attendu() { # attendu <devant|parti> <quoi>
    if devant; then ici=devant; else ici=parti; fi
    if [ "$ici" = "$1" ]; then echo "$2 : $ici"; else echo "TOMBE : $2 : $ici au lieu de $1"; echec=1; fi
}
$T adb shell am force-stop $A; $T adb logcat -c
$T adb shell monkey -p $A -c android.intent.category.LAUNCHER 1 > /dev/null 2>&1; sleep 7
image depart
annonce laisse "au depart, rien d'ouvert"
# Le menu : deux touchers dans le vide. Puis le rail, et le menu par-dessus : le plus recent part d'abord.
menu() { $T adb shell "input tap 540 1700; input tap 540 1700"; sleep 1.5; }
menu; image menu; annonce prend "le menu ouvert"
retour; image menu-referme; attendu devant "un retour, le menu ouvert"; annonce laisse "le menu referme"
$T adb shell input tap 35 290; sleep 1.5; image rail; annonce prend "le rail ouvert"
retour; image rail-referme; attendu devant "un retour, le rail ouvert"; annonce laisse "le rail referme"
# Le vrai geste, du bord gauche, l'outil Post-it en main : l'outil se lache, et rien ne se pose sous le doigt.
bord() { $T adb shell input swipe 2 1200 500 1200 150; sleep 2; }
$T adb shell input tap 35 290; sleep 1; $T adb shell input tap 130 710; sleep 1; annonce prend "le Post-it en main"
bord; image outil-lache; attendu devant "un glisser du bord, l'outil en main"; annonce laisse "l'outil lache, rien de pose"
# Vif, le geste sort de la bande, ou se lève, avant qu'Android ne l'annule (Android 13) : rien ne se pose non plus.
for ms in 40 80 300 40 80; do
    $T adb shell "input tap 35 290; sleep 0.6; input tap 130 710; sleep 0.6; input swipe 2 1200 600 1200 $ms"; sleep 1
    annonce laisse "l'outil lache d'un geste de $ms ms, rien de pose"
done
# Un tiroir ferme pendant qu'on y ecrit ne retient plus le retour.
$T adb shell "input tap 35 290; sleep 1; input tap 476 1410; sleep 1.5; input tap 670 594; sleep 1.5; input text eau; sleep 1"; image champ
annonce prend "un champ ouvert dans un tiroir"
$T adb shell "input tap 35 290; sleep 1; input tap 476 1410"; sleep 1.5; annonce laisse "le tiroir ferme, son champ avec"
bord; image quitte; attendu parti "un glisser du bord, rien d'ouvert"
$T adb logcat -d -s Glucose | grep -iE 'panic|exception|geste retour' && echec=1
[ "$echec" = 0 ] && echo "retour : tout tient" || echo "retour : un essai tombe"
exit "$echec"
