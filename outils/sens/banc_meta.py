#!/usr/bin/env python3
"""**L'IA de Glucose retrouve-t-elle la membrane d'une note qu'on lui cache ?** (fiche 497)

    glucose lire tableau=main niveau=complet > lu.json          (une lecture, rien n'est écrit)
    python3 outils/sens/banc_meta.py preparer lu.json <dossier> <membrane à exclure>…
    cargo run -p glucose-core --example vecteurs_du_sens < <dossier>/textes.txt > <dossier>/vecteurs.txt
    python3 outils/sens/banc_meta.py juger <dossier>

Chaque note rangée dans une membrane en est retirée, une à la fois ; chaque voie range les membranes de la plus à la moins
probable. **La note cachée ne compte plus dans sa membrane.** Rien n'est réglé : aucune voie n'a de nombre à choisir. La
ressemblance est celle de Glucose (`sens/lettres.rs`) : la moyenne du cosinus des sens et de celui des bouts de 3 à 5 lettres.
Le dossier porte des textes privés : il s'efface après l'essai.
"""
import json
import math
import random
import sys
from collections import Counter, defaultdict
from pathlib import Path


def preparer(lu, dossier, *exclues):
    noeuds = json.loads(Path(lu).read_text(encoding="utf-8"))["noeuds"]
    mere = {n["id"]: n.get("membrane") for n in noeuds}

    def dedans(i):
        while i:
            if i in exclues:
                return True
            i = mere.get(i)
        return False
    gardes = [n for n in noeuds if not dedans(n["id"])]
    d = Path(dossier)
    d.mkdir(parents=True, exist_ok=True)
    (d / "noeuds.json").write_text(json.dumps(gardes, ensure_ascii=False), encoding="utf-8")
    dits = [n for n in gardes if (n.get("texte") or "").strip()]
    (d / "ids.txt").write_text("".join(n["id"] + "\n" for n in dits), encoding="utf-8")
    (d / "textes.txt").write_text("".join(" ".join(n["texte"].split()) + "\n" for n in dits), encoding="utf-8")


def bouts(texte):
    propre = " " + "".join(m.lower() + " " for m in texte.split())
    return Counter(propre[i:i + n] for n in (3, 4, 5) for i in range(len(propre) - n + 1))


def longueur_un(v):
    norme = math.sqrt(sum(x * x for x in v.values())) or 1.0
    return {c: x / norme for c, x in v.items()}


def cosinus(a, b):
    if len(b) < len(a):
        a, b = b, a
    return sum(x * b[c] for c, x in a.items() if c in b)


class Document:
    def __init__(self, dossier):
        d = Path(dossier)
        self.noeuds = {n["id"]: n for n in json.loads((d / "noeuds.json").read_text(encoding="utf-8"))}
        ids = (d / "ids.txt").read_text(encoding="utf-8").split()
        nombres = (d / "vecteurs.txt").read_text(encoding="utf-8").split("\n")
        self.texte = {i: " ".join(self.noeuds[i]["texte"].split()) for i in ids}
        self.sens = {i: longueur_un(dict(enumerate(map(float, l.split())))) for i, l in zip(ids, nombres)}
        brut = {i: {b: 1 + math.log(k) for b, k in bouts(t).items()} for i, t in self.texte.items()}
        df = Counter(b for v in brut.values() for b in v)
        idf = {b: math.log((1 + len(brut)) / (1 + k)) + 1 for b, k in df.items()}
        self.lettres = {i: longueur_un({b: x * idf[b] for b, x in v.items()}) for i, v in brut.items()}
        self.notes = [i for i in ids if self.noeuds[i]["sorte"] == "texte"]
        self.membranes = [i for i, n in self.noeuds.items() if n["sorte"] == "membrane"]
        self.contenu = defaultdict(list)
        for i in self.notes:
            if self.noeuds[i].get("membrane") in self.noeuds:
                self.contenu[self.noeuds[i]["membrane"]].append(i)
        self.groupes = {}
        self.voisins = defaultdict(set)
        for n in self.noeuds.values():
            if n["sorte"] == "fleche" and n.get("source") in self.texte and n.get("cible") in self.texte:
                self.voisins[n["source"]].add(n["cible"])
                self.voisins[n["cible"]].add(n["source"])

    def a_lui(self, i):
        mains = self.noeuds[i].get("ecrit", {}).get("par", [])
        return bool(mains) and not any(m.startswith("agent") for m in mains)

    def ancetres(self, m):
        while m in self.noeuds:
            yield m
            m = self.noeuds[m].get("membrane")

    def groupe(self, ids):
        """Le sens et les lettres d'un ensemble : la moyenne des siens, ramenée à la longueur 1."""
        cle = tuple(ids)
        if cle in self.groupes:
            return self.groupes[cle]
        rendu = []
        for table in (self.sens, self.lettres):
            somme = defaultdict(float)
            for i in ids:
                for c, x in table[i].items():
                    somme[c] += x
            rendu.append(longueur_un(somme))
        self.groupes[cle] = rendu
        return rendu

    @staticmethod
    def proche(a, b):
        return (cosinus(a[0], b[0]) + cosinus(a[1], b[1])) / 2


