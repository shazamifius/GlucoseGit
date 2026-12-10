#!/usr/bin/env bash
# Le banc de l'IA interne (fiche 317), en une commande : tire les jeux qui manquent dans
# docs/banc-ia/ (le dépôt privé) et ses citations de VISION ; prépare une fois, dans ~/.cache/glucose-banc, le même modèle à
# 256, 512 et 1 024 dimensions (430 Mo à télécharger) ; puis mesure, borné, en moins de 30 minutes.
# Les chiffres : docs/banc-ia/resultats.md.
set -euo pipefail
racine="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$racine"
timeout 1500 python3 -I outils/sens/banc_tirer.py
python3 -I outils/sens/banc_vision.py
# Ses membranes (fiche 319) : lues par sa porte, si son Glucose est ouvert ; sinon le jeu d'avant reste.
timeout 120 python3 -I outils/sens/banc_membranes.py || echo "ses membranes : son Glucose ne répond pas"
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
# Les candidats hors du noyau (fiche 318) : potion-multilingual-128M et, comme plafond seulement,
# multilingual-e5-small ; leurs vecteurs se calculent une fois par jeu.
mkdir -p "$cache/potion" "$cache/e5"
for f in model.safetensors tokenizer.json; do
  [ -f "$cache/potion/$f" ] || timeout 900 curl -sfL -o "$cache/potion/$f" "https://huggingface.co/minishlab/potion-multilingual-128M/resolve/main/$f"
done
for f in model.onnx tokenizer.json; do
  [ -f "$cache/e5/$f" ] || timeout 900 curl -sfL -o "$cache/e5/$f" "https://huggingface.co/intfloat/multilingual-e5-small/resolve/main/onnx/$f"
done
timeout 1200 nix-shell -p "python3.withPackages(p:[p.numpy p.safetensors p.tokenizers p.onnxruntime])" \
  --run "python3 -I outils/sens/banc_vecteurs.py"
# La table de l'IDF que Glucose embarque (fiche 320), refaite du corpus de référence ; si elle change,
# git status le montre, et la mesure qui suit la lit déjà.
timeout 1200 bash outils/borne.sh nix develop -c cargo test -p glucose-core --test banc_ia_suite -- \
  --ignored --exact lettres_idf_se_refait
BANC_MODELES="$(IFS=:; echo "${modeles[*]}")" SORTIE_BRUTE=1 timeout 1800 bash outils/borne.sh \
  nix develop -c cargo test -p glucose-core --test banc_ia_suite -- --ignored --nocapture --exact banc_ia
echo "Les chiffres : $racine/docs/banc-ia/resultats.md"
