#!/usr/bin/env bash
# La couverture d'une crate, mesurée ici (fiche 308) : `bash outils/couverture.sh <crate> [filtre]`.
# Le résultat (ligne TOTAL) va dans $COUVERTURE_SORTIE (défaut : /tmp/couverture.txt). Le filtre, un
# nom d'épreuve, borne la mesure (c'est ce que prennent les sabotages).
#
# **Aucun échec n'est caché** (le chef, 10/12 : `--ignore-run-fail` est une rustine) : la mesure tombe sur
# toute épreuve qui échoue. Seules sont écartées, par leur nom, les gardes de blocage qui dépassent leur
# borne sous l'instrumentation — et la raison est écrite ici, à côté :
#   - interactions::detourer::tests::test_detourer_1_la_forme_principale_se_pose : sa boucle coupe à 60 s
#     (« le détourage ne finit pas ») et le détourage instrumenté est plus lent ; garde de terminaison,
#     jamais un budget.
set -uo pipefail
cd "$(dirname "$0")/.."
crate=${1:?crate}
filtre=${2:-}
sortie=${COUVERTURE_SORTIE:-/tmp/couverture.txt}
export CARGO_TARGET_DIR=${COUVERTURE_CIBLE:-/tmp/glucose-cov-target}
ecartees=(--skip interactions::detourer::tests::test_detourer_1_la_forme_principale_se_pose)
lib=()
[ "$crate" = glucose-desktop ] && lib=(--lib)
nix shell nixpkgs#cargo-llvm-cov nixpkgs#llvmPackages.llvm -c bash -c '
export LLVM_COV=$(command -v llvm-cov) LLVM_PROFDATA=$(command -v llvm-profdata)
nix develop -c cargo llvm-cov test -p "$0" "${@}"
' "$crate" "${lib[@]}" --summary-only -- "${ecartees[@]}" ${filtre:+"$filtre"} > "$sortie" 2>&1
code=$?
grep -E "^test .* FAILED" "$sortie"
grep -E "^TOTAL" "$sortie" | tail -1
exit $code