def centre(n):
    b = n["boite"]
    return b["x"] + b["largeur"] / 2, b["y"] + b["hauteur"] / 2


def voies(d):
    """Chaque voie : (note, membranes) → les notes données à chaque membrane. **« Neuve »** : ses nœuds reliés sont cachés avec
    elle — une note qu'on vient d'écrire n'a pas encore sa réponse, qui parle de la même chose, à côté d'elle."""
    seul = {i: d.groupe([i]) for i in d.texte}
    titres = {m: [a for a in d.ancetres(m) if a in d.texte] for m in d.membranes}

    def restes(i, m, neuve=False):
        return [j for j in d.contenu[m] if j != i and not (neuve and j in d.voisins[i])]

    def mots(neuve):
        return lambda i, ms: {m: max((d.proche(seul[i], seul[j]) for j in restes(i, m, neuve)), default=-1) for m in ms}

    def titre(i, ms):
        return {m: d.proche(seul[i], d.groupe(titres[m])) for m in ms}

    def contenu(neuve, avec_les_relies=False):
        def voie(i, ms):
            moi = d.groupe([i, *sorted(d.voisins[i])]) if avec_les_relies else seul[i]
            return {m: d.proche(moi, d.groupe(titres[m] + restes(i, m, neuve))) for m in ms}
        return voie

    def rang_des_relies(i, ms):
        ou = Counter(d.noeuds[j].get("membrane") for j in d.voisins[i])
        c = contenu(False)(i, ms)
        return {m: ou[m] * 10 + c[m] for m in ms}

    def grande(i, ms):
        return {m: len(restes(i, m)) for m in ms}

    def ecran(i, ms):
        ici = centre(d.noeuds[i])
        return {m: -min((math.dist(ici, centre(d.noeuds[j])) for j in restes(i, m)), default=math.inf) for m in ms}
    return [("bête : la plus grande membrane", grande), ("bête : la note la plus proche à l'écran", ecran),
            ("1. les mots de la note (aujourd'hui)", mots(False)), ("1, neuve", mots(True)),
            ("2. les titres des membranes", titre),
            ("3. titres et contenu", contenu(False)), ("3, neuve", contenu(True)),
            ("4a. 3, neuve, et les mots de ses nœuds reliés", contenu(True, True)),
            ("4b. 3, et la membrane de ses nœuds reliés", rang_des_relies)]


def intervalle(k, n):
    """L'intervalle de Wilson à 95 %, en pour-cent."""
    z, p = 1.96, k / n
    milieu, demi = p + z * z / (2 * n), z * math.sqrt(p * (1 - p) / n + z * z / (4 * n * n))
    return [round(100 * (milieu + s * demi) / (1 + z * z / n)) for s in (-1, 1)]


