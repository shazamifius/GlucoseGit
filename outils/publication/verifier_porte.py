"""**La porte en ligne est-elle celle du dépôt ?** (vitrine 2½ B, fiche 363)

Usage : python verifier_porte.py [commit]          compare la porte en ligne au commit (HEAD par défaut)
        python verifier_porte.py --pour-deployer   l'empreinte à déployer, ou le refus (pour deployer.sh)

Le 16/12, douze jours de code du relais de la porte (`outils/porte`) attendaient un déploiement sans
que personne le sache. Le déploiement reste un geste (`outils/porte/deployer.sh`), mais il pose dans
le worker l'empreinte Git de ce qu'il déploie ; le worker la dit à `/empreinte` ; la publication la
compare à celle du commit publié. Un écart : refusé.
"""
import subprocess
import sys
import urllib.error
import urllib.request
from pathlib import Path

ADRESSE = "https://glucose-porte.telemetrie.workers.dev/empreinte"
RACINE = Path(__file__).resolve().parents[2]
# Ce qui part en ligne : le code du worker et sa configuration — pas ses épreuves ni ses essais.
DEPLOYE = ["outils/porte/src", "outils/porte/wrangler.jsonc"]


def empreinte(commit="HEAD", racine=RACINE):
    """L'empreinte Git de ce qui se déploie, à ce commit : une seule, tirée de `git ls-tree`."""
    arbre = subprocess.run(["git", "ls-tree", commit, "--", *DEPLOYE], cwd=racine, check=True,
                           capture_output=True, text=True).stdout
    if arbre.count("\n") != len(DEPLOYE):
        raise SystemExit(f"le commit {commit} ne porte pas {DEPLOYE}")
    return subprocess.run(["git", "hash-object", "--stdin"], cwd=racine, check=True,
                          capture_output=True, text=True, input=arbre).stdout.strip()


def git(racine, *args):
    return subprocess.run(["git", *args], cwd=racine, capture_output=True, text=True)


def pour_deployer(racine=RACINE, distant="origin/main"):
    """`(empreinte, None)` si HEAD peut partir en ligne, sinon `(None, la raison)` : rien de non
    commité dans ce qui se déploie, et HEAD déjà sur `origin/main` — le code en ligne doit exister
    ailleurs que sur cette machine."""
    if git(racine, "status", "--porcelain", "--", *DEPLOYE).stdout.strip():
        return None, f"{' ou '.join(DEPLOYE)} a des changements non commités"
    if git(racine, "merge-base", "--is-ancestor", "HEAD", distant).returncode != 0:
        return None, f"HEAD n'est pas sur {distant} : l'envoyer d'abord (git push), puis git fetch"
    return empreinte("HEAD", racine), None


def verdict(en_ligne, attendue):
    if en_ligne == attendue:
        return True, f"la porte en ligne est celle du dépôt ({attendue[:12]})"
    return False, (f"la porte en ligne ({en_ligne[:12] or 'sans empreinte'}) n'est pas celle de ce commit "
                   f"({attendue[:12]}) : la déployer (bash outils/porte/deployer.sh) avant de publier")


def main():
    if sys.argv[1:] == ["--pour-deployer"]:
        e, raison = pour_deployer()
        if raison:
            raise SystemExit(f"refusé : {raison}")
        print(e)
        return
    attendue = empreinte(sys.argv[1] if len(sys.argv) > 1 else "HEAD")
    # Un nom à nous : Cloudflare refuse « Python-urllib » (erreur 1010), comme à verifier_serveur.py.
    requete = urllib.request.Request(ADRESSE, headers={"User-Agent": "Glucose-publication"})
    try:
        with urllib.request.urlopen(requete, timeout=30) as r:
            en_ligne = r.read(200).decode("utf-8", "replace").strip()
    except urllib.error.HTTPError as e:
        if e.code != 404:  # 404 : une porte d'avant le 16/12, qui ne connaît pas /empreinte
            raise SystemExit(f"::error::la porte n'a pas dit son empreinte ({e.code}) : rien ne se publie")
        en_ligne = ""
    ok, phrase = verdict(en_ligne, attendue)
    print(phrase if ok else f"::error::{phrase}")
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
