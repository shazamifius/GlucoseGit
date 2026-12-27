#!/usr/bin/env bash
# **Toute la suite, en parts simultanées** (fiche 458) : le clippy strict, une seule compilation, puis les épreuves
# en parts qui ne dépendent pas l'une de l'autre, chacune une fois, et la garde du repos. Rend un code et un compte par part ; les
# échecs en entier. À lancer nu, dans une borne :
#   bash outils/borne.sh nix develop -c bash outils/suite.sh [dossier des sorties]
#
# **Ici, rien ne se saute** (SAUTÉE-1, fiche 557) : la carte graphique, les vidéos, un serveur X et
# le portail du bureau sont promis. Une
# épreuve à qui l'un manque tombe et le dit ; une qui se sauterait quand même rend la suite rouge.
set -u
export GLUCOSE_EXIGER_UNE_CARTE=1 GLUCOSE_EXIGER_LES_VIDEOS=1 GLUCOSE_EXIGER_LE_BUREAU=1
cd "$(dirname "$0")/.." || exit 1
D=${1:-$(mktemp -d)}; mkdir -p "$D"; rm -f "$D"/part-*
part() {
  local nom=$1 code; shift
  "$@" > "$D/part-$nom.txt" 2>&1; code=$?
  echo "$code" > "$D/part-$nom.code"
  echo "$nom : code $code, $(awk '/^test result:/{p+=$4; f+=$6} END{print p+0 " passées, " f+0 " tombées"}' "$D/part-$nom.txt")"
}
# Deux secondes, et GitHub refusait après coup : les notes, les défauts connus, le paquet.
part publication env -C outils/publication python3 -m unittest
part clippy cargo clippy --workspace --all-targets -- -D warnings
# Les binaires qu'elle construit iront aux singes (fiche 461) : la photo dit de quel code ils sont, si rien n'a bougé
# pendant la compilation. Les singes vivent dans le dépôt du relais : absents ailleurs.
singes=outils/relais/nuit.py; avant=
[ -f "$singes" ] && avant=$(python3 -I "$singes" photo)
part compile cargo test --workspace --no-run --message-format=json-render-diagnostics
[ -n "$avant" ] && [ "$(python3 -I "$singes" photo)" = "$avant" ] || avant=
if [ "$(cat "$D/part-compile.code")" = 0 ]; then
  # Celles de X11 veulent un serveur à elles : leur script le leur donne.
  part bureau cargo test -p glucose-desktop --lib --no-fail-fast -- --skip selection_x11 &
  part x11 bash outils/epreuves_x11.sh &
  part suites cargo test -p glucose-desktop --bins --test '*' --no-fail-fast &
  part autres cargo test --workspace --exclude glucose-desktop --no-fail-fast &
  wait
  part doc cargo test -p glucose-desktop --doc
  # Seule, après les autres : elle mesure le processeur du vrai programme quand rien ne change.
  part repos bash outils/pilote/essai_repos.sh "$(mktemp -d)/repos" "${CARGO_TARGET_DIR:-$PWD/target}/debug/glucose-desktop"
fi
mauvais=0
for c in "$D"/part-*.code; do
  [ "$(cat "$c")" = 0 ] && continue
  mauvais=1; echo "== ${c%.code}.txt"
  grep -hE -A12 '^error|^FAIL: |^---- .* stdout ----|^test .* FAILED|TOMBE$|pas parti$' "${c%.code}.txt" | head -80
done
# Ce qui manquait, compté par chose ; puis les épreuves qui se sont tues malgré la promesse.
manque=$(cat "$D"/part-*.txt | grep -a '^PROMESSE MANQUÉE : ' | sort | uniq -c)
[ -n "$manque" ] && echo "== il manque ici :" && echo "$manque"
muettes=$(cat "$D"/part-*.txt | grep -a '^SAUTÉE ')
echo "épreuves sautées : $(printf '%s' "$muettes" | grep -c .)"
[ -n "$muettes" ] && mauvais=1 && echo "$muettes" | head -40
[ "$mauvais" = 0 ] && [ -n "$avant" ] && python3 -I "$singes" adopter "$avant" "$D/part-compile.txt"
echo "sorties : $D"; exit $mauvais