def juger(dossier):
    d = Document(dossier)
    epreuve = [i for i in d.notes if d.noeuds[i].get("membrane") in d.noeuds]
    candidates = [m for m in d.membranes if d.contenu[m]]
    haut = {m: list(d.ancetres(m))[-1] for m in d.membranes}
    seules = [i for i in epreuve if len(d.contenu[d.noeuds[i]["membrane"]]) == 1]
    reliees = [i for i in epreuve if d.voisins[i]]
    memes = sum(any(d.noeuds[j].get("membrane") == d.noeuds[i]["membrane"] for j in d.voisins[i]) for i in reliees)
    print(f"{len(epreuve)} notes dans {len(candidates)} membranes ({len(set(haut[m] for m in candidates))} régions) ; "
          f"{sum(map(d.a_lui, epreuve))} à lui ; {len(seules)} seules dans la leur ; {len(reliees)} reliées, dont {memes} à "
          "un nœud de la même membrane\n")
    groupes = [("à lui", [i for i in epreuve if d.a_lui(i)]), ("aux IA", [i for i in epreuve if not d.a_lui(i)]),
               ("à lui, reliées", [i for i in reliees if d.a_lui(i)])]
    print("| voie | " + " | ".join(f"{nom} ({len(ids)}) : 1re, 3 premières, région" for nom, ids in groupes) + " |")
    print("|---|" + "---|" * len(groupes))
    detail = {}
    for nom, voie in voies(d):
        cases = []
        for _, ids in groupes:
            un = trois = region = 0
            for i in ids:
                notes = voie(i, candidates)
                # Les ex æquo se départagent au hasard, à graine fixe : l'ordre du fichier ne décide de rien.
                des = random.Random(i)
                rangees = sorted(candidates, key=lambda m: (-notes[m], des.random()))
                vraie = d.noeuds[i]["membrane"]
                un += rangees[0] == vraie
                trois += vraie in rangees[:3]
                region += haut[rangees[0]] == haut[vraie]
                detail.setdefault(i, {})[nom] = (rangees[0], notes[rangees[0]] - notes[rangees[1]], rangees[0] == vraie)
            n = len(ids)
            bas, sommet = intervalle(un, n)
            cases.append(f"{un} ({100 * un / n:.0f} %, {bas}–{sommet}), {trois} ({100 * trois / n:.0f} %), "
                         f"{100 * region / n:.0f} %")
        print(f"| {nom} | " + " | ".join(cases) + " |")
    silence(d, detail, groupes)
    sujets(d, haut)


def silence(d, detail, groupes):
    """Se taire quand la première place ne dépasse guère la seconde : ce qui reste, et combien est juste."""
    print("\n**Le silence** (voie « 1, neuve » ; l'écart entre la première et la seconde membrane, du plus net au moins net)\n")
    for nom, ids in groupes[:2]:
        tri = sorted((detail[i]["1, neuve"][1:] for i in ids), reverse=True)
        dits = [f"{part} % des notes : {sum(j for _, j in tri[:k])} justes sur {k}" for part in (10, 25, 50, 100)
                if (k := max(1, round(len(tri) * part / 100)))]
        print(f"* {nom} — " + " ; ".join(dits))


def mots_parlants(textes, tous, combien=6):
    vides = 4
    def liste(t):
        return {m.strip(".,;:!?«»()[]*_`\"'’").lower() for m in t.split()} - {""}
    df = Counter(m for t in tous for m in liste(t) if len(m) > vides)
    ici = Counter(m for t in textes for m in liste(t) if len(m) > vides)
    note = {m: k * math.log(len(tous) / df[m]) for m, k in ici.items() if k > 1}
    return ", ".join(sorted(note, key=note.get, reverse=True)[:combien])


def sujets(d, haut):
    tous = [d.texte[i] for i in d.notes]
    print("\n**Les sujets, par les membranes** (chaque région, ses notes, ses mots à elle)\n")
    regions = defaultdict(list)
    for m, ids in d.contenu.items():
        regions[haut[m]] += ids
    for m, ids in sorted(regions.items(), key=lambda r: -len(r[1])):
        print(f"* {len(ids)} — « {d.texte.get(m, 'sans titre')[:70]} » : {mots_parlants([d.texte[i] for i in ids], tous)}")
    print("\n**Les sujets, par les mots seuls** (les familles que Glucose montre aujourd'hui)\n")
    familles = defaultdict(list)
    for i in d.notes:
        p = d.noeuds[i].get("parente")
        if p:
            familles[p["famille"]].append(i)
    print(f"{len(familles)} familles, {sum(map(len, familles.values()))} notes sur {len(d.notes)}")
    for ids in sorted(familles.values(), key=len, reverse=True)[:8]:
        print(f"* {len(ids)} — {mots_parlants([d.texte[i] for i in ids], tous)}")


if __name__ == "__main__":
    {"preparer": preparer, "juger": juger}[sys.argv[1]](*sys.argv[2:])
