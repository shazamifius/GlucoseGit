#!/usr/bin/env bash
# Un essai de la porte contre un relais local tout neuf : bash outils/porte/essai/contre_local.sh <essai>
# Sort en échec dès qu'une ligne dit NON, ou que l'essai ne va pas au bout (fiche 262).
set -u
cd "$(dirname "$0")/.." || exit 2
port=$((8800 + RANDOM % 100))
journal=$(mktemp)
setsid npx wrangler dev --ip 127.0.0.1 --port "$port" >"$journal" 2>&1 &
serveur=$!
trap 'kill -- -"$serveur" 2>/dev/null; rm -f "$journal"' EXIT
for _ in $(seq 60); do curl -s -m 2 -o /dev/null "http://127.0.0.1:$port/" && break; sleep 1; done
curl -s -m 5 -o /dev/null "http://127.0.0.1:$port/" || { cat "$journal"; exit 2; }
sortie=$(timeout 60 node "essai/$1.mjs" "http://127.0.0.1:$port") || { echo "$sortie"; exit 1; }
echo "$sortie"
! grep -q '^NON' <<<"$sortie"
