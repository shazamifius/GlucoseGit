"""**Une alerte de sécurité empêche de publier** (fiche 491).

Usage : python verifier_securite.py <empreinte du commit>   (GH_TOKEN et GITHUB_REPOSITORY dans l'environnement)

`securite.yml` (les dépendances) et `codeql.yml` (le code) tournent à part de la CI, et pas à chaque commit : seulement quand
ce qu'ils lisent change, et chaque lundi. Leur dernière exécution **sur ce que ce commit contient** doit être verte :
les mêmes dossiers, les mêmes fichiers, dits par leurs empreintes dans Git. La dernière, pas une d'avant : une faille connue
depuis lundi rougit un `Cargo.lock` qui n'a pas bougé.

**CodeQL finit vert même quand il trouve** : ses alertes ouvertes se lisent à part, et une seule suffit à refuser. Une fausse
alerte s'écarte sur GitHub, avec sa raison.
"""
import json
import os
import sys
import urllib.request

# Ce que chacun lit : à la racine du dépôt, les noms dont l'empreinte dit s'il a changé.
FLUX = {
    "securite.yml": ("Cargo.lock", "deny.toml"),
    "codeql.yml": ("Cargo.lock", "crates"),
}
# Une exécution arrêtée en route ne dit rien.
MUETTES = ("cancelled", "skipped")


def verdict(flux, executions, empreintes, commit):
    """`(vrai ou faux, la phrase qui le dit)`. `executions` : de la plus récente à la plus ancienne. `empreintes(commit)` : ce que
    ce flux lit, tel que ce commit le contient."""
    voulu = empreintes(commit)
    for e in executions:
        if e.get("conclusion") in MUETTES or empreintes(e["head_sha"]) != voulu:
            continue
        sur = e["head_sha"][:8]
        if e.get("status") != "completed":
            return False, f"{flux} tourne encore sur {sur} : attendre qu'il finisse"
        if e.get("conclusion") == "success":
            return True, f"{flux} est vert, lu sur {sur}"
        return False, f"{flux} est rouge sur {sur} ({e.get('conclusion')}) : rien ne se publie"
    return False, f"{flux} n'a jamais lu ce que {commit[:8]} contient : le lancer (Actions › Run workflow, sur main)"


def des_alertes(alertes):
    """Le verdict des alertes ouvertes de CodeQL ; celles d'un autre outil (Scorecard) parlent du projet, pas du code."""
    siennes = [a for a in alertes if a.get("state") == "open" and a["tool"]["name"] == "CodeQL"]
    if not siennes:
        return True, "aucune alerte ouverte de CodeQL"
    regles = ", ".join(sorted({a["rule"]["id"] for a in siennes}))
    return False, f"{len(siennes)} alerte(s) ouverte(s) de CodeQL ({regles}) : corriger, ou écarter avec sa raison"


def lire(chemin):
    requete = urllib.request.Request(
        f"https://api.github.com/repos/{os.environ['GITHUB_REPOSITORY']}/{chemin}",
        headers={"Authorization": f"Bearer {os.environ['GH_TOKEN']}", "Accept": "application/vnd.github+json"})
    with urllib.request.urlopen(requete, timeout=30) as r:
        return json.load(r)


def main():
    commit, racines = sys.argv[1], {}

    def racine(c):
        if c not in racines:
            racines[c] = {n["path"]: n["sha"] for n in lire(f"git/trees/{c}")["tree"]}
        return racines[c]

    dits = [des_alertes(lire("code-scanning/alerts?state=open&tool_name=CodeQL&per_page=100"))]
    for flux, lus in FLUX.items():
        faites = lire(f"actions/workflows/{flux}/runs?branch=main&per_page=50")["workflow_runs"]
        dits.append(verdict(flux, faites, lambda c, lus=lus: [racine(c).get(n) for n in lus], commit))
    for ok, phrase in dits:
        print(phrase if ok else f"::error::{phrase}")
    sys.exit(0 if all(ok for ok, _ in dits) else 1)


if __name__ == "__main__":
    main()
