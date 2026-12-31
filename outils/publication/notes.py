"""**Les notes d'une version, telles qu'elles se publient** : `notes.md`, où la place marquée reçoit les défauts connus.

Usage : python outils/publication/notes.py <version> <fichier à écrire>

Les défauts ne s'écrivent qu'à un endroit, la page `DEFAUTS-CONNUS.md`. Deux listes tenues à la main finiraient par se
contredire : les notes y mènent donc, sans en recopier un seul. La page s'ouvre par dix gestes à faire avant d'installer.
"""
import re
import sys
from pathlib import Path

RACINE = Path(__file__).resolve().parents[2]
NOTES = RACINE / "outils/publication/notes.md"
PAGE = RACINE / "DEFAUTS-CONNUS.md"
PLACE = "{defauts}"
AVANT = "Avant d'installer : dix gestes"
GRAVE = "Ce qui peut perdre un texte, ou le montrer"
# La page de cette version, pas celle du jour : un défaut réparé depuis n'y manque pas.
ADRESSE = "https://github.com/shazamifius/GlucoseGit/blob/v{version}/DEFAUTS-CONNUS.md"
DEFAUT = re.compile(r"- \*\*(?P<titre>[^*]+[^*\s])\*\* .+ \*En attendant\* : .+")


def defauts(page):
    """`{partie: [titres]}`. Un défaut sans titre, ou qui ne dit pas quoi faire en attendant, est refusé."""
    parties, avant = {}, False
    for partie in re.split(r"(?m)^## ", page.split("\n---\n")[0])[1:]:
        nom, _, corps = partie.partition("\n")
        if nom.strip() == AVANT and not parties:
            if re.findall(r"(?m)^(\d+)\. \*\*", corps) != [str(k) for k in range(1, 11)]:
                raise ValueError(f"« {AVANT} » n'en porte pas dix, numérotés")
            avant = True
            continue
        titres = parties.setdefault(nom.strip(), [])
        for brut in re.split(r"(?m)^(?=- )", corps)[1:]:
            defaut = " ".join(brut.split())
            lu = DEFAUT.fullmatch(defaut)
            if not lu:
                raise ValueError(f"un défaut sans titre, ou sans « En attendant » : {defaut[:80]}")
            titres.append(lu["titre"])
    if not avant or not parties.get(GRAVE) or next(iter(parties)) != GRAVE:
        raise ValueError(f"la page ne commence pas par « {AVANT} », puis « {GRAVE} »")
    return parties


def encore_connu(page):
    """Ce que les notes disent des défauts : où ils sont, et combien."""
    combien = sum(map(len, defauts(page).values()))
    return (
        f"**À lire avant de lui confier vos textes** : la page [Défauts connus]({ADRESSE}). Dix gestes d'abord, un par ligne ; "
        f"puis les {combien} défauts que nous connaissons, et quoi faire en attendant."
    )


def probleme(notes, page):
    """Ce qui empêche les notes de venir de la page, ou None."""
    if notes.count(PLACE) != 1:
        return f"les notes ne portent pas {PLACE} une fois : la place des défauts connus"
    if re.search("encore connu", notes, re.IGNORECASE):
        return "un défaut connu s'écrit dans DEFAUTS-CONNUS.md, jamais dans les notes"
    try:
        defauts(page)
    except ValueError as e:
        return f"DEFAUTS-CONNUS.md : {e}"
    return None


def composer(notes, page, version):
    """Le texte publié."""
    p = probleme(notes, page)
    if p:
        raise ValueError(p)
    return notes.replace(PLACE, encore_connu(page)).replace("{version}", version)


def principal(version, sortie):
    try:
        texte = composer(NOTES.read_text(encoding="utf-8"), PAGE.read_text(encoding="utf-8"), version)
    except ValueError as e:
        print(f"::error::{e}")
        return 1
    Path(sortie).write_text(texte, encoding="utf-8", newline="\n")
    return 0


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    sys.exit(principal(*sys.argv[1:]))
