#!/usr/bin/env python3
"""**Quand l'écran a fini de changer** : des captures brutes d'un téléphone, nommées par leurs millisecondes (`840.raw`), et la
première depuis laquelle plus rien de visible ne bouge. Un écart de huit niveaux sur 255 ou moins ne se voit pas : deux dessins
de la même photo en laissent. L'heure du haut et les messages du bas ne comptent pas.
  python3 -I outils/android/quand_nette.py <dossier des captures> [capture à retrouver à la fin]
"""
import pathlib
import struct
import sys

INVISIBLE, HAUT, BAS = 8, 0.15, 0.83


def lire(chemin):
    octets = pathlib.Path(chemin).read_bytes()
    largeur, hauteur = struct.unpack_from("<II", octets)
    entete = len(octets) - largeur * hauteur * 4
    if largeur * hauteur == 0 or entete not in (12, 16):
        raise SystemExit(f"Pas joué : {chemin} n'est pas une capture brute")
    rang = largeur * 4
    return [octets[entete + y * rang : entete + (y + 1) * rang] for y in range(int(hauteur * HAUT), int(hauteur * BAS))]


def se_voit(a, b):
    return len(a) != len(b) or any(x != y and any(abs(i - j) > INVISIBLE for i, j in zip(x, y)) for x, y in zip(a, b))


def main():
    captures = sorted(pathlib.Path(sys.argv[1]).glob("*.raw"), key=lambda c: int(c.stem))
    if len(captures) < 3:
        raise SystemExit("Pas joué : moins de trois captures")
    fin, nette = lire(captures[-1]), captures[-1]
    for c in reversed(captures[:-1]):
        if se_voit(lire(c), fin):
            break
        nette = c
    restait = int(captures[-1].stem) - int(nette.stem)
    dit = f"nette à {nette.stem} ms" if restait >= 3000 else f"change encore à {nette.stem} ms"
    if len(sys.argv) > 2 and se_voit(lire(sys.argv[2]), fin):
        dit += ", PAS l'image d'avant"
    print(f"{dit} ({len(captures)} captures) : ", end="")


main()
