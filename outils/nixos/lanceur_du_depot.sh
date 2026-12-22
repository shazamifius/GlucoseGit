#!/usr/bin/env bash
# **Le geste unique qui sort le lanceur de `/etc/nixos`** (🐞 209, 210, fiche 446). Il change deux lignes :
# `glucose` y devient un renvoi vers `outils/glucose.sh`, et le service dit `glucose --toujours-ouvert`.
#   sudo bash outils/nixos/lanceur_du_depot.sh            change, reconstruit ; remet tout si ça échoue
#   bash outils/nixos/lanceur_du_depot.sh --montrer       dit ce qui changerait, sans rien toucher
# Rejoué, il ne fait rien. Un passage qu'il ne trouve pas une fois exactement : il s'arrête, sans rien toucher.
set -euo pipefail
config=/etc/nixos/configuration.nix
geste=${1:-}
case "$#:$geste" in
  0:|1:--montrer) ;;
  *) echo "usage : lanceur_du_depot.sh [--montrer]" >&2; exit 2 ;;
esac

avant=(
  '(writeShellScriptBin "glucose" (builtins.readFile ./glucose.sh))'
  'ExecStart  = "/run/current-system/sw/bin/glucose";'
)
apres=(
  '(writeShellScriptBin "glucose" '"''"'exec bash "$HOME/Projets/GlucoseGit/outils/glucose.sh" "$@"'"''"')'
  'ExecStart  = "/run/current-system/sw/bin/glucose --toujours-ouvert";'
)

texte=$(cat "$config")
for i in 0 1; do
  if [[ "$texte" == *"${apres[$i]}"* ]]; then continue; fi
  reste=${texte#*"${avant[$i]}"}
  if [ "$reste" = "$texte" ] || [[ "$reste" == *"${avant[$i]}"* ]]; then
    echo "rien n'a changé : ce passage devait s'y trouver une fois : ${avant[$i]}" >&2
    exit 1
  fi
  texte=${texte/"${avant[$i]}"/"${apres[$i]}"}
done
if [ "$texte" = "$(cat "$config")" ]; then echo "déjà fait : rien à changer"; exit 0; fi

if [ "$geste" = --montrer ]; then
  diff -u "$config" <(printf '%s\n' "$texte") || true
  exit 0
fi
[ "$(id -u)" -eq 0 ] || { echo "il faut le lancer par sudo ; rien n'a changé" >&2; exit 1; }

copie=$config.bak-avant-lanceur
cp -p "$config" "$copie"
printf '%s\n' "$texte" > "$config"
if nixos-rebuild switch; then
  echo "C'est fait : le lanceur de Glucose vit maintenant dans son dépôt."
else
  cp -p "$copie" "$config"
  echo "La reconstruction a échoué : la configuration d'avant est remise." >&2
  exit 1
fi
