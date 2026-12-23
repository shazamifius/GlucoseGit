#!/usr/bin/env bash
# **Ce que coûte à l'image de zoomer à la molette**, sur une copie d'un document : tout le tableau cadré, on entre au
# milieu jusqu'à lire, on ressort, deux fois. Par sens : les images dessinées, celles que l'écran a ratées, la médiane,
# le p99 et la pire, en millisecondes, puis les postes des cinq pires images. Une mesure seule ne dit rien : jouer deux
# binaires en alternance, sans rien d'autre qui calcule sur la machine. La copie s'efface en sortant ; aucune image du
# document n'est prise.
#   bash outils/pilote/mesure_zoom.sh <binaire> [document.glucose] [VAR=valeur…]
set -u
exe=$1; ici=$(cd "$(dirname "$0")" && pwd); P=$ici/piloter.sh; doc=${2:-$ici/../../GLUCOSE PROJET.glucose}; shift; [ $# -gt 0 ] && shift
D=$(mktemp -d /tmp/gp.zoom.XXXX); export PILOTE_ETAT=$D/etat; T=$D/sortie/sortie.txt
G() { bash "$P" "$@"; }
trap 'G arreter >/dev/null 2>&1; rm -rf "$D"' EXIT
mkdir -p "$D/maison/state/glucose/brouillons"; cp "$doc" "$D/maison/state/glucose/brouillons/mesure.glucose"
G demarrer "$D/maison" "$D/sortie" GLUCOSE_EXE="$exe" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part "$@" >/dev/null 2>&1
for _ in $(seq 60); do [ "$(grep -ac 'frame #' "$T" 2>/dev/null)" -gt 3 ] && break; sleep 0.5; done; sleep 4
G aller 960 540; sleep 0.3; G alt f; sleep 3
# L'échelle montrée par la dernière image, en millionièmes.
echelle() { grep -a 'frame #' "$T" | tail -1 | grep -oaE 'vue_echelle_ppm=[0-9]+' | cut -d= -f2; }
cadree=$(echelle)
# sens <nom> <crans> : zoome, puis lit les images de ce temps.
sens() {
  n=$(wc -l < "$T"); G molette "$2" 50; sleep 2.6; m=$(wc -l < "$T")
  sed -n "$((n + 1)),${m}p" "$T" | grep -a 'frame #' >> "$D/$1.txt"
}
for _ in 1 2; do sens entrer -18; de_pres=$(echelle); sleep 1; sens sortir 18; sleep 1; done
echo "l'échelle, en millionièmes : cadrée $cadree, de près $de_pres"
[ "${de_pres:-0}" -gt $((${cadree:-0} * 2)) ] || { echo "la vue n'a pas zoomé : la mesure ne vaut rien"; exit 1; }
for s in entrer sortir; do
  grep -oaE 'total=[0-9.]+' "$D/$s.txt" | cut -d= -f2 | sort -n | awk -v nom="$s" -v r="$(grep -oaE 'tempo_ratee=[0-9.]+' "$D/$s.txt" | awk -F= '{ r += $2 } END { print r + 0 }')" '
    { t[++n] = $1 } END { printf "%s : %d images, %d ratées, médiane %.2f, p99 %.2f, pire %.2f ms\n", nom, n, r, t[int((n + 1) / 2)], t[int(n * .99) + (n < 100)], t[n] }'
  sed 's/.*total=\([0-9.]*\)ms/\1/' "$D/$s.txt" | sort -rn | head -5 | awk '{ printf "   %s ms :", $1; for (i = 2; i <= NF; i++) { split($i, a, "="); if (a[2] + 0 >= 0.8) printf " %s", $i } print "" }' | cut -c1-600
done
