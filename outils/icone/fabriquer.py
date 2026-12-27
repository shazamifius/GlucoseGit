#!/usr/bin/env python3
"""L'icône de Glucose : un seul dessin, d'où sortent toutes les tailles et tous les formats.

    python3 -I outils/icone/fabriquer.py                  # refait tout depuis outils/icone/glucose.svg
    python3 -I outils/icone/fabriquer.py --prendre x.png  # un autre dessin prend sa place (SVG, ou PNG carré)

Le dessin est sur une grille de seize : à 16 pixels, chaque bord tombe sur un pixel entier. S'il est trop
chargé en petit, `glucose-petit.svg` le remplace jusqu'à 24 pixels ; prendre un autre dessin le retire. `resvg` le
rend (`nix build nixpkgs#resvg`, ou celui du PATH). Ce qui sort est commité : personne n'a besoin de
`resvg` pour compiler Glucose. `empreintes.json` dit de quel dessin chaque fichier est né ; une épreuve
(`outils/publication/test_icone.py`) refuse une image changée à la main, ou un dessin jamais refait.
"""
import base64
import hashlib
import json
import shutil
import struct
import subprocess
import sys
import tempfile
import zlib
from pathlib import Path

RACINE = Path(__file__).resolve().parents[2]
DESSIN = 'outils/icone/glucose.svg'
PETIT, JUSQU_A = 'outils/icone/glucose-petit.svg', 24
EMPREINTES = 'outils/icone/empreintes.json'
IMAGES = {
    'crates/glucose-desktop/assets/icone-128.png': 128,
    'outils/paquets/icones/32x32.png': 32,
    'outils/paquets/icones/128x128.png': 128,
    'outils/paquets/icones/256x256.png': 256,
    'android/app/src/main/res/drawable-nodpi/icone.png': 512,
}
ICO = 'outils/installeur/glucose.ico'
ICNS = 'outils/mac/glucose.icns'
# Les tailles que Windows demande, de la barre de titre au bureau en grand.
TAILLES_ICO = (16, 24, 32, 48, 64, 128, 256)
# Les noms d'Apple pour chaque taille ; ceux en « @2x » sont la même image, pour un écran deux fois plus fin.
TAILLES_ICNS = (('icp4', 16), ('icp5', 32), ('ic07', 128), ('ic08', 256), ('ic09', 512), ('ic10', 1024),
                ('ic11', 32), ('ic12', 64), ('ic13', 256), ('ic14', 512))
# Sur un Mac, le carreau d'une icône occupe 824 pixels sur 1024 ; bord à bord, elle paraît plus grosse que ses voisines.
CARREAU_MAC = 824 / 1024


def resvg():
    trouve = shutil.which('resvg')
    if trouve:
        return trouve
    sortie = subprocess.run(['nix', 'build', '--no-link', '--print-out-paths', 'nixpkgs#resvg'],
                            check=True, capture_output=True, text=True).stdout
    return sortie.split()[0] + '/bin/resvg'


