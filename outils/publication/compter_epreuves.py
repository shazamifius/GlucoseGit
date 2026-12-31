"""**Le compte des épreuves, joint à chaque version** (reproche 29 de la fiche 495).

Usage : python compter_epreuves.py <empreinte du commit> <version> <fichier à écrire>   (GH_TOKEN et GITHUB_REPOSITORY)

GitHub efface ses journaux après un temps ; la version, elle, reste. Le fichier dit, machine par machine, combien d'épreuves
la CI verte de **ce commit** a passées, et combien elle en a laissé de côté. Il se lit dans les journaux de la CI, jamais dans
un nombre écrit à la main. Rien de lu, ou une épreuve tombée : la publication s'arrête, l'instrument ou la CI ment.
"""
import json
import os
import re
import sys
import urllib.error
import urllib.request

from verifier_ci import FLUX

RUST = re.compile(r"test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored;")
NODE = re.compile(r"(?:#|ℹ) (pass|fail|skipped) (\d+)\s*$", re.M)
PYTHON = re.compile(r"Ran (\d+) tests? in ")
# Le verdict seul sur sa ligne, l'heure de GitHub devant : le 31/12, le titre d'une épreuve verte en citait un, et la 54 fut refusée.
PYTHON_TOMBE = re.compile(r"^(?:\S+Z )?FAILED \(([^)]*)\)\s*$", re.M)


def compter(journal):
    """`(passées, tombées, de côté)`, toutes suites confondues, dans le journal d'une tâche."""
    passees = tombees = cote = 0
    for p, t, c in RUST.findall(journal):
        passees, tombees, cote = passees + int(p), tombees + int(t), cote + int(c)
    for quoi, n in NODE.findall(journal):
        n = int(n)
        passees, tombees, cote = (passees + n * (quoi == "pass"), tombees + n * (quoi == "fail"),
                                  cote + n * (quoi == "skipped"))
    verdicts = " ".join(PYTHON_TOMBE.findall(journal))
    ratees = sum(int(n) for n in re.findall(r"(?:failures|errors)=(\d+)", verdicts))
    return passees + sum(map(int, PYTHON.findall(journal))) - ratees, tombees + ratees, cote


def rapport(taches, empreinte, version, adresse, quand):
    """Le texte à joindre, des `(nom, journal)` de la CI — ou une erreur."""
    comptes = [(nom, *compter(journal)) for nom, journal in taches]
    comptes = [c for c in comptes if any(c[1:])]
    if not sum(c[1] for c in comptes):
        raise ValueError("aucune épreuve lue dans les journaux de la CI")
    if any(c[2] for c in comptes):
        raise ValueError("une épreuve est tombée : " + ", ".join(c[0] for c in comptes if c[2]))
    large = max(len(c[0]) for c in comptes)
    lignes = [f"  {nom:<{large}}  {p:>6} passées   {c:>4} de côté" for nom, p, _, c in comptes]
    return "\n".join([
        f"Glucose {version} : les épreuves de sa CI",
        "",
        f"Le commit : {empreinte}",
        f"La CI     : {adresse}",
        f"Finie le  : {quand}",
        "",
        *lignes,
        f"  {'en tout':<{large}}  {sum(c[1] for c in comptes):>6} passées   {sum(c[3] for c in comptes):>4} de côté",
        "",
        "Aucune n'est tombée : la publication refuse un commit dont la CI n'est pas verte. « De côté » : une épreuve écrite",
        "pour être lancée à la main (une mesure, une autre machine). La même épreuve compte une fois par machine.",
        "",
    ])


class SansSuivre(urllib.request.HTTPRedirectHandler):
    """Un journal se lit ailleurs que chez GitHub : on y va soi-même, sans y porter la clé."""

    def redirect_request(self, *_):
        return None


def lire(chemin):
    requete = urllib.request.Request(f"https://api.github.com/repos/{os.environ['GITHUB_REPOSITORY']}/{chemin}", headers={
        "Authorization": f"Bearer {os.environ['GH_TOKEN']}", "Accept": "application/vnd.github+json"})
    try:
        reponse = urllib.request.build_opener(SansSuivre).open(requete, timeout=60)
    except urllib.error.HTTPError as e:
        if e.code not in (302, 307):
            raise
        reponse = urllib.request.urlopen(e.headers["Location"], timeout=60)
    with reponse as r:
        return r.read().decode("utf-8", "replace")


def celle_du_commit(executions):
    """La CI verte ; sans elle, la plus récente : la garde d'avant (verifier_ci) l'a excusée, ou n'aurait pas laissé venir ici."""
    return next((e for e in executions if e.get("conclusion") == "success"), executions[0])


def main():
    empreinte, version, sortie = sys.argv[1:4]
    siennes = json.loads(lire(f"actions/workflows/{FLUX}/runs?head_sha={empreinte}&per_page=50"))["workflow_runs"]
    sienne = celle_du_commit(siennes)
    taches = json.loads(lire(f"actions/runs/{sienne['id']}/jobs?per_page=100"))["jobs"]
    journaux = [(t["name"], lire(f"actions/jobs/{t['id']}/logs")) for t in taches if t.get("conclusion") == "success"]
    try:
        texte = rapport(journaux, empreinte, version, sienne["html_url"], sienne["updated_at"])
    except ValueError as e:
        print(f"::error::{e}")
        sys.exit(1)
    with open(sortie, "w", encoding="utf-8") as f:
        f.write(texte)
    print(texte)


if __name__ == "__main__":
    main()
