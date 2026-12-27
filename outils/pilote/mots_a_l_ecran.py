"""Des mots clairs sont-ils peints dans ce rectangle d'une capture ? Dit « oui » ou « non ».

Usage : python3 -I mots_a_l_ecran.py <capture.png> <x> <y> <largeur> <hauteur>

Un mot a des dizaines de pixels clairs ; la lueur d'un bloc, un fond et sa grille n'en ont aucun.
Rien que la bibliothèque de Python : ce poste n'a pas d'outil d'image. Les PNG de `grim` : huit bits, sans entrelacement.
"""
import struct
import sys
import zlib

CLAIR = 140
ASSEZ = 20


def lignes(octets):
    """Les lignes de l'image, filtres défaits, et la taille d'un pixel."""
    pos, idat = 8, b""
    while pos < len(octets):
        n, sorte = struct.unpack(">I4s", octets[pos : pos + 8])
        corps = octets[pos + 8 : pos + 8 + n]
        if sorte == b"IHDR":
            largeur, hauteur, bits, couleur, _, _, entrelace = struct.unpack(">IIBBBBB", corps)
            if bits != 8 or couleur not in (2, 6) or entrelace:
                sys.exit("un PNG que cet outil ne lit pas")
            bpp = 3 if couleur == 2 else 4
        elif sorte == b"IDAT":
            idat += corps
        pos += n + 12
    brut, pas = zlib.decompress(idat), largeur * bpp
    avant = bytearray(pas)
    for y in range(hauteur):
        debut = y * (pas + 1)
        filtre, ligne = brut[debut], bytearray(brut[debut + 1 : debut + 1 + pas])
        for i in range(pas) if filtre else ():
            a = ligne[i - bpp] if i >= bpp else 0
            b = avant[i]
            c = avant[i - bpp] if i >= bpp else 0
            if filtre == 1:
                p = a
            elif filtre == 2:
                p = b
            elif filtre == 3:
                p = (a + b) // 2
            else:
                pa, pb, pc = abs(b - c), abs(a - c), abs(a + b - 2 * c)
                p = a if pa <= pb and pa <= pc else b if pb <= pc else c
            ligne[i] = (ligne[i] + p) & 255
        avant = ligne
        yield ligne, bpp


x, y, largeur, hauteur = map(int, sys.argv[2:6])
clairs = 0
with open(sys.argv[1], "rb") as f:
    for rang, (ligne, bpp) in enumerate(lignes(f.read())):
        if rang >= y + hauteur:
            break
        if rang >= y:
            clairs += sum(min(ligne[i * bpp : i * bpp + 3]) > CLAIR for i in range(x, x + largeur))
print("oui" if clairs >= ASSEZ else "non")
