#!/usr/bin/env python3
"""**Les notes qu'il entoure étaient-elles déjà un groupe, et une règle l'aurait-elle vu avant lui ?** (fiche 503)

    cargo run -p glucose-core --example groupes_entoures -- <copie.glucose> <membrane à exclure>… > gestes.tsv
    python3 -I outils/sens/groupes.py gestes.tsv

Le document est rejoué. Quand une membrane posée par sa main prend, dans la minute, au moins deux nœuds qui existaient, c'est un
groupe entouré. Trois liens se lisent juste avant : **voisins** (à moins d'une hauteur de note l'un de l'autre, de proche en proche),
**reliés** (par des flèches entre eux), **à la suite** (posés par sa main sans rien poser d'autre entre-temps).

La règle : dès qu'un geste de sa main fait naître un groupe d'au moins trois nœuds libres liés ainsi, elle le propose, une fois. Juste si une
membrane de sa main en prend ensuite au moins la moitié, et n'en prend pas le double (Jaccard ≥ 1/2). Trop tôt, le même groupe grandit
encore : chaque proposition compte, puisqu'il les aurait toutes vues. La copie s'efface après l'essai.
"""
import collections
import sys

MINUTE = 60_000


class Etat:
    def __init__(self):
        self.n = {}        # id → (sorte, membrane, boîte, source, cible)
        self.rang = {}     # id → rang de pose par sa main

    def changer(self, champs):
        nes = []
        for c in champs:
            c = c.split("|")
            if c[0] == "-":
                self.n.pop(c[1], None)
                continue
            b = tuple(map(float, c[3:7])) if c[3] else None
            if c[1] not in self.n:
                nes.append((c[1], c[0]))
            self.n[c[1]] = (c[0], c[2], b, c[7], c[8])
        return nes

    def libres(self):
        return [i for i, v in self.n.items() if v[0] in "ni" and not v[1] and v[2]]


def ecart(a, b):
    dx = max(b[0] - a[0] - a[2], a[0] - b[0] - b[2], 0)
    dy = max(b[1] - a[1] - a[3], a[1] - b[1] - b[3], 0)
    return (dx * dx + dy * dy) ** .5


def groupes(ids, lies):
    pere = {i: i for i in ids}
    def r(i):
        while pere[i] != i:
            pere[i] = pere[pere[i]]
            i = pere[i]
        return i
    for a, b in lies:
        if a in pere and b in pere:
            pere[r(a)] = r(b)
    g = collections.defaultdict(set)
    for i in ids:
        g[r(i)].add(i)
    return list(g.values())


def voisins(e, ids):
    ids = sorted(ids, key=lambda i: e.n[i][2][0])
    for k, a in enumerate(ids):
        A = e.n[a][2]
        for b in ids[k + 1:]:
            B = e.n[b][2]
            if B[0] - A[0] - A[2] > max(A[3], B[3]):
                if B[0] - A[0] - A[2] > 5000:
                    break
                continue
            if ecart(A, B) <= min(A[3], B[3]):
                yield a, b


def relies(e, ids):
    return [(v[3], v[4]) for v in e.n.values() if v[0] == "f" and v[3] and v[4]]


def suite(e, ids):
    rangs = {e.rang[i]: i for i in ids if i in e.rang}
    return [(i, rangs[r + 1]) for r, i in rangs.items() if r + 1 in rangs]


VOIES = {"voisins": voisins, "reliés": relies, "à la suite": suite}


def jaccard(a, b):
    return len(a & b) / len(a | b)


def main():
    etats, compte = collections.defaultdict(Etat), 0
    entoures = []                                   # (rang du geste, membrane, ids, liens)
    ouvertes = {}                                   # membrane → (instant, tableau, rang, état des nœuds d'avant)
    props = {v: [] for v in [*VOIES, "voisins et reliés"]}   # (rang, ids)
    dites = {v: set() for v in props}
    lignes = [l.rstrip("\n").split("\t") for l in open(sys.argv[1], encoding="utf-8")]
    for rang, (t, qui, tab, *champs) in enumerate(lignes):
        t, e = int(t), etats[tab]
        for m in [m for m, o in ouvertes.items() if t > o[0] + MINUTE]:
            fermer(ouvertes.pop(m), m, etats, entoures)
        avant = None
        if qui == "h" and any(c.startswith("m|") and c.split("|")[1] not in e.n for c in champs):
            avant = {i: v for i, v in e.n.items() if v[0] in "ni"}
            liens = {nom: groupes(avant, list(f(e, [i for i in avant if avant[i][2]]))) for nom, f in VOIES.items()}
        nes = e.changer(champs)
        if qui != "h":
            continue
        for i, sorte in nes:
            if sorte in "ni":
                compte += 1
                e.rang[i] = compte
            elif sorte == "m" and avant is not None:
                ouvertes[i] = (t, tab, rang, avant, liens)
        # Les propositions : un groupe de libres, neuf, né d'un geste de sa main.
        touches = {c.split("|")[1] for c in champs if c[0] in "ni"}
        fl = [c.split("|") for c in champs if c[0] == "f"]
        touches |= {b for c in fl for b in c[7:9] if b}
        if not touches or rang == 0:
            continue
        libres = e.libres()
        parvoie = {nom: groupes(libres, list(f(e, libres))) for nom, f in VOIES.items()}
        parvoie["voisins et reliés"] = [a & b for a in parvoie["voisins"] for b in parvoie["reliés"]]
        for nom, gs in parvoie.items():
            for g in gs:
                if len(g) >= 3 and g & touches and frozenset(g) not in dites[nom]:
                    dites[nom].add(frozenset(g))
                    props[nom].append((rang, tab, frozenset(g)))
    for m, o in ouvertes.items():
        fermer(o, m, etats, entoures)
    rendre(entoures, props, [int(l[0]) for l in lignes])


