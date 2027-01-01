#!/usr/bin/env bash
# **Un tableau de photos au téléphone virtuel** : l'ouvrir, tout voir, entrer sur une photo, revenir. Par temps : la mémoire de
# Glucose et celle qui reste au téléphone, au pire et à la fin, en Mo ; et s'il vit encore. Les images par seconde n'y
# veulent rien dire : la carte graphique est imitée. Glucose est déjà installé ; ses données s'effacent.
# Avec `MEMOIRE=1` seulement : lire `smaps_rollup` gèle les images de Glucose pendant qu'on les compte (fiche 607). Sans, il reste
# les durées, les captures, et la mémoire libre du téléphone.
# `DERRIERE=30` : quitte Glucose trente secondes et y revient, deux fois (574).
# `VISE="x y"` : la photo où l'on entre, une fois tout cadré (regarder `entrer.png` : un vide ne mesure rien).
# `RETOURS=6` : seulement le retour sur cette photo, six fois, à l'image près : l'heure de chaque image posée, lue dans SurfaceFlinger.
# Une capture prend un quart de seconde, une entière quand le processeur travaille : elle ne départage pas deux versions.
#   bash outils/android/mesure_photos.sh <document.glucose> <dossier des sorties>
set -u
doc=$(realpath "$1"); mkdir -p "$2"; D=$(realpath "$2"); ici=$(cd "$(dirname "$0")" && pwd); A=com.glucose.app; F=/data/data/$A/files/glucose
T() { bash "$ici/telephone_virtuel.sh" "$@"; }; sh_() { T adb shell "$@" 2>/dev/null | tr -d '\r'; }
palette() { sh_ input keycombination 113 59 44; sleep 1; sh_ input text "$1"; sleep 0.8; sh_ input keyevent 66; }
T adb root > /dev/null; sleep 2; T adb wait-for-device; sh_ svc wifi disable; sh_ svc data disable
trap 'kill $(jobs -p) 2>/dev/null; sh_ am force-stop $A; sh_ pm clear $A > /dev/null; sh_ svc wifi enable; sh_ svc data enable' EXIT
sh_ am force-stop $A; sh_ pm clear $A > /dev/null; sh_ am start -n $A/.MainActivity > /dev/null; sleep 6; sh_ input tap 540 1665; sleep 1
sh_ input keyevent 48; sleep 0.5; sh_ input tap 300 1500; sleep 1.5; sh_ input text repere; sleep 0.8; sh_ input keyevent 111; sleep 1.5
sh_ input keyevent 3; sleep 2; sh_ am force-stop $A; nom=$(sh_ "ls -t $F/brouillons/*.glucose" | head -1); [ -n "$nom" ] || { echo "Pas joué : aucun brouillon"; exit 2; }
T adb push "$doc" "$nom" > "$D/pousser.txt" 2>&1 || { echo "Pas joué : $(tail -1 "$D/pousser.txt")"; exit 2; }
# L'interface et le journal technique déjà répondus : leur question couvrirait le tableau, et tout y serait net tout de suite (589).
sh_ "echo ancienne > $F/interface; printf 'envoyer=non\nvue=oui\ninstallation=%032x\n' 3 > $F/telemetrie.txt; chown \$(stat -c %u:%g $F) '$nom' $F/interface $F/telemetrie.txt; restorecon '$nom'; sync; echo 3 > /proc/sys/vm/drop_caches"; T adb logcat -c
: > "$D/memoire.txt"
( while :; do p=$(sh_ pidof $A)
    sh_ "echo \$(date +%s) \$([ -n '${MEMOIRE:-}' ] || { echo 0 0 0; exit; }; awk '/^Anonymous:/{a=\$2} /^LazyFree:/{o=\$2} /^Swap:/{s=\$2} END{print int((a-o)/1024), int(o/1024), int(s/1024)}' /proc/${p:-0}/smaps_rollup) \$(awk '/^MemAvailable/{print int(\$2/1024)}' /proc/meminfo)" | awk 'NF == 5' >> "$D/memoire.txt"
    sleep 0.5; done ) &
