#!/usr/bin/env python3
"""Le jeu « ses membranes » du banc (le chef, 10/12 22 h 17 ; fiche 319) : les textes qu'il a écrits
lui-même dans une membrane qu'il a créée lui-même — son regroupement à lui, le seul qui ne passe
pas par nous. Lu par sa porte (`glucose lire tableau=main niveau=complet`), sans rien changer.

Un texte est à lui si aucune de ses mains n'est un agent (« humain » ou le nom d'un de ses
appareils) ; une membrane est à lui si sa première main (qui l'a posée) n'en est pas un. Son groupe
est la membrane qui le contient directement. Écrit `docs/banc-ia/membranes-a-lui.tsv`
(`groupe<TAB>texte`, privé) et dit combien.
"""
import json
import pathlib
import subprocess
import sys

racine = pathlib.Path(__file__).resolve().parents[2]


def a_lui(mains):
    return bool(mains) and not any(m.startswith("agent") for m in mains)


def main():
    sortie = subprocess.run(
        ["glucose", "lire", "tableau=main", "niveau=complet"],
        capture_output=True, text=True, timeout=120, check=True,
    ).stdout
    noeuds = json.loads(sortie)["noeuds"]
    siennes = {
        n["id"]: n for n in noeuds
        if n["sorte"] == "membrane" and a_lui(n.get("ecrit", {}).get("par", [])[:1])
    }
    lignes = []
    for n in noeuds:
        texte = " ".join((n.get("texte") or "").split())
        if n["sorte"] != "texte" or not texte or n.get("membrane") not in siennes:
            continue
        if a_lui(n.get("ecrit", {}).get("par", [])):
            lignes.append((n["membrane"], texte))
    groupes = {}
    for g, _ in lignes:
        groupes[g] = groupes.get(g, 0) + 1
    gardes = [(g, t) for g, t in lignes if groupes[g] >= 2]
    (racine / "docs/banc-ia/membranes-a-lui.tsv").write_text(
        "".join(f"{g}\t{t}\n" for g, t in gardes), encoding="utf-8")
    print(f"ses membranes : {len(siennes)} à lui ; {len(lignes)} textes à lui dedans, "
          f"{len(gardes)} dans {sum(1 for c in groupes.values() if c >= 2)} membranes "
          f"d'au moins deux (les autres, seuls, ne disent aucune paire)")


if __name__ == "__main__":
    sys.exit(main())
