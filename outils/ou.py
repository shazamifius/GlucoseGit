#!/usr/bin/env python3
"""**Où est-ce, dans le code ?** (fiches 641 et 648) Cinq endroits au plus, sans ouvrir un fichier.

    python3 -I outils/ou.py <mots>      « ou.py qui répond aux IA d'un canevas partagé »

Chaque endroit : son fichier et sa ligne, qui l'appelle (←), ce qu'il appelle (→, un seul saut), et la phrase de son commentaire.
Reformuler vaut mieux que lire : posée telle quelle, une question ne trouve que trois fois sur dix. Puis lire la fonction, pas le
fichier. Aucune dépendance, aucun compilateur ; les signatures se lisent ligne à ligne, le code suivant `cargo fmt`.
"""
import math
import os
import re
import sys
import unicodedata
from collections import Counter

FN = re.compile(r"^(\s*)(pub(?:\([^)]*\))? )?(?:const |async |unsafe |extern \"[^\"]*\" )*(fn|struct|enum|trait) (\w+)")
MOTS = re.compile(r"[a-z0-9]+")
# Les mots qui ne disent rien d'un endroit.
VIDES = set(
    """a au aux avec ce ces cet cette comment dans de des du elle en est et fn fonction glucose il ils je la le les leur lui ma mais
    me ne nous on ou par pas plus pour pub qu quand que quel quelle quelles quels qui quoi s sa sans se ses si son sont sous sur
    te tout toute tous toutes un une vers y c d l n m t j code fait faire decide decident calcule""".split()
)


def simple(texte):
    """Sans accent ni majuscule, l'apostrophe séparant les mots."""
    plat = unicodedata.normalize("NFD", texte.lower().replace("œ", "oe"))
    return "".join(c for c in plat if not unicodedata.combining(c))


def racine(mot):
    """Un pluriel, un verbe conjugué : le même mot. Grossier, et le même des deux côtés."""
    for fin in ("ement", "ations", "ation", "eront", "erait", "aient", "ees", "ent", "ant", "ait", "ons", "ez", "er", "ee",
                "es", "ir", "it", "is", "e", "s", "t"):
        if mot.endswith(fin) and len(mot) - len(fin) >= 4:
            return mot[: -len(fin)]
    return mot


def mots(texte):
    return [racine(m) for m in MOTS.findall(simple(texte)) if len(m) > 1 and m not in VIDES]


def les_fichiers(depot):
    for ou, dossiers, noms in os.walk(os.path.join(depot, "crates")):
        dossiers[:] = sorted(d for d in dossiers if d not in ("target", "tests", "bench", "vendor"))
        for nom in sorted(noms):
            if nom.endswith(".rs") and not re.search(r"(^|_)tests?\.rs$", nom):
                yield os.path.relpath(os.path.join(ou, nom), depot)


def lire(depot, chemin):
    """Un fichier : son en-tête, et chacun de ses endroits (nom, ligne, commentaire, corps)."""
    with open(os.path.join(depot, chemin), encoding="utf-8", errors="replace") as f:
        lignes = f.read().split("\n")
    for i, l in enumerate(lignes):
        if l.startswith("#[cfg(test)]") and i + 1 < len(lignes) and re.match(r"(pub\S* )?mod \w+ \{", lignes[i + 1]):
            lignes = lignes[:i]
            break
    entete = " ".join(l[3:].strip() for l in lignes if l.startswith("//!"))
    endroits, commentaire = [], []
    for i, l in enumerate(lignes):
        s = l.strip()
        if s.startswith("///"):
            commentaire.append(s[3:].strip())
            continue
        if s.startswith("#["):
            continue
        m = FN.match(l)
        if m and "#[cfg(test)]" not in "".join(lignes[max(0, i - 2):i]):
            fin = i + 1
            marge = m.group(1)
            while fin < len(lignes) and not re.match(rf"{marge}\}}", lignes[fin]) and not lignes[fin - 1].endswith(";"):
                fin += 1
            endroits.append({
                "nom": m.group(4), "sorte": m.group(3), "pub": bool(m.group(2)), "ligne": i + 1,
                "dit": " ".join(commentaire), "corps": "\n".join(lignes[i:min(fin, i + 200)]),
            })
        commentaire = []
    return {"entete": entete, "endroits": endroits, "texte": "\n".join(lignes)}


def carte(depot):
    """Tout le dépôt, relu : 1,5 s sur ce poste. Rien ne se garde, rien ne se périme."""
    return {c: lire(depot, c) for c in les_fichiers(depot)}


# Plus long, il se lirait au lieu de se suivre.
REPONSE_MAX = 1990
POIDS = (("nom", 5.0), ("dit", 3.0), ("fichier", 1.5), ("corps", 0.6))


