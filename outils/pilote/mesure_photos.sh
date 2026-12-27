#!/usr/bin/env bash
# **Ce que coûte un tableau de photos** : l'ouvrir, tout voir, entrer, glisser, ressortir, écrire un mot, se reposer. Par temps :
# les images dessinées, celles que l'écran a ratées, la médiane, le p99 et la pire, en millisecondes ; la mémoire du
# processus et celle de la carte graphique, au plus haut et à la fin. La copie du document s'efface en sortant.
#   bash outils/pilote/mesure_photos.sh <binaire> <document.glucose> <sorties> [VAR=valeur…]
# Le document se fabrique (`examples/fabriquer_un_grand_tableau`) : jamais le sien. `VISE="x y"` : la photo où l'on entre, une fois tout cadré
# (le milieu par défaut ; regarder `capture.png`, un vide ne mesure rien). Rien d'autre ne calcule pendant la mesure.
set -u; vise=${VISE:-960 540}
exe=$(realpath "$1"); doc=$(realpath "$2"); mkdir -p "$3"; S=$(realpath "$3"); shift 3
ici=$(cd "$(dirname "$0")" && pwd); P=$ici/piloter.sh; G() { bash "$P" "$@"; }
D=$(mktemp -d "$S/essai.XXXX"); export PILOTE_ETAT=$D/etat; T=$D/sortie/sortie.txt
trap 'G arreter >/dev/null 2>&1; cp "$T" "$S/trace.txt" 2>/dev/null; rm -rf "$D"' EXIT
B=$D/maison/state/glucose/brouillons; mkdir -p "$B"; cp "$doc" "$B/mesure.glucose"
# Le fichier sort du cache du système : l'ouverture se paie au disque, comme au premier matin.
sync "$B/mesure.glucose"; dd if="$B/mesure.glucose" iflag=nocache count=0 status=none
ms() { date +%s%3N; }
G demarrer "$D/maison" "$D/sortie" GLUCOSE_EXE="$exe" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part "$@" >/dev/null 2>&1 &
until pid=$(pgrep -n -f "^$exe" 2>/dev/null) && [ -n "$pid" ]; do sleep 0.05; done; t0=$(ms)
# Sous 2 Go de libre, l'essai s'arrête et le dit. Avec `MEMOIRE=1`, un relevé cinq fois par seconde, en Mo : l'heure, la mémoire que
# Glucose tient, celle qu'il offre au système (reprise sans rien écrire, comptée encore tant que personne n'en manque), la carte.
# **Alors les temps ne valent rien** : lire `smaps_rollup` tient la carte mémoire du processus, et une image y attend 30 à 60 ms (fiche 607).
( while [ -d "/proc/$pid" ]; do
    if [ -n "${MEMOIRE:-}" ]; then
      c=$(nvidia-smi --query-compute-apps=pid,used_memory --format=csv,noheader,nounits 2>/dev/null | awk -F', ' -v p="$pid" '$1 == p { print $2 }')
      [ -n "$c" ] || c=$(nvidia-smi 2>/dev/null | awk -v p="$pid" '$0 ~ " " p " " { sub(/MiB.*/, ""); print $NF }' | head -1)
      awk -v t="$(ms)" -v c="${c:-0}" '/^Anonymous:/ { a = $2 } /^LazyFree:/ { o = $2 } END { print t, int((a - o) / 1024), int(o / 1024), c }' "/proc/$pid/smaps_rollup" 2>/dev/null
    fi
    [ "$(awk '/^MemAvailable/ { print int($2 / 1024) }' /proc/meminfo)" -gt 2000 ] || { echo "ARRÊT : moins de 2 Go libres" >&2; kill "$pid"; }
    sleep 0.2
  done >> "$S/memoire.txt" ) & : > "$S/memoire.txt"
