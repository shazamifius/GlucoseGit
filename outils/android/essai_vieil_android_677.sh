#!/usr/bin/env bash
# **Un Android d'avant la version 11 ouvre Glucose, et retrouve ses documents** (🐞 677, fiche 763) : une version d'avant le défaut y
# écrit ; la fautive, posée par-dessus, ne s'ouvre pas ; la réparée s'ouvre, le texte y est, et un document se range sous son nom
# (sans `renameat2`, que ces Android n'ont pas). Efface les données de Glucose sur ce téléphone. Une minute et demie. Regarder `3-reparee.png` : le texte d'avant y est.
#
#   GLUCOSE_ANDROID=29 GLUCOSE_TELEPHONE=5556 bash outils/android/essai_vieil_android_677.sh <dossier> <apk d'avant> <apk fautif> <apk réparé>
set -u
[ $# -eq 4 ] && [ -n "${GLUCOSE_TELEPHONE:-}" ] || { sed -n '2,7p' "$0"; exit 2; }
D=$1; mkdir -p "$D"; ICI=$(cd "$(dirname "$0")" && pwd); P=com.glucose.app; F=/data/data/$P/files/glucose
T() { bash "$ICI/telephone_virtuel.sh" "$@"; }
sh_() { T adb shell "$@" 2> /dev/null | tr -d '\r'; }
faux=0
juge() { if [ "$1" = "$2" ]; then echo "OUI  $3"; else echo "NON  $3 ($1)"; faux=1; fi; }
attendre() { for _ in $(seq 40); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
vit() { sh_ pidof $P | grep -q .; }
# Devant, et pas seulement en vie : sur une machine chargée, l'accueil d'Android l'était encore, et prenait les lettres (02/01).
devant() { sh_ dumpsys window | grep -a mCurrentFocus | grep -q $P; }
porte() { sh_ "grep -rlaqs '$1' $F && echo oui" | grep -q oui; }
range() { sh_ "ls $F/documents" | grep -q "^$1"; }
pose() { T adb install -r -d "$1" > "$D/$2.txt" 2>&1 || cat "$D/$2.txt"; T adb logcat -c; sh_ am start -n $P/.MainActivity > /dev/null; attendre devant > /dev/null; sleep 5; T capture "$D/$2.png"; T adb logcat -d > "$D/$2-journal.txt"; }
ecrire() { devant || { echo "NON  Glucose n'est pas devant"; faux=1; }; sh_ "input keyevent 48; sleep 0.5; input tap 400 1500; sleep 2; input text $1; sleep 1.5; input keyevent 111; sleep 1; input tap 1000 2000"; sleep 1; }

T adb root > /dev/null; sleep 2; T adb wait-for-device; echo "Android $(sh_ getprop ro.build.version.release)"
T adb uninstall $P > /dev/null 2>&1
# Ses questions du premier lancement ont déjà leur réponse : rien ne part, et l'ancienne interface. La bêta 12 reste noire ici (la couche
# ANGLE de ce téléphone lui refuse un nuanceur) : elle écrit quand même, et c'est la réparée qui montre son texte.
repondre() { T adb install -r -d "$1" > /dev/null 2>&1; sh_ "mkdir -p $F; printf 'envoyer=non\nvue=oui\n' > $F/telemetrie.txt; echo ancienne > $F/interface; u=\$(stat -c %u /data/data/$P); chown -R \$u:\$u /data/data/$P/files; restorecon -R /data/data/$P"; }
repondre "$2"; pose "$2" 1-avant; juge "$(attendre vit)" oui "la version d'avant s'ouvre"
ecrire motdavant; juge "$(attendre porte motdavant)" oui "son texte est sur le disque"; T capture "$D/1-ecrit.png"; sh_ am force-stop $P
pose "$3" 2-fautive; juge "$(vit && echo oui || echo non)" non "la fautive ne s'ouvre pas"
grep -m1 -o 'cannot locate symbol "[a-z0-9_]*"' "$D/2-fautive-journal.txt"; sh_ am force-stop $P
pose "$4" 3-reparee; juge "$(vit && echo oui || echo non)" oui "la réparée s'ouvre"
juge "$(attendre porte motdavant)" oui "le texte d'avant y est"
ecrire motdapres; juge "$(attendre porte motdapres)" oui "on y écrit encore"
# Ctrl+N ne se tape pas ici (`input keycombination` date d'Android 12) : par le menu du vide, puis « Chercher… ».
sh_ "input tap 540 1900; input tap 540 1900"; sleep 1.5; T capture "$D/4-menu.png"
sh_ input tap ${CHERCHER:-300 1377}; sleep 1.2; sh_ input text nouveau%sdocument; sleep 1.2; T capture "$D/5-chercher.png"; sh_ input keyevent 66; sleep 3
T capture "$D/6-neuf.png"; sh_ ls -la $F $F/documents $F/brouillons > "$D/fichiers.txt"
juge "$(attendre range motdavant)" oui "le document se range sous son nom"
T adb logcat -d > "$D/journal.txt"; grep -a "Glucose" "$D/journal.txt" | grep -i "panic\|refus\|échou" && faux=1
exit $faux
