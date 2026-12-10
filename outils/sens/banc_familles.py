#!/usr/bin/env python3
"""Les familles de son tableau (fiche 321) : chaque texte que l'IA de Glucose range dans une famille,
lu par sa porte (`glucose lire tableau=main niveau=complet`), sans rien changer. Écrit
`docs/banc-ia/familles-du-tableau.tsv` (`famille<TAB>texte`, privé) : le banc y mesure le tassement
des teintes stables ; et `docs/banc-ia/textes-du-tableau.tsv` (`agent|humain<TAB>texte`, la main qui
l'a posé) : le banc y mesure les familles faites surtout de textes d'agents."""
import json
import pathlib
import subprocess

racine = pathlib.Path(__file__).resolve().parents[2]
sortie = subprocess.run(["glucose", "lire", "tableau=main", "niveau=complet"],
                        capture_output=True, text=True, timeout=120, check=True).stdout
noeuds = json.loads(sortie)["noeuds"]
textes = [n for n in noeuds if n["sorte"] == "texte" and " ".join((n.get("texte") or "").split())]
main = lambda n: "agent" if (n.get("ecrit", {}).get("par") or ["?"])[0].startswith("agent") else "humain"
(racine / "docs/banc-ia/textes-du-tableau.tsv").write_text(
    "".join(f"{main(n)}\t{' '.join(n['texte'].split())}\n" for n in textes), encoding="utf-8")
lignes = [(n["parente"]["famille"], " ".join(n["texte"].split()))
          for n in textes if n.get("parente")]
(racine / "docs/banc-ia/familles-du-tableau.tsv").write_text(
    "".join(f"{f}\t{t}\n" for f, t in lignes), encoding="utf-8")
print(f"textes du tableau : {len(textes)}, dont {sum(main(n) == 'agent' for n in textes)} d'agents")
print(f"familles du tableau : {len(lignes)} textes, {len({f for f, _ in lignes})} familles")