def pixels(png):
    """Les lignes d'un PNG de `resvg` (huit bits, rouge, vert, bleu, opacité), ses filtres défaits."""
    taille, donnees, i = struct.unpack('>I', png[16:20])[0], b'', 8
    if png[24:29] != bytes((8, 6, 0, 0, 0)):
        sys.exit('resvg ne rend plus un PNG de huit bits avec opacité')
    while i < len(png):
        longueur = struct.unpack('>I', png[i:i + 4])[0]
        if png[i + 4:i + 8] == b'IDAT':
            donnees += png[i + 8:i + 8 + longueur]
        i += 12 + longueur
    brut, large, avant, lignes = zlib.decompress(donnees), taille * 4, bytes(taille * 4), []
    for y in range(taille):
        filtre, ligne = brut[y * (large + 1)], bytearray(brut[y * (large + 1) + 1:(y + 1) * (large + 1)])
        for x in range(large):
            g, h, c = (ligne[x - 4], avant[x], avant[x - 4]) if x >= 4 else (0, avant[x], 0)
            proche = min((abs(h - c), 0, g), (abs(g - c), 1, h), (abs(g + h - 2 * c), 2, c))[2]
            ligne[x] = (ligne[x] + (0, g, h, (g + h) // 2, proche)[filtre]) % 256
        lignes.append(bytes(ligne))
        avant = lignes[-1]
    return lignes


def bitmap(taille, png):
    """L'image telle que Windows la lit depuis toujours : bleu, vert, rouge, opacité, de bas en haut, puis un masque vide."""
    corps = b''.join(bytes(o for i in range(0, len(l), 4) for o in (l[i + 2], l[i + 1], l[i], l[i + 3]))
                     for l in reversed(pixels(png)))
    masque = bytes((taille + 31) // 32 * 4 * taille)
    return struct.pack('<IiiHHIIiiII', 40, taille, 2 * taille, 1, 32, 0, len(corps) + len(masque), 0, 0, 0, 0) + corps + masque


def ico(images):
    """Un fichier de Windows : la liste des tailles, puis les images bout à bout. Seule celle de 256 (dite 0)
    est un PNG : aux petites tailles, de vieux menus de Windows n'en lisent pas."""
    tete, corps, ou = struct.pack('<HHH', 0, 1, len(images)), b'', 6 + 16 * len(images)
    for taille, png in images:
        image = png if taille == 256 else bitmap(taille, png)
        tete += struct.pack('<BBBBHHII', taille % 256, taille % 256, 0, 0, 1, 32, len(image), ou + len(corps))
        corps += image
    return tete + corps


def icns(images):
    """Un fichier de Mac : chaque image derrière son nom de quatre lettres et sa longueur."""
    corps = b''.join(nom.encode() + struct.pack('>I', 8 + len(png)) + png for nom, png in images)
    return b'icns' + struct.pack('>I', 8 + len(corps)) + corps


def pour_mac(svg):
    marge = (1 - CARREAU_MAC) / 2 * 100
    dedans = base64.b64encode(svg).decode()
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><image x="{marge}" y="{marge}" '
            f'width="{100 * CARREAU_MAC}" height="{100 * CARREAU_MAC}" '
            f'href="data:image/svg+xml;base64,{dedans}"/></svg>').encode()


def prendre(chemin):
    contenu = Path(chemin).read_bytes()
    if contenu.startswith(b'\x89PNG'):
        l, h = struct.unpack('>II', contenu[16:24])
        if l != h or l < 1024:
            sys.exit(f'il faut un carré d\'au moins 1024 pixels ; celui-ci fait {l} × {h}')
        contenu = (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {l} {h}"><image width="{l}" height="{h}" '
                   f'href="data:image/png;base64,{base64.b64encode(contenu).decode()}"/></svg>\n').encode()
    (RACINE / DESSIN).write_bytes(contenu)
    (RACINE / PETIT).unlink(missing_ok=True)


def empreinte(chemin):
    return hashlib.sha256((RACINE / chemin).read_bytes()).hexdigest()


def fabriquer():
    outil, sources = resvg(), [c for c in (DESSIN, PETIT) if (RACINE / c).exists()]

    def dessin(taille):
        return (RACINE / (sources[-1] if taille <= JUSQU_A else DESSIN)).read_bytes()
    with tempfile.TemporaryDirectory() as d:
        def rendre(svg, taille):
            entree, sortie = Path(d, 'i.svg'), Path(d, 'o.png')
            entree.write_bytes(svg)
            subprocess.run([outil, '-w', str(taille), '-h', str(taille), entree, sortie], check=True)
            return sortie.read_bytes()
        faits = {chemin: rendre(dessin(taille), taille) for chemin, taille in IMAGES.items()}
        faits[ICO] = ico([(t, rendre(dessin(t), t)) for t in TAILLES_ICO])
        faits[ICNS] = icns([(nom, rendre(pour_mac(dessin(t)), t)) for nom, t in TAILLES_ICNS])
    for chemin, contenu in faits.items():
        (RACINE / chemin).write_bytes(contenu)
        print(f'{len(contenu):>8} octets  {chemin}')
    dit = {chemin: empreinte(chemin) for chemin in (*sources, *faits)}
    (RACINE / EMPREINTES).write_text(json.dumps(dit, indent=2) + '\n')


if __name__ == '__main__':
    if sys.argv[1:2] == ['--prendre'] and len(sys.argv) == 3:
        prendre(sys.argv[2])
    elif sys.argv[1:]:
        sys.exit(__doc__)
    fabriquer()
