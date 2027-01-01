#!/usr/bin/env python3 -I
"""Épingle chaque action des workflows par l'empreinte de son commit (OpenSSF Scorecard,
« Pinned-Dependencies ») : `uses: acteur/depot@v4` devient `uses: acteur/depot@<empreinte> # v4`.
Relançable : ce qui est déjà épinglé ne bouge pas. Pour changer de version, mettre le tag voulu
dans le commentaire et relancer avec --rafraichir.

`dtolnay/rust-toolchain` choisit sa chaîne d'outils d'après le nom de sa branche (@stable) : épinglé,
il lui faut `toolchain:` en entrée, que ce script ajoute. Y mettre ensuite le Rust de ce poste (cliquet 26).
Usage : python3 -I outils/epingler_actions.py [--rafraichir]"""
import argparse
import glob
import os
import re
import subprocess

RACINE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
USES = re.compile(r"^(\s*-?\s*uses:\s*)([\w.-]+/[\w./-]+)@(\S+)(\s*#\s*(\S+))?\s*$")
EMPREINTE = re.compile(r"^[0-9a-f]{40}$")
cache = {}


def empreinte(depot, ref):
    cle = (depot, ref)
    if cle not in cache:
        racine = "/".join(depot.split("/")[:2])
        sortie = subprocess.run(
            ["git", "ls-remote", f"https://github.com/{racine}", ref, f"{ref}^{{}}"],
            capture_output=True, text=True, check=True).stdout.split("\n")
        # une étiquette annotée se pèle (« ^{} ») jusqu'au commit
        lignes = {l.split("\t")[1]: l.split("\t")[0] for l in sortie if "\t" in l}
        trouve = [lignes[k] for k in (f"refs/tags/{ref}^{{}}", f"refs/tags/{ref}", f"refs/heads/{ref}") if k in lignes]
        if not trouve:
            sys.exit(f"{depot}@{ref} : introuvable")
        cache[cle] = trouve[0]
    return cache[cle]


def traiter(chemin, rafraichir):
    lignes = open(chemin, encoding="utf-8").read().split("\n")
    sortie, i = [], 0
    while i < len(lignes):
        l = lignes[i]
        m = USES.match(l)
        if not m or m.group(2).startswith("./"):
            sortie.append(l); i += 1; continue
        debut, depot, ref, _, etiquette = m.groups()
        if EMPREINTE.match(ref):
            if not (rafraichir and etiquette):
                sortie.append(l); i += 1; continue
            etiquette_voulue = etiquette
        else:
            etiquette_voulue = ref
        sortie.append(f"{debut}{depot}@{empreinte(depot, etiquette_voulue)} # {etiquette_voulue}")
        if depot == "dtolnay/rust-toolchain":
            indent = re.match(r"\s*", l).group(0) + ("  " if l.lstrip().startswith("-") else "")
            suite = lignes[i + 1] if i + 1 < len(lignes) else ""
            if suite.strip() == "with:":
                sortie.append(suite)
                if "toolchain:" not in "\n".join(lignes[i + 2:i + 6]):
                    sortie.append(f"{indent}  toolchain: {etiquette_voulue}")
                i += 2
                continue
            sortie.append(f"{indent}with:")
            sortie.append(f"{indent}  toolchain: {etiquette_voulue}")
        i += 1
    ecrit = "\n".join(sortie)
    if ecrit != "\n".join(lignes):
        open(chemin, "w", encoding="utf-8").write(ecrit)
        print("épinglé :", os.path.basename(chemin))


p = argparse.ArgumentParser(description=__doc__, allow_abbrev=False,
                            formatter_class=argparse.RawDescriptionHelpFormatter)
p.add_argument("--rafraichir", action="store_true", help="reprendre aussi ce qui est déjà épinglé")
rafraichir = p.parse_args().rafraichir
for f in sorted(glob.glob(os.path.join(RACINE, ".github/workflows/*.yml"))):
    traiter(f, rafraichir)
