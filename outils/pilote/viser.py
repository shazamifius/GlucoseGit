#!/usr/bin/env python3
"""Où est, à l'écran, le coin d'une boîte du monde ? (🐞 70, fiche 300)

usage : viser.py <sortie.txt> <x> <y> <largeur> <hauteur> <nw|ne|sw|se|centre>

Lit la dernière image de la trace GLUCOSE_PERF=1 (`vue_x`, `vue_y`, `vue_echelle_ppm` : la caméra, échelle × 10⁶) ;
écran = monde × échelle + (vue_x, vue_y). Écrit « x y » (pixels de la capture) sur la sortie.
"""
import re
import sys


def camera(chemin):
    derniere = None
    with open(chemin, errors="replace") as f:
        for ligne in f:
            if "vue_echelle_ppm=" in ligne:
                derniere = ligne
    if derniere is None:
        sys.exit("viser : aucune image de la trace ne porte la caméra (GLUCOSE_PERF=1 ?)")
    lu = lambda nom: float(re.search(nom + r"=(-?[\d.]+(?:e-?\d+)?)", derniere)[1])
    return lu("vue_x"), lu("vue_y"), lu("vue_echelle_ppm") / 1e6


def main():
    if len(sys.argv) != 7:
        sys.exit(__doc__)
    chemin, x, y, l, h, coin = sys.argv[1:]
    x, y, l, h = map(float, (x, y, l, h))
    vx, vy, k = camera(chemin)
    dx, dy = {"nw": (0, 0), "ne": (1, 0), "sw": (0, 1), "se": (1, 1), "centre": (.5, .5)}[coin]
    print(round((x + dx * l) * k + vx), round((y + dy * h) * k + vy))


main()
