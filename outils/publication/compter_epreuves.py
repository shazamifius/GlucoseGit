"""**Le compte des épreuves, joint à chaque version** (reproche 29 de la fiche 495).

Usage : python compter_epreuves.py <empreinte du commit> <version> <fichier à écrire>   (GH_TOKEN et GITHUB_REPOSITORY)

GitHub efface ses journaux après un temps ; la version, elle, reste. Le fichier dit, machine par machine, combien d'épreuves
la CI verte de **ce commit** a passées, et combien elle en a laissé de côté. Il se lit dans les journaux de la CI, jamais dans
un nombre écrit à la main. Rien de lu, ou une épreuve tombée : la publication s'arrête, l'instrument ou la CI ment.
"""
import json
import os
import re
import subprocess
import sys

from verifier_ci import executions

RUST = re.compile(r"test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored;")
NODE = re.compile(r"(?:#|ℹ) (pass|fail|skipped) (\d+)\s*$", re.M)
PYTHON = re.compile(r"Ran (\d+) tests? in ")
PYTHON_TOMBE = re.compile(r"FAILED \((?:failures|errors)=(\d+)")


def compter(journal):
    """`(passées, tombées, de côté)`, toutes suites confondues, dans le journal d'une tâche."""
    passees = tombees = cote = 0
    for p, t, c in RUST.findall(journal):
        passees, tombees, cote = passees + int(p), tombees + int(t), cote + int(c)
    for quoi, n in NODE.findall(journal):
        n = int(n)
        passees, tombees, cote = (passees + n * (quoi == "pass"), tombees + n * (quoi == "fail"),
                                  cote + n * (quoi == "skipped"))
    ratees = sum(map(int, PYTHON_TOMBE.findall(journal)))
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


def gh(chemin):
    """L'API de GitHub par son outil : lui suit la redirection des journaux sans y porter la clé."""
    return subprocess.run(["gh", "api", chemin], check=True, capture_output=True, text=True, encoding="utf-8").stdout


def main():
    empreinte, version, sortie = sys.argv[1:4]
    depot = os.environ["GITHUB_REPOSITORY"]
    verte = next(e for e in executions(depot, empreinte, os.environ["GH_TOKEN"])
                 if e["head_sha"] == empreinte and e.get("conclusion") == "success")
    taches = json.loads(gh(f"repos/{depot}/actions/runs/{verte['id']}/jobs?per_page=100"))["jobs"]
    journaux = [(t["name"], gh(f"repos/{depot}/actions/jobs/{t['id']}/logs")) for t in taches
                if t.get("conclusion") == "success"]
    try:
        texte = rapport(journaux, empreinte, version, verte["html_url"], verte["updated_at"])
    except ValueError as e:
        print(f"::error::{e}")
        sys.exit(1)
    with open(sortie, "w", encoding="utf-8") as f:
        f.write(texte)
    print(texte)


if __name__ == "__main__":
    main()
