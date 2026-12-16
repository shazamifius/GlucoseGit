"""**La publication refuse un commit sans CI verte sur lui-même** (vitrine 2½ B, fiche 363).

Usage : python verifier_ci.py <empreinte du commit>   (GH_TOKEN et GITHUB_REPOSITORY dans l'environnement)

Les commits du relais portent `[skip ci]` : la CI se lance une fois par version (`workflow_dispatch`
sur `main`), jamais par commit. Avant de construire quoi que ce soit, la publication exige une
exécution **terminée et verte** de `ci.yml` sur **ce commit exactement** — une verte sur le commit
d'avant ne prouve rien de celui-ci.
"""
import json
import os
import sys
import urllib.request

FLUX = "ci.yml"


def verdict(executions, empreinte):
    """`(vrai ou faux, la phrase qui le dit)`, sur la liste `workflow_runs` de l'API de GitHub."""
    siennes = [e for e in executions if e.get("head_sha") == empreinte]
    if any(e.get("status") == "completed" and e.get("conclusion") == "success" for e in siennes):
        return True, f"la CI est verte sur {empreinte[:8]}"
    if not siennes:
        return False, (f"aucune CI sur {empreinte[:8]} : la lancer (Actions › CI › Run workflow, sur main) "
                       "et attendre qu'elle soit verte avant de publier")
    etats = ", ".join(sorted({e.get("conclusion") or e.get("status") or "?" for e in siennes}))
    return False, f"la CI de {empreinte[:8]} n'est pas verte ({etats}) : rien ne se publie"


def executions(depot, empreinte, jeton):
    adresse = (f"https://api.github.com/repos/{depot}/actions/workflows/{FLUX}/runs"
               f"?head_sha={empreinte}&per_page=50")
    requete = urllib.request.Request(adresse, headers={
        "Authorization": f"Bearer {jeton}", "Accept": "application/vnd.github+json"})
    with urllib.request.urlopen(requete, timeout=30) as r:
        return json.load(r)["workflow_runs"]


def main():
    empreinte = sys.argv[1]
    ok, phrase = verdict(executions(os.environ["GITHUB_REPOSITORY"], empreinte, os.environ["GH_TOKEN"]),
                         empreinte)
    print(phrase if ok else f"::error::{phrase}")
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
