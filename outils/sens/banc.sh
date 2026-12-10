#!/usr/bin/env bash
# Le banc de l'IA interne (fiche 317), en une commande : tire les jeux qui manquent dans
# docs/banc-ia/ (le dépôt privé) ; prépare une fois, dans ~/.cache/glucose-banc, le même modèle à
# 256, 512 et 1 024 dimensions (430 Mo à télécharger) ; puis mesure, borné, en moins de 30 minutes.
# Les chiffres : docs/banc-ia/resultats.md.
set -euo pipefail
racine="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$racine"
timeout 1500 python3 -I outils/sens/banc_tirer.py
cache="$HOME/.cache/glucose-banc"
source_modele="https://huggingface.co/sentence-transformers/static-similarity-mrl-multilingual-v1/resolve/main/0_StaticEmbedding"
mkdir -p "$cache/0_StaticEmbedding"
modeles=()
for d in 256 512 1024; do
  if [ ! -f "$cache/sens-$d.bin" ]; then
    for f in model.safetensors tokenizer.json; do
      [ -f "$cache/0_StaticEmbedding/$f" ] || timeout 900 curl -sfL -o "$cache/0_StaticEmbedding/$f" "$source_modele/$f"
    done
    timeout 900 nix-shell -p "python3.withPackages(p:[p.numpy p.safetensors])" --run \
      "python3 -I outils/sens/convertir.py '$cache/0_StaticEmbedding' '$cache/sens-$d.bin' $d"
  fi
  modeles+=("$cache/sens-$d.bin")
done
BANC_MODELES="$(IFS=:; echo "${modeles[*]}")" SORTIE_BRUTE=1 timeout 1800 bash outils/borne.sh \
  nix develop -c cargo test -p glucose-core --test banc_ia_suite -- --ignored --nocapture banc_ia
echo "Les chiffres : $racine/docs/banc-ia/resultats.md"
