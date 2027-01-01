#!/usr/bin/env bash
# **Glucose sur une machine sans carte graphique, mesuré** : le vrai programme, un vrai
# document, un écran (sous Linux, un serveur X qui n'en a pas), et sa chronique — le temps de chaque geste, au centile.
#
#   bash outils/mesurer_sans_carte.sh <glucose-desktop> <document.glucose> <dossier neuf des sorties>
#
# Sur une machine qui a une carte, il ne prouve rien : `.github/workflows/sans-carte.yml` le joue chez GitHub, dont les
# machines n'en ont pas. **Il échoue si une vraie carte a répondu, ou si aucun geste n'est mesuré.**
# Ce qu'il ne dit pas : le rythme d'un écran (Xvfb n'en a pas), ni une machine plus lente que celle-là, que le résumé nomme.
set -u
exe=$(realpath "$1"); doc=$(realpath "$2"); D=$3
[ -e "$D" ] && { echo "$D existe déjà : un dossier neuf" >&2; exit 2; }
mkdir -p "$D/maison/state/glucose" "$D/temp"; D=$(realpath "$D")
printf 'envoyer=non\nvue=oui\ninstallation=%032x\n' 3 > "$D/maison/state/glucose/telemetrie.txt"
cp "$doc" "$D/essai.glucose"
# Tout voir, plonger, traverser, remonter : ce que fait une main. Les pauses laissent chaque vol finir.
printf '%s\n' '4 tout-cadrer' '7 voler 0 0 1' '10 voler 3000 1500 1' '13 voler 3000 1500 3' '16 voler 0 0 0.3' '19 tout-cadrer' '23 quitter' > "$D/scenario.txt"
export GLUCOSE_MISE_A_JOUR=non
if [ "${OS:-}" = Windows_NT ]; then
  # Windows a son écran, même sur les machines de GitHub ; ses dossiers se disent à sa façon.
  mkdir -p "$D/maison/Glucose" "$D/maison/appdata"; cp "$D/maison/state/glucose/telemetrie.txt" "$D/maison/Glucose/"
  USERPROFILE=$(cygpath -w "$D/maison") LOCALAPPDATA=$(cygpath -w "$D/maison") APPDATA=$(cygpath -w "$D/maison/appdata") TEMP=$(cygpath -w "$D/temp") TMP=$(cygpath -w "$D/temp") \
    GLUCOSE_SCENARIO=$(cygpath -w "$D/scenario.txt") timeout 90 "$exe" "$(cygpath -w "$D/essai.glucose")" > "$D/sortie.txt" 2>&1
else
  e=${ECRAN:-87}   # un autre numéro pour deux mesures à la fois
  Xvfb ":$e" -screen 0 1920x1080x24 -nolisten tcp -noreset > "$D/xvfb.txt" 2>&1 & ecran=$!
  trap 'kill "$ecran" 2>/dev/null' EXIT
  for _ in $(seq 50); do [ -S /tmp/.X11-unix/X$e ] && break; sleep 0.1; done
  env -u WAYLAND_DISPLAY DISPLAY=":$e" HOME="$D/maison" XDG_STATE_HOME="$D/maison/state" XDG_DATA_HOME="$D/maison/data" \
    XDG_CONFIG_HOME="$D/maison/config" XDG_CACHE_HOME="$D/maison/cache" TMPDIR="$D/temp" \
    GLUCOSE_SCENARIO="$D/scenario.txt" timeout 90 "$exe" "$D/essai.glucose" > "$D/sortie.txt" 2>&1
fi
code=$?
chronique=$(find "$D/temp" -name derniere-session.txt | head -1)
[ "$code" = 0 ] && [ -n "$chronique" ] || { echo "Glucose a fini par $code, sans chronique" >&2; tail -20 "$D/sortie.txt" >&2; exit 1; }
carte=$(grep -E 'carte graphique|^\[Glucose\] carte :' "$D/sortie.txt" | tail -1 | cut -c1-200 || true)
if grep -qiE 'nvidia|radeon|geforce|intel\(r\)|apple' <<< "$carte"; then
  echo "une vraie carte graphique a répondu ($carte) : rien n'est prouvé ici" >&2; exit 1
fi
grep -q '^  zoomer\|^  voler\|^  repos' "$chronique" || { echo "aucun geste dans la chronique" >&2; exit 1; }
echo "La machine : $(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2 | xargs), $(nproc) fils ; ${carte:-aucune carte}"
for partie in 'La machine, telle' 'Ce que chaque geste coute'; do
  awk -v titre="$partie" 'index($0, titre) {dit = 1} dit && index($0, "Ou va le temps") {exit} dit && index($0, "Ce que l.ecran") {exit} dit {print; if (++n > 14) exit}' "$chronique"
done
