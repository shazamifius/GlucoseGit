"""**Le brouillon est-il prêt à publier, et le retoucher sans rien lui faire perdre.**

Usage : python3 -I outils/publication/brouillon.py <version>                 (le relire)
        python3 -I outils/publication/brouillon.py <version> --notes <fichier>   (récrire son texte, puis le relire)
        (GH_TOKEN dans l'environnement ; GITHUB_REPOSITORY, s'il n'est pas celui de Glucose)

Un brouillon qu'on modifie sans redire son étiquette la perd : GitHub la remplace par « untagged-… ». Publié ainsi, le
24/12/2026, la 2.0.4-beta.27 annonçait des fichiers introuvables, et aucune mise à jour ne marchait. Ici, l'étiquette se
redit à chaque retouche ; et le brouillon se relit après, jamais avant.

Prêt : un brouillon, son étiquette est `v` et sa version, ses fichiers sont tous arrivés, et chaque adresse de
`latest.json` en désigne un, sous cette étiquette.
"""
import json
import os
import subprocess
import sys
import time

DEPOT = os.environ.get("GITHUB_REPOSITORY", "shazamifius/GlucoseGit")


def manques(release, manifeste, version, depot=DEPOT):
    """Ce qui empêche de le dire prêt : une phrase chacun ; aucune, il l'est."""
    etiquette = f"v{version}"
    dits = []
    if not release["draft"]:
        dits.append("ce n'est plus un brouillon : une version publiée ne se retouche pas")
    if release["tag_name"] != etiquette:
        dits.append(f"son étiquette est {release['tag_name']}, pas {etiquette}")
    en_route = [a["name"] for a in release["assets"] if a["state"] != "uploaded"]
    if en_route:
        dits.append(f"des fichiers ne sont pas arrivés : {', '.join(en_route)}")
    if manifeste is None:
        return dits + ["il n'a pas de latest.json"]
    if manifeste["version"] != version:
        dits.append(f"latest.json annonce la {manifeste['version']}")
    adresses = {p["url"] for p in manifeste["platforms"].values()}
    if not adresses:
        dits.append("latest.json n'annonce aucun fichier")
    racine = f"https://github.com/{depot}/releases/download/{etiquette}/"
    la = {racine + a["name"] for a in release["assets"]}
    dits += [f"latest.json annonce un fichier absent : {u}" for u in sorted(adresses - la)]
    return dits


def retouche(version, notes):
    """Ce qu'une retouche envoie : le texte, et toujours l'étiquette."""
    return {"tag_name": f"v{version}", "body": notes}


def gh(chemin, *options, entree=None):
    # Sous Windows, où la publication le lance, Python lirait la réponse dans l'alphabet du système : le texte d'un brouillon
    # n'y tient pas, et un brouillon entier passait pour pas prêt.
    return subprocess.run(
        ["gh", "api", chemin, *options], input=entree, check=True, capture_output=True, encoding="utf-8"
    ).stdout


def trouver(version):
    """La release de cette version, par son titre : son étiquette a pu se perdre."""
    for _ in range(15):
        toutes = json.loads(gh(f"repos/{DEPOT}/releases?per_page=100"))
        siennes = [r for r in toutes if r["name"] == f"Glucose {version}"]
        if siennes:
            break
        # Un brouillon qu'on vient de toucher manque quelques secondes à la liste de GitHub.
        time.sleep(2)
    if len(siennes) != 1:
        sys.exit(f"{len(siennes)} release(s) « Glucose {version} » : il en faut une")
    return siennes[0]


def lire_le_manifeste(release):
    for a in release["assets"]:
        if a["name"] == "latest.json":
            brut = "Accept: application/octet-stream"
            return json.loads(gh(f"repos/{DEPOT}/releases/assets/{a['id']}", "-H", brut))
    return None


def principal(arguments):
    if len(arguments) not in (1, 3) or arguments[1:2] not in ([], ["--notes"]):
        sys.exit(__doc__)
    version = arguments[0]
    release = trouver(version)
    if len(arguments) == 3:
        if not release["draft"]:
            sys.exit("une version publiée ne se retouche pas")
        with open(arguments[2], encoding="utf-8") as f:
            envoi = json.dumps(retouche(version, f.read()))
        la_sienne = f"repos/{DEPOT}/releases/{release['id']}"
        gh(la_sienne, "-X", "PATCH", "--input", "-", entree=envoi)
        release = json.loads(gh(la_sienne))
    dits = manques(release, lire_le_manifeste(release), version)
    if dits:
        sys.exit("PAS PRÊT\n" + "\n".join(f"- {d}" for d in dits))
    print(f"prêt : {release['tag_name']}, {len(release['assets'])} fichiers, {release['html_url']}")


if __name__ == "__main__":
    principal(sys.argv[1:])