images() { grep -ac 'frame #' "$T" 2>/dev/null; }
# Le calme : une seconde et demie sans image neuve.
calme() { local a=-1 b; for _ in $(seq "${1:-60}"); do b=$(images); [ "$a" = "$b" ] && [ "${b:-0}" -gt 0 ] && return; a=$b; sleep 1.5; done; echo "  (jamais calme)"; }
# temps <nom> <commande…> : la joue, puis lit les images et la mémoire de ce temps-là.
temps() {
  local nom=$1 n m d f; shift; rm -f "$D/nettes.txt"; n=$(wc -l < "$T"); d=$(ms); "$@"; f=$(ms); m=$(wc -l < "$T")
  sed -n "$((n + 1)),${m}p" "$T" | grep -a 'frame #' > "$D/t.txt"
  local r; r=$(grep -oaE 'tempo_ratee=[0-9.]+' "$D/t.txt" | awk -F= '{ r += $2 } END { print r + 0 }')
  # Le travail d'une image, sans l'attente du balayage de l'écran (« tempo »).
  awk '{ t = w = 0; for (i = 1; i <= NF; i++) { split($i, a, "="); if (a[1] == "total") t = a[2] + 0; if (a[1] == "tempo") w = a[2] + 0 } print t - w }' "$D/t.txt" | sort -n | awk -v nom="$nom" -v r="$r" -v s="$(((f - d) / 100))e-1" '{ t[++n] = $1 } END {
    if (n) printf "%-10s %5.1f s, %5d images, %3d ratées, médiane %6.2f, p99 %6.2f, pire %7.2f ms", nom, s, n, r, t[int((n + 1) / 2)], t[int(n * .99) + (n < 100)], t[n]; else printf "%-10s aucune image", nom }'
  [ -s "$D/nettes.txt" ] && printf ' | nettes %d ms après' "$(cat "$D/nettes.txt")"
  printf ' | à l'"'"'écran %s photos, %s en chemin' "$(grep -oaE 'photos_vues=[0-9]+' "$D/t.txt" | tail -1 | cut -d= -f2)" "$(grep -oaE 'photos_en_chemin=[0-9]+' "$D/t.txt" | tail -1 | cut -d= -f2)"
  [ -n "${MEMOIRE:-}" ] || { echo; return; }
  awk -v d="$d" -v f="$f" '$1 >= d && $1 <= f { if ($2 > r) r = $2; if ($3 > a) a = $3; if ($4 > c) c = $4; l = $0 } END { split(l, z, " ")
    printf " | tenue %d Mo (offerte %d), carte %d ; à la fin %d (%d), %d\n", r, a, c, z[2], z[3], z[4] }' "$S/memoire.txt"
}
ouvrir() { until [ "$(images || true)" -gt 0 ] 2>/dev/null; do sleep 0.05; done; echo "première image : $(($(ms) - t0)) ms"; calme 80; }
aller_retour() { for x in "1500 700 400 300" "400 300 1500 700" "1500 300 400 800" "400 800 1500 300"; do set -- $x; G glisser "$1" "$2" "$3" "$4" 700 125; sleep 0.75; done; }
glisser() { G aller 1500 700; sleep 0.3; G milieu-presser; sleep 0.2; aller_retour; G milieu-relacher; nettes; sleep 0.5; }
# Le geste, puis l'attente : combien de temps après lui la dernière photo de l'écran est encore floue. Une seconde et demie sans image
# neuve finit aussi l'attente, et le temps s'arrête à la dernière : sans carte, son compteur ne redescend jamais.
nettes() {
  local d f z n a=-1 rien=0; d=$(ms); f=$d; for _ in $(seq 300); do
    z=$(grep -a 'frame #' "$T" | tail -1 | grep -oaE '(textures_perimees|textures_trous|photos_en_chemin|vign_perimees|vign_attente|vign_atelier)=[1-9]'); [ -n "$z" ] || { f=$(ms); break; }
    n=$(images); if [ "$n" = "$a" ]; then rien=$((rien + 1)); [ $rien -lt 30 ] || break; else a=$n; rien=0; f=$(ms); fi; sleep 0.05
  done; echo $((f - d)) > "$D/nettes.txt"
}
molette() { G molette "$1" 50; sleep 1.2; nettes; sleep 1.5; }
mot() { G porte poser-texte id=mesure-mot texte="Un mot, pour l'enregistrement." > "$D/mot.txt" 2>&1; calme 20; }
echo "document : $(($(stat -c %s "$doc") / 1000000)) Mo"
until [ -f "$T" ]; do sleep 0.05; done
temps ouvrir ouvrir; G aller $vise; sleep 0.5
temps cadrer eval 'G alt f; calme 40'
temps entrer molette -18; G capture "$S/entrer.png" moitie > /dev/null 2>&1
G aller $vise; temps glisser glisser; G capture "$S/glisser.png" moitie > /dev/null 2>&1
temps ressortir molette 18
temps revenir eval 'G alt f; calme 40'
temps mot mot
temps repos sleep 8
G capture "$S/capture.png" moitie > /dev/null 2>&1
echo "fichier après : $(($(stat -c %s "$B/mesure.glucose") / 1000000)) Mo"; grep -aiE 'panick|erreur|manqu' "$T" | sort | uniq -c | head -5
