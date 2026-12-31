#!/usr/bin/env python3
"""Relit un document Glucose sans le code de Glucose : écrit d'après FORMAT.md, et d'elle seule.

    python3 lire_glucose.py document.glucose                  le document en JSON
    python3 lire_glucose.py document.glucose --images DOSSIER ses images, en fichiers
    python3 lire_glucose.py document.glucose --gestes         combien d'entrées, et si tout se vérifie

Rend 0 si tout s'est vérifié. Rend 3 si le fichier est abîmé : ce qui a pu se lire est écrit quand même, et la sortie
d'erreur dit ce qui manque.
"""
import hashlib
import json
import os
import struct
import sys

SCHEMA_MAX, CONTENEUR_MAX = 17, 4
sha = lambda o: hashlib.sha256(o).digest()


class Lecteur:
    def __init__(self, octets, schema=SCHEMA_MAX):
        self.o, self.p, self.v = octets, 0, schema

    def prendre(self, n):
        if self.p + n > len(self.o):
            raise ValueError(f"il manque des octets à {self.p}")
        self.p += n
        return self.o[self.p - n:self.p]

    def _n(self, forme):
        return struct.unpack("<" + forme, self.prendre(struct.calcsize(forme)))[0]

    u8 = lambda s: s._n("B")
    u16 = lambda s: s._n("H")
    u64 = lambda s: s._n("Q")
    i32 = lambda s: s._n("i")
    i64 = lambda s: s._n("q")
    f64 = lambda s: s._n("d")
    empreinte = lambda s: s.prendre(32)

    def compte(self):
        v = d = 0
        while True:
            o = self.u8()
            v |= (o & 0x7F) << d
            d += 7
            if not o & 0x80:
                return v

    def texte(self):
        return self.prendre(self.compte()).decode("utf-8")

    def oui(self):
        o = self.u8()
        if o > 1:
            raise ValueError(f"oui/non attendu à {self.p - 1}, lu {o}")
        return o == 1

    def peut(self, lire):
        return lire(self) if self.oui() else None

    def liste(self, lire):
        return [lire(self) for _ in range(self.compte())]

    def fini(self):
        if self.p != len(self.o):
            raise ValueError(f"{len(self.o) - self.p} octets de trop")


L = Lecteur
T, F, N, B = L.texte, L.f64, L.compte, L.oui
peut = lambda lire: lambda r: r.peut(lire)
liste = lambda lire: lambda r: r.liste(lire)


def fiche(*champs):
    """Une suite de champs (nom, lecteur[, dès quel schéma])."""
    def lire(r):
        d = {}
        for nom, l, *des in champs:
            if not des or r.v >= des[0]:
                d[nom] = l(r)
        return d
    return lire


def sorte(*lecteurs):
    def lire(r):
        k = r.u8()
        if k >= len(lecteurs):
            raise ValueError(f"sorte inconnue : {k}")
        return lecteurs[k](r)
    return lire


inconnu = fiche(("nom", T), ("tient_a", L.u8), ("valeur", lambda r: r.prendre(r.compte()).hex()))


def reserve(r):
    """Ce qu'une autre version a écrit dans ce nœud : on ne sait pas ce que c'est, on le garde."""
    octets = r.prendre(r.compte())
    if not octets:
        return []
    q = Lecteur(octets, r.v)
    champs = q.liste(inconnu)
    q.fini()
    noms = [c["nom"].encode() for c in champs]
    if any(a >= b for a, b in zip(noms, noms[1:])):
        raise ValueError("la réserve d'un nœud n'est pas rangée par nom")
    return champs


boite = [("x", F), ("y", F), ("largeur", F), ("hauteur", F)]
camera = fiche(("x", F), ("y", F), ("echelle", F))
signets = liste(fiche(("nom", T), ("camera", camera)))
poids = fiche(("domaine", T), ("poids", F))
date = fiche(("debut", L.i64), ("fin", L.i64), ("nom", peut(T)))
en_reserve = ("reserve", reserve, 17)
fin_de_noeud = [("domaines", liste(poids)), ("miroir_de", peut(T)), ("date", peut(date))]
reference = sorte(
    fiche(("sha256", T), ("type", T), ("taille", peut(L.u64))),
    fiche(("adresse", T), ("sha256", peut(T)), ("taille", peut(L.u64))))
image = fiche(
    ("id", T), ("membrane", peut(T)), ("reference", peut(reference)), ("source", peut(T)), *boite, ("rotation", F),
    ("verrouillee", B), ("etiquettes", liste(T)), ("case", peut(T)), ("adresse_web", peut(T)),
    ("largeur_d_origine", F), ("hauteur_d_origine", F), ("video", B),
    ("recadrage", lambda r: [r.f64() for _ in range(4)], 2), ("ajustement", peut(T)), *fin_de_noeud,
    ("retournee", B, 6), ("joue_seule", B, 7), ("gardee_a_cote", B, 7), ("affiche", peut(T), 8),
    ("pixels_nets", B, 13), ("en_gris", B, 14), ("opacite", L.u8, 15), en_reserve)
