#!/usr/bin/env python3
"""**À sa naissance, une note dit-elle déjà où elle finira ?** (fiche 501)

    cargo run -p glucose-core --example notes_a_la_naissance -- <copie.glucose> <membrane à exclure>… > naissances.tsv
    python3 -I outils/sens/naissance.py naissances.tsv

Trois voies, sans IA et sans nombre à régler : la place (la membrane où elle naît), la voisine (celle du nœud le plus proche),
la flèche (celle du nœud relié dans la minute). La réponse est sa dernière membrane. La copie s'efface après l'essai.
"""
import math
import sys


def intervalle(k, n):
    """Wilson, 95 %."""
    if not n:
        return "—"
    p, z = k / n, 1.96
    c, d = p + z * z / (2 * n), z * math.sqrt(p * (1 - p) / n + z * z / (4 * n * n))
    return f"{(c - d) / (1 + z * z / n):.0%} à {(c + d) / (1 + z * z / n):.0%}"


def ligne(nom, k, n):
    print(f"  {nom:<44} {k:>4} / {n:<4} {k / n if n else 0:>4.0%}   ({intervalle(k, n)})")


def juger(notes, titre):
    print(f"\n{titre} : {len(notes)} note(s)")
    place = [n for n in notes if n["place"]]
    ligne("la place dit une membrane", len(place), len(notes))
    ligne("  et c'est la bonne", sum(n["place"] == n["fin"] for n in place), len(place))
    voisine = [n for n in notes if n["voisine"]]
    ligne("la voisine dit une membrane", len(voisine), len(notes))
    ligne("  et c'est la bonne", sum(n["voisine"] == n["fin"] for n in voisine), len(voisine))
    fleche = [n for n in notes if any(r != "-" for r in n["reliees"])]
    ligne("la flèche dit une membrane", len(fleche), len(notes))
    ligne("  et c'est la bonne", sum(n["fin"] in n["reliees"] for n in fleche), len(fleche))
    # La flèche d'abord : elle est tracée exprès ; puis la place, puis la voisine.
    def dit(n):
        return next((r for r in n["reliees"] if r != "-"), None) or n["place"] or n["voisine"]
    parle = [n for n in notes if dit(n)]
    ligne("les trois, la flèche d'abord", len(parle), len(notes))
    ligne("  et c'est la bonne", sum(dit(n) == n["fin"] for n in parle), len(parle))


def bilan(notes, titre):
    rangees = [n for n in notes if n["fin"]]
    neuves = [n for n in rangees if not n["la"]]
    print(f"\n══ {titre} : {len(notes)} ; {len(rangees)} finissent dans une membrane, {len(notes) - len(rangees)} libres")
    print(f"   {len(neuves)} finissent dans une membrane née après elles : aucune voie ne peut la dire")
    la = [n for n in rangees if n["la"]]
    juger(la, "Leur membrane existait déjà")
    juger([n for n in la if n["place"] != n["fin"]], "Dont celles qui ont changé de membrane depuis : le seul gain possible")
    libres = [n for n in notes if not n["fin"]]
    print(f"\nRestées libres, une proposition y serait de trop : la voisine en ferait {sum(bool(n['voisine']) for n in libres)} "
          f"sur {len(libres)}, la flèche {sum(any(r != '-' for r in n['reliees']) for n in libres)}.")


notes = []
for l in open(sys.argv[1], encoding="utf-8"):
    c = l.rstrip("\n").split("\t")
    reliees = [r for r in c[4].split(",") if r]
    notes.append(dict(id=c[0], place=c[1], fin=c[2], voisine=c[3], reliees=reliees, la=c[6] == "true", vie=c[7]))
breves = sum(n["vie"] == "breve" for n in notes)
print(f"{len(notes)} notes posées par l'humain, dont {breves} retirées dans la minute (un essai, une faute : hors du compte)")
bilan([n for n in notes if n["vie"] == "la"], "Encore là")
bilan([n for n in notes if n["vie"] == "partie"], "Parties depuis, jugées sur leur dernière membrane")
