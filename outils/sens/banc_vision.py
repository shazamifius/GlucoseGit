#!/usr/bin/env python3
"""Le jeu « ses citations de VISION » du banc de l'IA interne (fiche 318).

Ses mots, cités mot pour mot entre « » dans docs/VISION.md, avec pour groupe la section où ils sont
rangés (la sous-section ### si elle existe, sinon la section ##). Une citation de moins de cinq mots
(un terme, un nom de nœud) n'est pas une phrase : écartée ; une citation répétée ne compte qu'une fois.
Biais : ces groupes ont été faits par des sessions de Claude, pas par lui.

Écrit docs/banc-ia/vision.tsv (`section<TAB>citation`). Usage : python3 -I outils/sens/banc_vision.py
"""
import os, re

RACINE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")


def main():
    texte = open(os.path.join(RACINE, "docs", "VISION.md"), encoding="utf-8").read()
    section, sous, lignes, vues = "", "", [], set()
    for bloc in re.split(r"(?m)^(#{2,3} .*)$", texte):
        if bloc.startswith("## "):
            section, sous = bloc[3:].strip(), ""
            continue
        if bloc.startswith("### "):
            sous = bloc[4:].strip()
            continue
        if not section:
            continue
        groupe = sous or section
        for citation in re.findall(r"«\s*(.+?)\s*»", " ".join(bloc.split()), flags=re.S):
            citation = citation.strip(" *_")
            if len(citation.split()) < 5 or citation in vues:
                continue
            vues.add(citation)
            lignes.append(f"{groupe}\t{citation}")
    chemin = os.path.join(RACINE, "docs", "banc-ia", "vision.tsv")
    with open(chemin, "w", encoding="utf-8") as f:
        f.write("\n".join(lignes) + "\n")
    print(f"vision.tsv : {len(lignes)} citations")


if __name__ == "__main__":
    main()