passage = sorte(T, liste(fiche(("debut", L.i64), ("fin", L.i64), ("citation", T), ("avant", peut(T)), ("apres", peut(T)))))
rideau = fiche(
    ("id", T), ("proprietaire", T), ("nom", T), ("couleur", T), ("visible", L.u8), ("modifiable", L.u8),
    ("replie", peut(F)), ("deplie", peut(F)), ("tableau", peut(T)),
    ("notes", liste(fiche(("id", T), ("texte", T), ("cree", L.i64)))), ("cree", L.i64))
debut_de_carte = [("id", T), ("x", F), ("y", F), ("largeur", peut(F)), ("hauteur", peut(F)), ("texte", T),
                  ("corps", peut(F)), ("couleur", peut(T))]
nomme = lambda nom, lire: lambda r: {"sorte": nom, **lire(r)}
annotation = sorte(
    nomme("texte", fiche(*debut_de_carte, ("curseur", peut(N)), ("fichier", peut(T)), ("membrane", peut(T)),
                         *fin_de_noeud, ("largeur_libre", B, 9), en_reserve)),
    nomme("postit", fiche(*debut_de_carte, ("fond", peut(T)), ("curseur", peut(N)), ("operateur", peut(L.u8)),
                          ("fichier", peut(T)), ("membrane", peut(T)), *fin_de_noeud, en_reserve)),
    nomme("fleche", fiche(
        ("id", T), ("x", F), ("y", F), ("x2", F), ("y2", F), ("texte", peut(T)), ("corps", peut(F)),
        ("couleur", peut(T)), ("forme", peut(T)), ("double", B), ("relation", peut(L.u8)), ("epaisseur", peut(F)),
        ("points", liste(fiche(("x", F), ("y", F)))), ("origine", peut(T)), ("cible", peut(T)),
        ("bloc_origine", peut(T)), ("bloc_cible", peut(T)), ("passage_origine", peut(passage)),
        ("passage_cible", peut(passage)), ("texte_long", peut(T)), ("tableau_cible", peut(T)), ("membrane", peut(T)),
        *fin_de_noeud, en_reserve)),
    nomme("membrane", fiche(("id", T), *boite, ("couleur", peut(T)), ("titre", peut(T)), ("etat", L.u8),
                            ("rideaux", liste(rideau)), ("membrane", peut(T)), *fin_de_noeud, en_reserve)))
miroir = fiche(("dossier", T), ("mode", T), ("lu_le", L.i64), ("filtre", peut(T)), ("sous_dossiers", B),
               ("ordre", peut(L.u8)), ("a_relire", B))
dossier = fiche(("id", T), ("nom", T), ("couleur", T), *boite, ("ouvre", T), ("miroir_de", peut(T)),
                ("miroir_du_disque", peut(miroir)))
panneau = fiche(("id", T), ("rang", L.i32), ("description", T), *boite, ("duree_ms", peut(N), 4),
                ("plan", peut(L.u8), 4), ("textes", liste(T), 4), ("storyboard", T, 5))


def storyboard(r):
    d = fiche(("format", L.u8), ("largeur", F), ("colonnes", N), ("ecart", F), ("duree_ms", N, 4),
              ("champs", liste(T), 4), ("id", T, 5), ("papier", L.u8, 10), ("place", L.u8, 11),
              ("numerotation", L.u8, 11))(r)
    if r.v >= 12:
        d["sous_les_cases"] = [r.oui() for _ in d["champs"]]
    return d


def storyboards(r):
    if r.v >= 5:
        return r.liste(storyboard)
    un = r.peut(storyboard) if r.v >= 3 else None
    return [un] if un else []


zone = fiche(("case", T), *boite)
tableau = fiche(
    ("id", T), ("nom", T), ("images", liste(image)), ("annotations", liste(annotation)), ("dossiers", liste(dossier)),
    ("panneaux", liste(panneau)), ("zones", liste(zone)), ("camera", camera), ("signets", signets),
    ("cree", L.i64), ("change", L.i64), ("storyboards", storyboards))
preset = fiche(("id", T), ("nom", T), ("description", T), ("cases", liste(fiche(
    ("id", T), ("nom", T), ("couleur", T), ("description", T), ("rang", L.i32)))), ("fourni", B), ("cree", L.i64))
