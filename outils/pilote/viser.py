#!/usr/bin/env python3
"""Où est, à l'écran, le coin d'une boîte du monde ? (🐞 70, fiche 300)

usage : viser.py <sortie.txt> <x> <y> <largeur> <hauteur> <nw|ne|sw|se|centre>
        viser.py <sortie.txt> languette <ouvrir|creer|revenir|partager|minimiser|etirer|classique>

Lit la dernière image de la trace GLUCOSE_PERF=1 (`vue_x`, `vue_y`, `vue_echelle_ppm` : la caméra, échelle × 10⁶) ;
écran = monde × échelle + (vue_x, vue_y). Écrit « x y » (pixels de la capture) sur la sortie.

Une languette du rideau en focus (🐞 139, fiche 389) : son centre, tel que l'application le calcule
pour son propre clic (`rideaux::places`), lu dans la dernière image de la trace — jamais une
coordonnée posée à la main. Absente de la dernière image : elle n'est pas à l'écran.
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


def languette(chemin, nom):
    derniere = None
    with open(chemin, errors="replace") as f:
        for ligne in f:
            if "vue_echelle_ppm=" in ligne:
                derniere = ligne
    m = derniere and re.search(rf"languette_{nom}_x=([\d.]+).*?languette_{nom}_y=([\d.]+)", derniere)
    if not m:
        sys.exit(f"viser : aucune languette « {nom} » dans la dernière image (une membrane en focus ?)")
    print(round(float(m[1])), round(float(m[2])))


def main():
    if len(sys.argv) == 4 and sys.argv[2] == "languette":
        return languette(sys.argv[1], sys.argv[3])
    if len(sys.argv) != 7:
        sys.exit(__doc__)
    chemin, x, y, l, h, coin = sys.argv[1:]
    x, y, l, h = map(float, (x, y, l, h))
    vx, vy, k = camera(chemin)
    dx, dy = {"nw": (0, 0), "ne": (1, 0), "sw": (0, 1), "se": (1, 1), "centre": (.5, .5)}[coin]
    print(round((x + dx * l) * k + vx), round((y + dy * h) * k + vy))


main()
