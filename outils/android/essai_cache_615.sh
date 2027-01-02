#!/usr/bin/env bash
# **Rien de lui ne reste dans le cache d'Android** (🐞 615, fiche 755 § 3), deux lancements : un réglage et une fausse clé d'IA déjà à leur
# place, et leur copie dans le cache. Le cache s'en vide, la plus récente des deux versions reste ; un réglage éteint ne revient pas.
# Glucose est déjà installé. Efface les données de Glucose sur ce téléphone. Une demi-minute.
#
#   GLUCOSE_TELEPHONE=… bash outils/android/essai_cache_615.sh <dossier>
set -u
[ $# -eq 1 ] && [ -n "${GLUCOSE_TELEPHONE:-}" ] || { sed -n '2,7p' "$0"; exit 2; }
D=$1; mkdir -p "$D"; ICI=$(cd "$(dirname "$0")" && pwd); A=com.glucose.app; M=/data/data/$A; F=$M/files/glucose; C=$M/cache/glucose
T() { bash "$ICI/telephone_virtuel.sh" "$@"; }
sh_() { T adb shell "$@" 2> /dev/null | tr -d '\r'; }
faux=0
juge() { if [ "$1" = "$2" ]; then echo "OUI  $3"; else echo "NON  $3 : « $1 », attendu « $2 »"; faux=1; fi; }
lance() { sh_ am force-stop $A; T adb logcat -c; sh_ am start -n $A/.MainActivity > /dev/null
  for _ in $(seq 30); do T adb logcat -d -s Glucose 2> /dev/null | grep -q 'fenetre :' && break; sleep 0.5; done; sleep 2; }
# Au nom de l'application : root laisserait des fichiers qu'elle ne peut pas lire.
pose() { sh_ "mkdir -p $(dirname "$1"); printf '%s' '$2' > $1; touch -d '$3' $1; chown -R \$(stat -c %u:%g $M) $(dirname "$1"); restorecon -R $(dirname "$1")"; }
la() { sh_ "[ -e $1 ] && cat $1 || echo absent"; }

T adb root > /dev/null 2>&1; sleep 2; T adb wait-for-device
sh_ "am force-stop $A; pm clear $A" > /dev/null; lance; sh_ am force-stop $A
ou=$(sh_ "ls -d $C $M/cache 2>/dev/null"); echo "     le cache : $(echo $ou)"
pose "$C/ia-cles.json" '{"fausse":"du-cache"}' '2026-12-30 10:00:00'; pose "$F/ia-cles.json" '{"fausse":"la-sienne"}' '2026-12-31 10:00:00'
pose "$C/minicarte" 'recente' '2026-12-31 10:00:00'; pose "$F/minicarte" 'ancienne' '2026-12-30 10:00:00'
juge "$(la "$C/minicarte")" recente "la scène est posée"
lance
juge "$(la "$F/ia-cles.json")" '{"fausse":"la-sienne"}' "la clé la plus récente reste"
juge "$(la "$C/ia-cles.json")" absent "aucune clé en double dans le cache"
juge "$(la "$F/minicarte")" recente "changé dans le cache depuis : c'est cette version qui gagne"
juge "$(la "$C/minicarte")" absent "et le cache n'en garde rien"
sh_ "am force-stop $A; rm $F/minicarte"; lance
juge "$(la "$F/minicarte")" absent "effacé, le réglage ne revient pas au lancement suivant"
juge "$(sh_ "find $M/cache -name 'ia-cles*' -o -name minicarte | wc -l")" 0 "rien de lui nulle part dans le cache"
sh_ "find $M/cache -type f" > "$D/cache.txt"; T capture "$D/fin.png"; T adb logcat -d -s Glucose | grep -iE "panic|reste dans le cache" && faux=1
exit $faux
