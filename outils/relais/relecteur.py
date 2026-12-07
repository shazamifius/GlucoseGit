"""Le relecteur : ce que deux versions ont fait aux épreuves (étape 5 du plan, fiche 274).

    python3 -I outils/relais/relecteur.py <avant> [<apres>]

`<apres>` manque : le dossier de travail, tel qu'il est (avant le commit). Liste chaque épreuve
(`#[test]` en Rust, `def test…` en Python) retirée, ajoutée ou changée, avec ses assertions avant et
après ; puis ce qui demande une relecture humaine : une épreuve retirée, une assertion de moins, un
`#[ignore]` ou un `skip` ajouté, un `#[should_panic]` qui change, les cliquets touchés. Rien n'est
jugé « affaibli » à coup sûr : le relecteur, qui n'a pas écrit le code, lit ce qui est signalé.
Sort en 1 quand il y a quelque chose à relire, en 0 sinon.
"""

import re
import subprocess
import sys

CLIQUETS = "crates/glucose-desktop/tests/cliquets_suite.rs"
ASSERTION_RS = re.compile(
    r"\b(?:debug_)?(?:prop_)?assert(?:_eq|_ne)?!|\bpanic!|\bunreachable!|\.expect_err\("
)
ASSERTION_PY = re.compile(r"\bself\.assert\w*\(|\bself\.fail\(|^\s*assert\b", re.M)
ATTRIBUT_TEST = re.compile(r"#\[(?:\w+::)?test\b[^\]]*\]")
FONCTION = re.compile(r"\bfn\s+(\w+)")


def masquer(source):
    """Le même texte, commentaires et contenus de chaînes remplacés par des espaces (même longueur) :
    une accolade dans une chaîne ne compte plus."""
    sortie, i, n = list(source), 0, len(source)

    def blanchir(debut, fin):
        for k in range(debut, fin):
            if sortie[k] != "\n":
                sortie[k] = " "

    while i < n:
        c, suivant = source[i], source[i + 1] if i + 1 < n else ""
        if c == "/" and suivant == "/":
            fin = source.find("\n", i)
            fin = n if fin < 0 else fin
            blanchir(i, fin)
            i = fin
        elif c == "/" and suivant == "*":
            fin = fin_commentaire_bloc(source, i)
            blanchir(i, fin)
            i = fin
        elif c == "r" and re.match(r'r#*"', source[i:]) and not mot_avant(source, i):
            dieses = len(re.match(r"r(#*)", source[i:]).group(1))
            fermeture = '"' + "#" * dieses
            fin = source.find(fermeture, i + 2 + dieses)
            fin = n if fin < 0 else fin + len(fermeture)
            blanchir(i + 1, fin)
            i = fin
        elif c == '"':
            fin = fin_chaine(source, i)
            blanchir(i + 1, fin - 1)
            i = fin
        elif c == "'" and re.match(r"'(\\.|[^\\'])'", source[i:]):
            fin = i + len(re.match(r"'(\\.|[^\\'])'", source[i:]).group(0))
            blanchir(i + 1, fin - 1)
            i = fin
        else:
            i += 1
    return "".join(sortie)


def mot_avant(source, i):
    return i > 0 and (source[i - 1].isalnum() or source[i - 1] == "_")


def fin_commentaire_bloc(source, i):
    profondeur, k = 0, i
    while k < len(source):
        if source.startswith("/*", k):
            profondeur, k = profondeur + 1, k + 2
        elif source.startswith("*/", k):
            profondeur, k = profondeur - 1, k + 2
            if profondeur == 0:
                return k
        else:
            k += 1
    return len(source)


def fin_chaine(source, i):
    k = i + 1
    while k < len(source):
        if source[k] == "\\":
            k += 2
        elif source[k] == '"':
            return k + 1
        else:
            k += 1
    return len(source)


def corps_entre_accolades(masque, debut):
    """La fin (exclue) du bloc qui s'ouvre à la première `{` après `debut`."""
    ouverture = masque.find("{", debut)
    if ouverture < 0:
        return len(masque)
    profondeur = 0
    for k in range(ouverture, len(masque)):
        if masque[k] == "{":
            profondeur += 1
        elif masque[k] == "}":
            profondeur -= 1
            if profondeur == 0:
                return k + 1
    return len(masque)


def epreuves_rust(source):
    """nom → (attributs, corps) de chaque `#[test]` du texte."""
    masque, epreuves = masquer(source), {}
    for attribut in ATTRIBUT_TEST.finditer(masque):
        fonction = FONCTION.search(masque, attribut.end())
        if not fonction:
            continue
        debut_attributs = max(masque.rfind("}", 0, attribut.start()), masque.rfind(";", 0, attribut.start())) + 1
        fin = corps_entre_accolades(masque, fonction.end())
        nom = nom_libre(epreuves, fonction.group(1))
        epreuves[nom] = (masque[debut_attributs : fonction.start()], source[fonction.start() : fin])
    return epreuves