domaine = fiche(("id", T), ("nom", T), ("couleur", T), ("icone", T), ("defini_le", L.i64))
document = fiche(
    ("version", T), ("nom", T), ("tableaux", liste(tableau)), ("tableau_actif", T), ("presets", liste(preset)),
    ("domaines", liste(domaine)), ("adresse_de_partage", peut(T)), ("adresse_des_images", peut(T)),
    ("cree", L.i64), ("change", L.i64))


# ── Les gestes ──────────────────────────────────────────────────────────────

def une_case(lire):
    def case(r):
        rang = r.compte()
        debut = r.p + 1
        avant = r.peut(lire)
        octets = r.o[debut:r.p]
        marque = r.u8()
        if marque == 0:
            apres = None
        elif marque == 1:
            apres = lire(r)
        elif marque == 2 and r.v >= 16:
            longueur, neuf = r.compte(), bytearray()
            while len(neuf) < longueur:
                pas = r.compte()
                n = pas >> 1
                if pas & 1:
                    d = r.compte()
                    neuf += octets[d:d + n]
                else:
                    neuf += r.prendre(n)
            rr = Lecteur(bytes(neuf), r.v)
            apres = lire(rr)
            rr.fini()
        else:
            raise ValueError(f"après inconnu : {marque}")
        return rang, avant, apres
    return case


def poser(liste_, case):
    rang, avant, apres = case
    if avant is None:
        if rang > len(liste_):
            raise ValueError("rang hors de la liste")
        liste_.insert(rang, apres)
        return
    if liste_[rang]["id"] != avant["id"]:
        raise ValueError(f"le rang {rang} ne tient pas {avant['id']}")
    if apres is None:
        del liste_[rang]
    else:
        liste_[rang] = apres


def edition(r, doc):
    k = r.u8()
    dans = {0: ("images", image), 1: ("annotations", annotation), 2: ("dossiers", dossier), 3: ("panneaux", panneau),
            13: ("storyboards", storyboard)}
    trouver = lambda i: next(t for t in doc["tableaux"] if t["id"] == i)
    if k in dans:
        t = trouver(r.texte())
        nom, lire = dans[k]
        case = (0, r.peut(lire), r.peut(lire)) if k == 13 and r.v < 5 else une_case(lire)(r)
        poser(t[nom], case)
    elif k == 4:
        t = trouver(r.texte())
        r.liste(zone)
        t["zones"] = r.liste(zone)
    elif k == 5:
        t = trouver(r.texte())
        r.texte()
        t["nom"] = r.texte()
    elif k == 6:
        t, dx, dy = trouver(r.texte()), r.f64(), r.f64()
        images, annotations, dossiers = (r.liste(N) for _ in range(3))
        bouts = r.liste(lambda q: (q.compte(), q.u8()))
        for liste_, rangs in ((t["images"], images), (t["dossiers"], dossiers), (t["annotations"], annotations)):
            for i in rangs:
                n = liste_[i]
                n["x"] += dx
                n["y"] += dy
                if n.get("sorte") == "fleche":
                    n["x2"] += dx
                    n["y2"] += dy
                    for q in n["points"]:
                        q["x"] += dx
                        q["y"] += dy
        for i, b in bouts:
            n = t["annotations"][i]
            for bit, x, y in ((1, "x", "y"), (2, "x2", "y2")):
                if b & bit:
                    n[x] += dx
                    n[y] += dy
    elif k in (7, 8, 9):
        nom, lire = {7: ("tableaux", tableau), 8: ("domaines", domaine), 9: ("presets", preset)}[k]
        poser(doc[nom], une_case(lire)(r))
    elif k in (10, 11):
        r.texte()
        doc["nom" if k == 10 else "tableau_actif"] = r.texte()
    elif k == 12:
        r.liste(T)
        ordre = r.liste(T)
        doc["tableaux"].sort(key=lambda t: ordre.index(t["id"]))
    else:
        raise ValueError(f"édition inconnue : {k}")


def verifier_le_schema(v):
    if not 1 <= v <= SCHEMA_MAX:
        raise ValueError(f"schéma {v} : cette page va jusqu'au {SCHEMA_MAX}")
    return v