def fermer(o, m, etats, entoures):
    t, tab, rang, avant, liens = o
    pris = {i for i, v in etats[tab].n.items() if i in avant and v[1] == m and avant[i][1] != m}
    entoures.append((rang, tab, m, frozenset(pris), {n: [g & pris for g in gs if g & pris] for n, gs in liens.items()},
                     all(not avant[i][1] for i in pris)))


def pct(k, n):
    return f"{k:>4} / {n:<4} {k / n:>4.0%}" if n else f"{k:>4} / {n:<4}    —"


def rendre(entoures, props, temps):
    vrais = [x for x in entoures if len(x[3]) >= 2]
    print(f"{len(entoures)} membranes nées de sa main ; {sum(not x[3] for x in entoures)} vides, {sum(len(x[3]) == 1 for x in entoures)} autour d'un seul nœud, "
          f"{len(vrais)} autour d'un groupe ({sum(len(x[3]) for x in vrais)} nœuds, {sum(x[5] for x in vrais)} fois tous libres)")
    print("\nCe groupe, juste avant, tenait-il déjà ensemble ?            en entier         au moins la moitié")
    for v in VOIES:
        entier = sum(max(map(len, x[4][v]), default=0) == len(x[3]) for x in vrais)
        moitie = sum(max(map(len, x[4][v]), default=0) * 2 >= len(x[3]) and max(map(len, x[4][v]), default=0) >= 2 for x in vrais)
        print(f"  {v:<56} {pct(entier, len(vrais))}   {pct(moitie, len(vrais))}")
    aucun = sum(all(max(map(len, x[4][v]), default=0) < 2 for v in VOIES) for x in vrais)
    print(f"  aucun des trois                                          {pct(aucun, len(vrais))}")
    cibles = [x for x in vrais if len(x[3]) >= 3]
    print(f"\nUne règle qui propose dès trois nœuds libres ({len(cibles)} groupes d'au moins trois à trouver)")
    juger(cibles, props)
    # Sa meilleure chance : un groupe déjà proposé ne se repropose pas, même grandi ; et l'on attend une minute sans qu'il change.
    print("\nLa même, une seule fois par groupe (moitié commune : c'est le même)")
    juger(cibles, {v: une_fois(ps) for v, ps in props.items()})
    print("\nLa même encore, seulement quand le groupe n'a plus bougé depuis une minute")
    juger(cibles, {v: une_fois(calmes(ps, temps)) for v, ps in props.items()})


def une_fois(ps):
    dits = []
    for p in ps:
        if all(jaccard(p[2], d[2]) < .5 or p[1] != d[1] for d in dits):
            dits.append(p)
    return dits


def calmes(ps, temps):
    """Un groupe qui en devient un autre dans la minute n'a pas été proposé ; les autres le sont une minute plus tard."""
    garde = []
    for k, (rang, tab, g) in enumerate(ps):
        suite = (q for q in ps[k + 1:] if temps[q[0]] <= temps[rang] + MINUTE)
        if not any(q[1] == tab and q[2] & g for q in suite):
            apres = next((r for r in range(rang, len(temps)) if temps[r] > temps[rang] + MINUTE), len(temps))
            garde.append((apres, tab, g))
    return garde


def juger(cibles, props):
    for v, ps in props.items():
        justes, trouves = 0, set()
        for rang, tab, g in ps:
            bon = [x for x in cibles if x[0] > rang and x[1] == tab and jaccard(g, x[3]) >= .5]
            if bon:
                justes += 1
                trouves.add(bon[0][2])
        print(f"  {v:<24} propose {len(ps):>4} fois ; juste {pct(justes, len(ps))} ; groupes trouvés avant lui {pct(len(trouves), len(cibles))}")


main()