def epreuves_python(source):
    epreuves, lignes = {}, source.split("\n")
    for k, ligne in enumerate(lignes):
        m = re.match(r"(\s*)def (test\w*)\(", ligne)
        if not m:
            continue
        retrait, fin = len(m.group(1)), k + 1
        while fin < len(lignes) and (not lignes[fin].strip() or retrait_de(lignes[fin]) > retrait):
            fin += 1
        debut = k
        while debut > 0 and lignes[debut - 1].strip().startswith("@"):
            debut -= 1
        nom = nom_libre(epreuves, m.group(2))
        epreuves[nom] = ("\n".join(lignes[debut:k]), "\n".join(lignes[k:fin]).rstrip())
    return epreuves


def retrait_de(ligne):
    return len(ligne) - len(ligne.lstrip())


def nom_libre(epreuves, nom):
    if nom not in epreuves:
        return nom
    rang = 2
    while f"{nom}#{rang}" in epreuves:
        rang += 1
    return f"{nom}#{rang}"


def epreuves_de(chemin, source):
    if source is None:
        return {}
    if chemin.endswith(".rs"):
        return epreuves_rust(source)
    return epreuves_python(source)


def assertions(chemin, corps):
    motif = ASSERTION_RS if chemin.endswith(".rs") else ASSERTION_PY
    return len(motif.findall(masquer(corps) if chemin.endswith(".rs") else corps))


def mise_de_cote(attributs):
    return bool(re.search(r"#\[ignore\b|@unittest\.skip|@skip|\.skip\(", attributs))


def comparer_fichier(chemin, avant, apres):
    """Les lignes du rapport pour un fichier, et celles qui demandent une relecture."""
    rapport, a_relire = [], []
    ep_avant, ep_apres = epreuves_de(chemin, avant), epreuves_de(chemin, apres)
    for nom in sorted(set(ep_avant) | set(ep_apres)):
        ligne, soupcons = comparer_epreuve(chemin, nom, ep_avant.get(nom), ep_apres.get(nom))
        if ligne:
            rapport.append(ligne)
        a_relire += [f"{chemin}::{nom} — {s}" for s in soupcons]
    return rapport, a_relire


def comparer_epreuve(chemin, nom, avant, apres):
    if avant == apres:
        return None, []
    ici = f"{chemin}::{nom}"
    if avant is None:
        return f"  + {ici} ({assertions(chemin, apres[1])} assertions)", []
    n_avant = assertions(chemin, avant[1])
    if apres is None:
        return f"  − {ici} ({n_avant} assertions)", ["retirée"]
    n_apres, soupcons = assertions(chemin, apres[1]), []
    if n_apres < n_avant:
        soupcons.append(f"assertions {n_avant} → {n_apres}")
    if mise_de_cote(apres[0]) and not mise_de_cote(avant[0]):
        soupcons.append("mise de côté (ignore ou skip)")
    if ("should_panic" in avant[0]) != ("should_panic" in apres[0]):
        soupcons.append("#[should_panic] change")
    return f"  ~ {ici} (assertions {n_avant} → {n_apres})", soupcons


def git(*args):
    return subprocess.run(["git", *args], capture_output=True, text=True, check=True).stdout


def contenu(revision, chemin):
    if revision is None:
        try:
            with open(chemin, encoding="utf-8") as f:
                return f.read()
        except FileNotFoundError:
            return None
    try:
        return git("show", f"{revision}:{chemin}")
    except subprocess.CalledProcessError:
        return None


def fichiers_changes(avant, apres):
    """(chemin d'avant, chemin d'après) des fichiers .rs et .py changés, renommages suivis."""
    sortie = git("diff", "--name-status", "-M", avant, *([apres] if apres else []))
    paires = []
    for ligne in sortie.splitlines():
        champs = ligne.split("\t")
        ancien, nouveau = (champs[1], champs[2]) if len(champs) == 3 else (champs[1], champs[1])
        if nouveau.endswith((".rs", ".py")) or ancien.endswith((".rs", ".py")):
            paires.append((ancien, nouveau))
    if apres is None:
        paires += [(c, c) for c in git("ls-files", "--others", "--exclude-standard").splitlines() if c.endswith((".rs", ".py"))]
    return paires


def relire(avant, apres=None):
    rapport, a_relire = [], []
    for ancien, nouveau in fichiers_changes(avant, apres):
        r, s = comparer_fichier(nouveau, contenu(avant, ancien), contenu(apres, nouveau))
        rapport += r
        a_relire += s
        if CLIQUETS in (ancien, nouveau):
            a_relire.append(f"{CLIQUETS} — les cliquets ne se relèvent jamais : relire chaque ligne")
    return rapport, a_relire


def main(argv):
    if len(argv) not in (2, 3):
        print(__doc__.strip().split("\n\n")[1])
        return 2
    avant, apres = argv[1], argv[2] if len(argv) == 3 else None
    rapport, a_relire = relire(avant, apres)
    print(f"Épreuves changées de {avant} à {apres or 'ce qui est écrit'} : {len(rapport)}")
    print("\n".join(rapport) if rapport else "  aucune")
    if a_relire:
        print(f"\nÀ relire ({len(a_relire)}) :")
        print("\n".join(f"  ⚠ {s}" for s in a_relire))
    return 1 if a_relire else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