temps() {
  local nom=$1 d; shift; d=$(sh_ date +%s); "$@"; T capture "$D/$nom.png" > /dev/null 2>&1
  awk -v m="${MEMOIRE:-}" -v d="$d" -v nom="$nom" '$1 >= d { if ($2 > t) t = $2; if ($3 > o) o = $3; if (!r || $5 < r) r = $5; l = $0 } END { split(l, z, " ")
    printf "%-9s", nom; if (m) printf " tenue %d Mo (offerte %d, au swap %d), à la fin %d (%d) ;", t, o, z[4], z[2], z[3]
    printf " libre au pire %d, à la fin %d", r, z[5] }' "$D/memoire.txt"
  [ -n "$(sh_ pidof $A)" ] && echo " | vit" || { echo " | MORT"; sh_ "logcat -d | grep -iE 'lowmemorykiller|$A.*died|Fatal signal' | tail -5"; exit 1; }
}
# Du geste à la dernière image qui change (`quand_nette.py`) : une capture prend un quart de seconde environ, c'est la finesse.
suivre() {
  local t R; R=$(mktemp -d); t=$(date +%s%N); "$@" > /dev/null
  while :; do
    local m=$((($(date +%s%N) - t) / 1000000)); [ $m -lt $((${SUIVI:-15} * 1000)) ] || break
    T adb exec-out screencap > "$R/$m.raw" 2>/dev/null
  done; python3 -I "$ici/quand_nette.py" "$R" ${avant:+"$avant"}; rm -rf "$R"
}
lancer() { sh_ am start -n $A/.MainActivity; }
ouvrir() { suivre lancer; }
cadrer() { suivre palette "Tout%scadrer"; }
# Choisie d'un toucher, puis cadrée (`F`).
entrer() { sh_ input tap ${VISE:-540 1100}; sleep 1; suivre sh_ input keyevent 34; }
# Ce qu'on quitte se garde : le retour doit le rendre.
derriere() { avant=$D/quittee.raw; T adb exec-out screencap > "$avant" 2>/dev/null; sh_ input keyevent 3; sleep "${DERRIERE:-30}"; }
retour() { suivre lancer; avant=; rm -f "$D/quittee.raw"; }
avant=
echo "document : $(($(stat -c %s "$doc") / 1000000)) Mo ; téléphone : $(sh_ "awk '/^MemTotal/{print int(\$2/1024)}' /proc/meminfo") Mo"
# Combien d'images après le retour, la première et la dernière, en millisecondes depuis l'ordre : sans rien à changer, Glucose ne dessine pas.
retours() {
  local i t; for i in $(seq "$RETOURS"); do sh_ input keyevent 3; sleep "${DERRIERE:-30}"
    t=$(sh_ "dumpsys SurfaceFlinger --latency-clear; cut -d' ' -f1 /proc/uptime; am start -n $A/.MainActivity > /dev/null" | grep -E '^[0-9]+\.[0-9]+$' | head -1); sleep 7
    sh_ "dumpsys SurfaceFlinger --list | grep '$A' | sed 's/^RequestedLayerState{//; s/}*\$//; s/ [a-zA-Z]*=.*//' | while read -r l; do for n in \"\$l\" \"\${l#* }\"; do echo \"# \$n\"; dumpsys SurfaceFlinger --latency \"\$n\" < /dev/null; done; done" > "$D/images-$i.txt"
    awk -v t="$t" -v i="$i" 'NF == 3 && $2 > 0 && $2 < 9e18 { m = $2 / 1e6 - t * 1000; if (m < 0) next; n++; if (!a || m < a) a = m; if (m > z) z = m } END { printf "retour %d : %d images, la première à %d ms, la dernière à %d ms\n", i, n, a, z }' "$D/images-$i.txt"
    grep -qE "^[0-9]+\s[1-9]" "$D/images-$i.txt" || { echo "Pas joué : SurfaceFlinger ne rend aucune image"; break; }
  done
}
[ -n "${RETOURS:-}" ] && { SUIVI=8 ouvrir > /dev/null; SUIVI=8 cadrer > /dev/null; SUIVI=8 entrer > /dev/null; T capture "$D/entrer.png" > /dev/null 2>&1; retours; exit; }
temps ouvrir ouvrir; temps cadrer cadrer; temps entrer entrer; temps revenir cadrer
# Quitter Glucose et y revenir, sur le tableau entier puis sur une photo (574) : son poids derrière, et le retour net.
[ -n "${DERRIERE:-}" ] && { temps derriere derriere; temps retour retour; temps entrer2 entrer; temps derriere2 derriere; temps retour2 retour; }
sh_ "logcat -d | grep -iE 'lowmemorykiller' | tail -3" | cut -c1-160
