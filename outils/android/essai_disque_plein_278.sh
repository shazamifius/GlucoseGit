#!/usr/bin/env bash
# **Le téléphone plein, pendant qu'on écrit** (🐞 278, fiche 541) : la mémoire du téléphone virtuel se remplit pour de bon, deux
# textes partagés arrivent, puis la place revient. Glucose tué ensuite et rouvert, rien ne manque, et rien n'est en double.
# Sur un téléphone, le dossier de Glucose est sur le même disque : tout attend en mémoire, et l'écran doit le dire.
# Efface les données de Glucose sur ce téléphone. Regarder `plein.png` (le témoin rouge) et `apres.png`.
#
#   GLUCOSE_TELEPHONE=… [GLUCOSE_ANDROID=…] bash outils/android/essai_disque_plein_278.sh <dossier>
set -u
[ $# -eq 1 ] && [ -n "${GLUCOSE_TELEPHONE:-}" ] || { sed -n '2,8p' "$0"; exit 2; }
D=$1; mkdir -p "$D"; ICI=$(cd "$(dirname "$0")" && pwd); A=com.glucose.app
T() { bash "$ICI/telephone_virtuel.sh" "$@"; }
sh_() { T adb shell "$@" 2>/dev/null | tr -d '\r'; }
F=/data/data/$A/files/glucose; BOUCHON=/data/local/tmp/bouchon
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq "$1"); do "${@:2}" && { echo oui; return; }; sleep 0.5; done; echo non; }
partager() { sh_ "am start -a android.intent.action.SEND -t text/plain --es android.intent.extra.TEXT '$1' -n $A/.MainActivity" > /dev/null; sleep 3; }
# Combien de fichiers de document portent ce mot.
ecrit() { [ "$(sh_ "grep -rl $1 $F --include=*.glucose | wc -l")" -ge 1 ] 2>/dev/null; }
trap 'sh_ rm -f $BOUCHON' EXIT

T adb root > /dev/null 2>&1; sleep 2; T adb wait-for-device
sh_ rm -f $BOUCHON; sh_ pm clear $A > /dev/null
sh_ am start -n $A/.MainActivity > /dev/null; sleep 6
sh_ input tap 540 1665; sleep 1  # « Journal technique ? » : non
sh_ am start -n $A/.MainActivity > /dev/null; sleep 4
partager avantplein
juge "$(attendre 20 ecrit avantplein)" "le document s'écrit"

sh_ "dd if=/dev/zero of=$BOUCHON bs=1M" > /dev/null; sh_ "dd if=/dev/zero of=$BOUCHON.reste bs=1k; cat $BOUCHON.reste >> $BOUCHON" > /dev/null
echo "place restante : $(sh_ "df -k /data | tail -1" | awk '{print $4}') Ko"
# Plus gros qu'un bloc : le dernier bloc d'un fichier a parfois encore de la place.
long=$(head -c 6000 /dev/urandom | base64 -w 0 | tr -d '+/=')
partager "refusun $long"; partager "refusdeux $long"
T capture "$D/plein.png"
ecrit refusdeux && juge non "le téléphone est vraiment plein" || juge oui "le téléphone est vraiment plein"
sh_ rm -f $BOUCHON $BOUCHON.reste
juge "$(attendre 30 ecrit refusdeux)" "la place revenue, tout s'écrit sans un geste"
sh_ am force-stop $A; sleep 1; T adb logcat -c
sh_ am start -n $A/.MainActivity > /dev/null; sleep 6
T capture "$D/apres.png"
for m in avantplein refusun refusdeux; do ecrit $m && juge oui "rouvert, « $m » est là" || juge non "rouvert, « $m » est là"; done
juge "$([ "$(sh_ "ls $F/brouillons | grep -c attente")" = 0 ] && echo oui || echo non)" "plus rien n'attend"
T adb logcat -d -s Glucose | grep -i panic && faux=1
exit $faux