def compter(la_carte):
    """Chaque endroit, et combien de fois chacun de ses champs dit chaque mot."""
    docs = []
    for chemin, f in la_carte.items():
        du_fichier = Counter(mots(chemin.replace("/", " ").replace("_", " ") + " " + f["entete"]))
        for e in f["endroits"]:
            champs = {
                "nom": Counter(mots(e["nom"].replace("_", " "))),
                "dit": Counter(mots(e["dit"])),
                "fichier": du_fichier,
                "corps": Counter(mots(e["corps"].replace("_", " "))),
            }
            docs.append((chemin, e, champs))
    return docs


def ou(la_carte, question, combien=5, docs=None):
    """**Les meilleurs endroits** : BM25 sur le nom, le commentaire, le corps, et ce que dit le fichier de lui ; deux au plus par
    fichier, pour que cinq réponses ne disent pas cinq fois la même."""
    poids, docs = POIDS, docs or compter(la_carte)
    voulus = list(dict.fromkeys(mots(question)))
    moyennes = {c: sum(sum(d[2][c].values()) for d in docs) / max(1, len(docs)) for c, _ in poids}
    rares = {}
    for m in voulus:
        n = sum(1 for d in docs if any(m in d[2][c] for c, _ in poids))
        rares[m] = math.log(1 + (len(docs) - n + 0.5) / (n + 0.5))
    notes = []
    for chemin, e, champs in docs:
        note = 0.0
        for m in voulus:
            vu = 0.0
            for c, p in poids:
                k = champs[c][m]
                if k:
                    long = sum(champs[c].values()) / max(1.0, moyennes[c])
                    vu += p * k / (0.25 + 0.75 * long)
            note += rares[m] * vu / (1.2 + vu)
        notes.append((note, chemin, e))
    notes.sort(key=lambda n: (-n[0], n[1], n[2]["ligne"]))
    gardes, par_fichier = [], Counter()
    for n in notes:
        par_fichier[n[1]] += 1
        if par_fichier[n[1]] <= 2:
            gardes.append(n)
        if len(gardes) == combien:
            break
    return gardes


def phrase(texte, au_plus):
    texte = texte.replace("**", "")
    fin = re.search(r"\.(?= |$)", texte)
    court = texte[: fin.end()] if fin and fin.end() <= au_plus else texte[:au_plus]
    return court.rstrip()


# Au-delà de tant de fichiers, un nom est celui de la bibliothèque standard ou d'un outil de tous.
BANAL = 40
APPEL = re.compile(r"\b(\w+)\(")


def definitions(la_carte):
    """Les fonctions que leur nom désigne sûrement : `lire`, défini dix fois, ou `as_ref`, que tout le monde appelle sur autre
    chose, n'apprendraient rien."""
    ou_est, appels = {}, Counter()
    for chemin, f in la_carte.items():
        appels.update(set(APPEL.findall(f["texte"])))
        for e in f["endroits"]:
            if e["sorte"] == "fn":
                ou_est.setdefault(e["nom"], []).append((chemin, e["ligne"]))
    return {nom: la[0] for nom, la in ou_est.items() if len(la) == 1 and appels[nom] <= BANAL}


def appelees(endroit, connues, au_plus=3):
    """**Ce qu'elle appelle, à un saut** : dans l'ordre où son corps le fait."""
    vues = dict.fromkeys(APPEL.findall(endroit["corps"].split("\n", 1)[-1])) if endroit["sorte"] == "fn" else {}
    return [(n, *connues[n]) for n in vues if n in connues and n != endroit["nom"]][:au_plus]


def appelants(la_carte, e, sauf):
    """Une fonction s'appelle, ou se passe par son chemin ; une variable du même nom n'est pas elle."""
    nom = re.escape(e["nom"])
    motif = re.compile(rf"\b{nom}\(|::{nom}\b" if e["sorte"] == "fn" else rf"\b{nom}\b")
    return [c for c, f in la_carte.items() if c != sauf and motif.search(f["texte"])]


def repondre(la_carte, question):
    connues = definitions(la_carte)
    lignes = []
    for _, chemin, e in ou(la_carte, question):
        autres = appelants(la_carte, e, chemin)
        de = f" ← {os.path.basename(autres[0])}" + (f" et {len(autres) - 1}" if len(autres) > 1 else "") if autres else ""
        vers = ", ".join(f"{n} {'' if c == chemin else os.path.basename(c)}:{l}" for n, c, l in appelees(e, connues))
        lignes.append(f"{chemin}:{e['ligne']} {e['sorte']} {e['nom']}{de}{' → ' + vers if vers else ''}")
        lignes.append(f"   {phrase(e['dit'] or la_carte[chemin]['entete'], 200)}")
    return "\n".join(lignes)[:REPONSE_MAX] or "Rien ne porte ces mots."


def main():
    racine = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    print(repondre(carte(racine), " ".join(sys.argv[1:])))


if __name__ == "__main__":
    main()
