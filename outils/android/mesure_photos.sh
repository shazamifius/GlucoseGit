#!/usr/bin/env bash
# **Un tableau de photos au téléphone virtuel** : l'ouvrir, tout voir, entrer sur une photo, revenir. Par temps : la mémoire de
# Glucose et celle qui reste au téléphone, au pire et à la fin, en Mo ; et s'il vit encore. Les images par seconde n'y
# veulent rien dire : la carte graphique est imitée. Glucose est déjà installé ; ses données s'effacent.
# Avec `MEMOIRE=1` seulement : lire `smaps_rollup` gèle les images de Glucose pendant qu'on les compte (fiche 607). Sans, il reste
# les durées, les captures, et la mémoire libre du téléphone.
# `DERRIERE=30` : quitte Glucose trente secondes et y revient, deux fois (574).
# `VISE="x y"` : la photo où l'on entre, une fois tout cadré (regarder `entrer.png` : un vide ne mesure rien).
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
sh_ "chown \$(stat -c %u:%g $F) '$nom'; restorecon '$nom'; sync; echo 3 > /proc/sys/vm/drop_caches"; T adb logcat -c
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
ouvrir() { sh_ am start -n $A/.MainActivity > /dev/null; sleep 12; }
# L'écran a fini de se remplir : trois captures de suite pareilles, à deux secondes ; sans l'heure du haut.
fini() {
  local d a=- b n=0; d=$(date +%s)
  while [ $n -lt 2 ] && [ $(($(date +%s) - d)) -lt "${PATIENCE:-150}" ]; do
    b=$(T adb exec-out screencap 2>/dev/null | tail -c +1500000 | md5sum); [ "$a" = "$b" ] && n=$((n + 1)) || n=0; a=$b; sleep 2
  done; [ $n = 2 ] && printf '%s s : ' $(($(date +%s) - d - 6)) || printf 'pas fini en %s s : ' "${PATIENCE:-150}"
}
cadrer() { palette "Tout%scadrer"; sleep 1; fini; }
# Choisie d'un toucher, puis cadrée (`F`).
entrer() { sh_ input tap ${VISE:-540 1100}; sleep 1; sh_ input keyevent 34; sleep 1; fini; }
image() { T adb exec-out screencap 2>/dev/null | tail -c +1500000 | md5sum; }
derriere() { avant=$(image); sh_ input keyevent 3; sleep "${DERRIERE:-30}"; }
# Le temps du lancement jusqu'à l'image quittée, au bit près : une capture prend un quart de seconde environ, c'est la finesse.
retour() {
  local t; t=$(date +%s%N); sh_ am start -n $A/.MainActivity > /dev/null
  while [ "$(image)" != "$avant" ]; do [ $((($(date +%s%N) - t) / 1000000)) -lt 30000 ] || { printf 'jamais la même image en 30 s : '; return; }; done
  printf '%s ms : ' $((($(date +%s%N) - t) / 1000000))
}
echo "document : $(($(stat -c %s "$doc") / 1000000)) Mo ; téléphone : $(sh_ "awk '/^MemTotal/{print int(\$2/1024)}' /proc/meminfo") Mo"
temps ouvrir ouvrir; temps cadrer cadrer; temps entrer entrer; temps revenir cadrer
# Quitter Glucose et y revenir, sur une photo puis sur le tableau entier (574) : son poids derrière, et le retour net.
[ -n "${DERRIERE:-}" ] && { temps derriere derriere; temps retour retour; temps entrer2 entrer; temps derriere2 derriere; temps retour2 retour; }
sh_ "logcat -d | grep -iE 'lowmemorykiller' | tail -3" | cut -c1-160
