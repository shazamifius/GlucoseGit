#!/usr/bin/env python3
"""Tire les jeux du banc de l'IA interne (fiche 317) dans docs/banc-ia/ (le dépôt privé).

- alloprof.tsv, hal.tsv : AlloProfClusteringS2S.v2 et HALClusteringS2S.v2 (MTEB, par l'API
  datasets-server de Hugging Face), `groupe<TAB>titre` par ligne. Ils ne se redistribuent pas
  d'ici : la licence d'AlloProf est dite MIT par MTEB, CC BY-NC-SA 4.0 par ses auteurs.
- reference-wikipedia.tsv : le corpus varié du « hasard de référence », `0<TAB>texte` — le
  résumé de pages de Wikipédia en français tirées au hasard (CC BY-SA ; seuls deux nombres
  en sortiraient). Tiré une fois : un nouveau tirage changerait la référence.

Un fichier déjà là n'est pas retiré. Usage : python3 -I outils/sens/banc_tirer.py
"""
import json, os, sys, time, urllib.parse, urllib.request

DOSSIER = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "docs", "banc-ia")
AGENT = {"User-Agent": "glucose-banc/1.0 (outil de mesure)"}


def lire(url, sinon=None):
    """La réponse JSON de `url` ; après cinq échecs, `sinon` s'il est donné, sinon l'arrêt."""
    for essai in range(5):
        try:
            return json.load(urllib.request.urlopen(urllib.request.Request(url, headers=AGENT), timeout=60))
        except Exception:
            time.sleep(2 + 2 * essai)
    if sinon is not None:
        return sinon
    sys.exit(f"échec : {url}")


def propre(t):
    return " ".join(t.replace("\t", " ").split())


def mteb(jeu, fichier):
    lignes, total, off = [], None, 0
    while total is None or off < total:
        d = lire("https://datasets-server.huggingface.co/rows?dataset=" + jeu
                 + f"&config=default&split=test&offset={off}&length=100")
        total = d["num_rows_total"]
        lignes += [f'{r["row"]["labels"]}\t{propre(r["row"]["sentences"])}' for r in d["rows"]]
        off += 100
    return lignes


def wikipedia(nombre=600):
    """Le premier paragraphe de `nombre` articles de Wikipédia en français, répartis à pas fixe sur
    tout le jeu `wikimedia/wikipedia` (20231101.fr) : varié, et le même à chaque tirage."""
    base = "https://datasets-server.huggingface.co/rows?dataset=wikimedia/wikipedia&config=20231101.fr&split=train"
    total = lire(base + "&offset=0&length=1")["num_rows_total"]
    lignes, pas = [], total // (nombre // 3 + 1)
    for k in range(nombre // 3 + 1):
        for r in lire(base + f"&offset={k * pas}&length=3", {"rows": []})["rows"]:
            t = propre(r["row"]["text"].split("\n\n")[0])
            if len(t.split()) >= 8:
                lignes.append(f"0\t{t}")
    return lignes[:nombre]


def main():
    os.makedirs(DOSSIER, exist_ok=True)
    taches = {
        "alloprof.tsv": lambda: mteb("mteb/AlloProfClusteringS2S.v2", "alloprof.tsv"),
        "hal.tsv": lambda: mteb("mteb/HALClusteringS2S.v2", "hal.tsv"),
        "reference-wikipedia.tsv": wikipedia,
    }
    for fichier, tirer in taches.items():
        chemin = os.path.join(DOSSIER, fichier)
        if os.path.exists(chemin):
            continue
        lignes = tirer()
        with open(chemin, "w", encoding="utf-8") as f:
            f.write("\n".join(lignes) + "\n")
        print(f"{fichier} : {len(lignes)} textes")


if __name__ == "__main__":
    main()
