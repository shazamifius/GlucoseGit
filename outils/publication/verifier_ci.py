"""**La publication refuse un commit sans CI verte sur lui-même**.

Usage : python verifier_ci.py <empreinte du commit>   (GH_TOKEN et GITHUB_REPOSITORY dans l'environnement)

Les commits du relais portent `[skip ci]` : la CI se lance une fois par version (`workflow_dispatch`
sur `main`), jamais par commit. Avant de construire quoi que ce soit, la publication exige une
exécution **terminée et verte** de `ci.yml` sur **ce commit exactement** — une verte sur le commit
d'avant ne prouve rien de celui-ci.

Toutes les tâches comptent, sans exception : celle qui attendait une machine que GitHub n'a pas toujours, le Mac à puce Apple,
vit à part (`mac-puce.yml`).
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


def main():
    empreinte = sys.argv[1]

    def lire(chemin):
        requete = urllib.request.Request(f"https://api.github.com/repos/{os.environ['GITHUB_REPOSITORY']}/{chemin}", headers={
            "Authorization": f"Bearer {os.environ['GH_TOKEN']}", "Accept": "application/vnd.github+json"})
        with urllib.request.urlopen(requete, timeout=30) as r:
            return json.load(r)

    ok, phrase = verdict(lire(f"actions/workflows/{FLUX}/runs?head_sha={empreinte}&per_page=50")["workflow_runs"], empreinte)
    print(phrase if ok else f"::error::{phrase}")
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
