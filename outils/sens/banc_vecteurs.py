#!/usr/bin/env python3
"""Les vecteurs des candidats du banc qui ne tournent pas dans le noyau (fiche 318).

- potion : `minishlab/potion-multilingual-128M` (Model2Vec, MIT) — un modèle statique comme le nôtre :
  la moyenne des lignes de ses morceaux (découpeur Unigram de bge-m3, sans jetons spéciaux, 512 au
  plus), ramenée à la longueur 1.
- e5 : `intfloat/multilingual-e5-small` (MIT), un transformeur, **seulement comme plafond** : il
  demande un moteur d'inférence (onnxruntime). « query: » devant chaque texte, moyenne masquée de la
  dernière couche, longueur 1 (sa carte de modèle).

Pour chaque jeu de docs/banc-ia (`groupe<TAB>texte`), écrit dans ~/.cache/glucose-banc/vecteurs/
<candidat>/<jeu>.vec : « GVEC », u32 n, u32 d, puis n × d f32 (une ligne nulle pour un texte vide) ;
et <jeu>.temps : les secondes du plongement de tout le jeu. À lancer par outils/sens/banc.sh, dans un
nix-shell qui donne numpy, safetensors, tokenizers et onnxruntime.
"""
import os, struct, sys, time
import numpy as np

CACHE = os.path.expanduser("~/.cache/glucose-banc")
DOSSIER = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "docs", "banc-ia")
JEUX = ["alloprof", "hal", "vision", "notes-a-lui"]


def textes(jeu):
    with open(os.path.join(DOSSIER, jeu + ".tsv"), encoding="utf-8") as f:
        return [l.rstrip("\n").split("\t", 1)[1] for l in f if "\t" in l]


def potion():
    from safetensors.numpy import load_file
    from tokenizers import Tokenizer
    table = next(iter(load_file(f"{CACHE}/potion/model.safetensors").values())).astype(np.float32)
    decoupeur = Tokenizer.from_file(f"{CACHE}/potion/tokenizer.json")
    decoupeur.no_truncation()

    def plonger(lot):
        sortie = np.zeros((len(lot), table.shape[1]), np.float32)
        for i, e in enumerate(decoupeur.encode_batch(lot, add_special_tokens=False)):
            ids = e.ids[:512]
            if ids:
                v = table[ids].mean(axis=0)
                n = np.linalg.norm(v)
                sortie[i] = v / n if n > 0 else 0
        return sortie
    return plonger


def e5():
    import onnxruntime as ort
    from tokenizers import Tokenizer
    session = ort.InferenceSession(f"{CACHE}/e5/model.onnx", providers=["CPUExecutionProvider"])
    noms = {i.name for i in session.get_inputs()}
    decoupeur = Tokenizer.from_file(f"{CACHE}/e5/tokenizer.json")
    decoupeur.enable_truncation(512)

    def plonger(lot):
        sorties = []
        for debut in range(0, len(lot), 32):
            morceaux = decoupeur.encode_batch(["query: " + t for t in lot[debut:debut + 32]])
            long = max(len(e.ids) for e in morceaux)
            ids = np.array([e.ids + [1] * (long - len(e.ids)) for e in morceaux], np.int64)
            masque = np.array([[1] * len(e.ids) + [0] * (long - len(e.ids)) for e in morceaux], np.int64)
            entrees = {"input_ids": ids, "attention_mask": masque}
            if "token_type_ids" in noms:
                entrees["token_type_ids"] = np.zeros_like(ids)
            h = session.run(None, entrees)[0]
            v = (h * masque[..., None]).sum(1) / masque.sum(1, keepdims=True)
            sorties.append(v / np.linalg.norm(v, axis=1, keepdims=True))
        return np.concatenate(sorties).astype(np.float32)
    return plonger


def main():
    for nom, fabrique in [("potion", potion), ("e5", e5)]:
        dossier = os.path.join(CACHE, "vecteurs", nom)
        os.makedirs(dossier, exist_ok=True)
        plonger = None
        for jeu in JEUX:
            chemin = os.path.join(dossier, jeu + ".vec")
            if os.path.exists(chemin) and os.path.getmtime(chemin) > os.path.getmtime(os.path.join(DOSSIER, jeu + ".tsv")):
                continue
            plonger = plonger or fabrique()
            t = textes(jeu)
            debut = time.perf_counter()
            v = plonger(t)
            duree = time.perf_counter() - debut
            with open(chemin, "wb") as f:
                f.write(b"GVEC" + struct.pack("<II", *v.shape) + v.astype("<f4").tobytes())
            with open(os.path.join(dossier, jeu + ".temps"), "w") as f:
                f.write(f"{duree}\n")
            print(f"{nom} / {jeu} : {len(t)} textes, {duree:.2f} s", flush=True)


if __name__ == "__main__":
    sys.exit(main())
