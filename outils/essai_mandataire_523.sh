#!/usr/bin/env bash
# **Derrière un vrai mandataire** (fiche 523) : deux `tinyproxy` sur cette machine, l'un ouvert, l'autre à mot de passe ; la liaison
# continue et une demande web passent par eux, et le journal du mandataire le prouve. Le réseau est vrai (example.com).
#
#   bash outils/borne.sh nix develop -c bash outils/essai_mandataire_523.sh
set -eu
[ $# -eq 0 ] || { sed -n '2,6p' "$0"; exit 2; }
cd "$(dirname "$0")/.."
D=$(mktemp -d)
T=$(nix build --inputs-from . nixpkgs#tinyproxy --print-out-paths --no-link)/bin/tinyproxy
IP=$(ip -4 route get 1.1.1.1 | sed -n 's/.* src \([0-9.]*\).*/\1/p')
PIDS=()
trap 'kill "${PIDS[@]}" 2> /dev/null || true; rm -rf "$D"' EXIT
lancer() { # nom port [ligne]
  printf 'Port %s\nListen %s\nTimeout 60\nLogFile "%s"\nLogLevel Connect\nAllow %s\n%s\n' \
    "$2" "$IP" "$D/$1.log" "$IP" "${3:-}" > "$D/$1.conf"
  "$T" -d -c "$D/$1.conf" > /dev/null &
  PIDS+=($!)
}
lancer ouvert 18523
lancer ferme 18524 'BasicAuth essai mot-de-passe'
sleep 1
E=plateforme::websocket::tests::mandataire_523_un_websocket_passe_par_un_vrai_mandataire
essai() {
  env -u no_proxy -u NO_PROXY -u https_proxy -u all_proxy ESSAI_IP="$IP" "$@" \
    cargo test -p glucose-desktop --lib -- --ignored --exact "$E" 2>&1 | grep -E '^test |panicked|^error'
}
echo "== ouvert"
essai http_proxy="http://$IP:18523" HTTPS_PROXY="http://$IP:18523"
grep -E "CONNECT" "$D/ouvert.log" | cut -c1-120
echo "== avec le mot de passe"
essai http_proxy="http://essai:mot-de-passe@$IP:18524" HTTPS_PROXY="http://essai:mot-de-passe@$IP:18524"
echo "== sans le mot de passe"
essai ESSAI_REFUS="un nom et un mot de passe" http_proxy="http://$IP:18524"
echo "== avec un mauvais"
essai ESSAI_REFUS="refuse ce nom" http_proxy="http://essai:faux@$IP:18524"
echo "== NO_PROXY : en direct, rien de neuf au journal du mandataire"
avant=$(wc -l < "$D/ouvert.log")
essai http_proxy="http://$IP:18523" HTTPS_PROXY="http://$IP:18523" no_proxy="$IP,example.com"
echo "lignes de plus : $(($(wc -l < "$D/ouvert.log") - avant))"
