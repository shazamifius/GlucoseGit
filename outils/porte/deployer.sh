#!/usr/bin/env bash
# **Déployer le relais de la porte** (fiche 363) : seulement ce qui est commité, ses épreuves vertes,
# et l'empreinte Git de ce qui part posée dans le worker (`/empreinte`) — la publication la compare
# au commit publié (`outils/publication/verifier_porte.py`) : un déploiement oublié ne passe plus.
#
#   bash outils/porte/deployer.sh
set -euo pipefail
case "$*" in
  "") ;;
  -h | --help) sed -n '2,/^set /{/^#/p}' "$0"; exit 0 ;;
  *) echo "deployer.sh : « $* » inconnu, rien n'est déployé (il ne prend aucun argument)" >&2; exit 2 ;;
esac
racine=$(cd "$(dirname "$0")/../.." && pwd)
cd "$racine"
git fetch -q origin main
if ! node --test outils/porte/test/*.test.js > /dev/null 2>&1; then
  echo "refusé : les épreuves de la porte sont rouges (node --test outils/porte/test/*.test.js)" >&2
  exit 1
fi
# Rien de non commité, HEAD déjà sur origin/main : sinon refusé, sans rien déployer.
empreinte=$(python3 -I outils/publication/verifier_porte.py --pour-deployer)
cd outils/porte
npx --yes wrangler deploy --var "EMPREINTE:$empreinte"
echo "déployé : empreinte $empreinte ; à prouver une minute plus tard : python3 -I outils/publication/verifier_porte.py"