def ouvrir(o):
    """Rend le document, ses images par clé, et ce qu'on a vu en chemin."""
    if o[:8] != b"GLUCOSE\x1a":
        raise ValueError("ce n'est pas un document Glucose")
    version, haut, n = struct.unpack("<HHI", o[8:16])
    if not 2 <= version <= CONTENEUR_MAX or haut > SCHEMA_MAX:
        raise ValueError(f"conteneur {version}, schéma {haut} : plus récent que cette page")
    if version < 4 and haut:
        raise ValueError(f"conteneur {version} : le mot qui suit devrait être à zéro")
    table = o[16:16 + 56 * n]
    objets, sections, bout = {}, {}, 16 + 56 * n
    for i in range(n):
        e = table[56 * i:56 * (i + 1)]
        debut, longueur = struct.unpack("<QQ", e[8:24])
        contenu = o[debut:debut + longueur]
        if sha(contenu) != e[24:]:
            raise ValueError(f"section {i} abîmée")
        bout = max(bout, debut + longueur)
        if e[0] == 3:
            objets[e[24:]] = contenu
        else:
            sections.setdefault(e[0], contenu)
    r = Lecteur(sections[1])
    schema = verifier_le_schema(r.u16())
    vu = {"conteneur": version, "schéma de la base": schema, "nom": r.texte(), "écrit le": r.i64(), "entrées": {}}
    liens = {cle: e for cle, e, _ in r.liste(lambda q: (q.texte(), q.empreinte(), q.u64()))}
    r.fini()
    r = Lecteur(sections[2], schema)
    doc = document(r)
    r.fini()

    somme, p, auteurs, abimes = sha(table)[:8], bout, {}, []
    while p + 16 <= len(o):
        nature, longueur, ecrite = o[p], struct.unpack("<I", o[p + 4:p + 8])[0], o[p + 8:p + 16]
        c = o[p + 16:p + 16 + longueur]
        h = c[:32] if nature == 1 else sha(c)
        attendue = sha(somme + bytes([nature]) + o[p + 4:p + 8] + h)[:8]
        if o[p + 1:p + 4] != b"\0\0\0" or len(c) < longueur or attendue != ecrite:
            break
        somme, p = attendue, p + 16 + longueur
        vu["entrées"][nature] = vu["entrées"].get(nature, 0) + 1
        r = Lecteur(c)
        if nature == 1:
            if sha(c[32:]) == h:
                objets[h] = c[32:]
            else:
                abimes.append(f"une image est abîmée (empreinte {h.hex()[:12]}…)")
        elif nature == 2:
            r.v = verifier_le_schema(r.u16())
            r.i64(), r.u64()
            for _ in range(r.compte()):
                edition(r, doc)
            r.fini()
        elif nature == 3:
            r.v = verifier_le_schema(r.u16())
            doc = document(r)
            r.fini()
        elif nature == 5:
            cle = r.texte()
            liens[cle] = r.empreinte()
        elif nature == 6:
            actif = r.texte()
            for ident, cam, sig in r.liste(lambda q: (q.texte(), camera(q), signets(q))):
                for t in doc["tableaux"]:
                    if t["id"] == ident:
                        t["camera"], t["signets"] = cam, sig
            if any(t["id"] == actif for t in doc["tableaux"]):
                doc["tableau_actif"] = actif
        elif nature == 0x81:
            ident, ia, nom = r.u64(), r.oui(), r.texte()
            auteurs[ident] = ("IA " if ia else "") + nom
        elif nature == 0x84:
            vu["largeurs des rideaux"] = dict(r.liste(lambda q: (q.texte(), q.f64())))
        elif nature == 0x87:
            vu.setdefault("arrivée", r.i64())
        elif nature < 0x80 and nature != 4:
            raise ValueError(f"nature {nature} inconnue : ce fichier est plus récent que cette page")
    vu["octets de fin illisibles"] = len(o) - p
    if p < len(o):
        abimes.append(f"les {len(o) - p} derniers octets ne se vérifient pas : ce qui a été fait après manque, "
                      "ce document est plus ancien que le fichier")
    vu["abîmé"] = abimes
    vu["auteurs"] = list(auteurs.values())
    return doc, {cle: objets.get(e) for cle, e in liens.items()}, vu


if __name__ == "__main__":
    doc, images, vu = ouvrir(open(sys.argv[1], "rb").read())
    if "--images" in sys.argv:
        ou = sys.argv[sys.argv.index("--images") + 1]
        os.makedirs(ou, exist_ok=True)
        for i, (cle, octets) in enumerate(sorted(images.items())):
            if octets is not None:
                fin = ".png" if octets[:4] == b"\x89PNG" else ".jpg" if octets[:2] == b"\xff\xd8" else ".bin"
                open(os.path.join(ou, f"{i:04}{fin}"), "wb").write(octets)
                print(f"{i:04}{fin}  {cle}")
    elif "--gestes" in sys.argv:
        print(json.dumps(vu, ensure_ascii=False, indent=1))
    else:
        print(json.dumps(doc, ensure_ascii=False, indent=1))
    for quoi in vu["abîmé"]:
        print(f"ATTENTION : {quoi}.", file=sys.stderr)
    sys.exit(3 if vu["abîmé"] else 0)
