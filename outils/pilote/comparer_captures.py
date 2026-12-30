#!/usr/bin/env python3
"""Deux captures du pilote montrent-elles la même image ? Deux moteurs n'arrondissent pas pareil : un écart d'un ou deux niveaux est
le leur, un écart franc est une forme qui manque ou qui bouge.

    python3 -I outils/pilote/comparer_captures.py <avant.png> <apres.png> [part tolérée, en pour mille : 1]

Sort 1 si plus de cette part des points diffère de plus de 32 niveaux sur 255, ou si les tailles diffèrent.
"""
import struct
import sys
import zlib

FRANC = 32


def points(chemin):
    """Largeur, hauteur, octets par point, et les lignes défiltrées d'un PNG de huit bits, non entrelacé."""
    octets = open(chemin, "rb").read()
    assert octets[:8] == b"\x89PNG\r\n\x1a\n", f"{chemin} n'est pas un PNG"
    i, brut = 8, b""
    while i < len(octets):
        (n,), sorte = struct.unpack(">I", octets[i : i + 4]), octets[i + 4 : i + 8]
        corps = octets[i + 8 : i + 8 + n]
        if sorte == b"IHDR":
            l, h, bits, couleur, _, _, entrelace = struct.unpack(">IIBBBBB", corps)
            assert bits == 8 and couleur in (2, 6) and not entrelace, f"{chemin} : une sorte de PNG que ce lecteur ne lit pas"
        elif sorte == b"IDAT":
            brut += corps
        i += 12 + n
    pas = {2: 3, 6: 4}[couleur]
    brut, lignes, avant = zlib.decompress(brut), [], bytearray(l * pas)
    for y in range(h):
        d = y * (l * pas + 1)
        filtre, ligne = brut[d], bytearray(brut[d + 1 : d + 1 + l * pas])
        for x in range(l * pas) if filtre else ():
            a = ligne[x - pas] if x >= pas else 0
            b, c = avant[x], avant[x - pas] if x >= pas else 0
            if filtre == 1:
                p = a
            elif filtre == 2:
                p = b
            elif filtre == 3:
                p = (a + b) // 2
            else:
                e = a + b - c
                p = min((abs(e - a), 0, a), (abs(e - b), 1, b), (abs(e - c), 2, c))[2]
            ligne[x] = (ligne[x] + p) & 255
        lignes.append(ligne)
        avant = ligne
    return l, h, pas, lignes


def main():
    (l, h, p, une), (l2, h2, q, autre) = points(sys.argv[1]), points(sys.argv[2])
    tolere = float(sys.argv[3]) if len(sys.argv) > 3 else 1.0
    if (l, h) != (l2, h2):
        print(f"NON  les tailles diffèrent : {l} x {h}, {l2} x {h2}")
        return 1
    francs, pire, boite = 0, 0, [l, h, -1, -1]
    for y in range(h):
        a, b = une[y], autre[y]
        if p == q and a == b:
            continue
        for x in range(l):
            e = max(abs(a[x * p + c] - b[x * q + c]) for c in range(3))
            pire = max(pire, e)
            if e > FRANC:
                francs += 1
                boite = [min(boite[0], x), min(boite[1], y), max(boite[2], x), max(boite[3], y)]
    part = 1000 * francs / (l * h)
    ou = f", de {tuple(boite[:2])} à {tuple(boite[2:])}" if francs else ""
    print(f"{'OUI' if part <= tolere else 'NON'}  la même image : {francs} points francs sur {l * h} ({part:.2f} ‰), pire écart {pire}{ou}")
    return part > tolere


sys.exit(main())
