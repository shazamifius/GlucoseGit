#!/usr/bin/env python3
"""**Deux constructions du même commit sont-elles le même programme ?** (reproche 26 de la fiche 495)

    python3 outils/comparer_constructions.py <dossier ou programme> <l'autre>

Les mêmes octets : « identiques », et rien d'autre à dire. Sinon, où ils diffèrent — la section de l'ELF ou du PE, combien
d'octets — et **les chemins de la machine qui construit** qu'on lit dans l'un et pas dans l'autre : la cause la plus ordinaire.
"""
import hashlib
import os
import re
import struct
import sys

CHEMIN = re.compile(rb"(?:/(?:home|build|root|tmp|Users|runner)/|[A-Za-z]:\\)[\x21-\x7e]{3,160}")


def programme(p):
    if os.path.isdir(p):
        p = next(os.path.join(p, f) for f in sorted(os.listdir(p)) if f.startswith("glucose-desktop"))
    with open(p, "rb") as f:
        return f.read()


def sections(o):
    """`[(nom, début, fin)]` dans le fichier ; vide si ce n'est ni un ELF de 64 bits ni un PE."""
    if o[:4] == b"\x7fELF" and o[4] == 2:
        table, (taille, combien, noms) = struct.unpack_from("<Q", o, 40)[0], struct.unpack_from("<HHH", o, 58)
        lues = [struct.unpack_from("<IIQQQQ", o, table + i * taille) for i in range(combien)]
        debut = lues[noms][4]
        nom = lambda i: o[debut + i:o.index(b"\0", debut + i)].decode(errors="replace")
        # Le type 8 (NOBITS) ne tient aucune place dans le fichier.
        return [(nom(s[0]), s[4], s[4] + s[5]) for s in lues if s[1] != 8 and s[5]]
    if o[:2] == b"MZ":
        pe = struct.unpack_from("<I", o, 60)[0]
        combien, options = struct.unpack_from("<H", o, pe + 6)[0], struct.unpack_from("<H", o, pe + 20)[0]
        lues = [struct.unpack_from("<8sIIII", o, pe + 24 + options + 40 * i) for i in range(combien)]
        return [(s[0].rstrip(b"\0").decode(errors="replace"), s[4], s[4] + s[3]) for s in lues if s[3]]
    return []


def comparer(a, b):
    """`(identiques, les lignes à dire)`."""
    empreintes = [hashlib.sha256(o).hexdigest() for o in (a, b)]
    if a == b:
        return True, [f"identiques : {empreintes[0]}"]
    dit = [f"différents : {len(a)} et {len(b)} octets", *("  " + e for e in empreintes)]
    d_a, d_b = dict((n, a[i:j]) for n, i, j in sections(a)), dict((n, b[i:j]) for n, i, j in sections(b))
    for nom in dict.fromkeys([*d_a, *d_b]):
        x, y = d_a.get(nom, b""), d_b.get(nom, b"")
        if x != y:
            n = sum(p != q for p, q in zip(x, y)) + abs(len(x) - len(y))
            dit.append(f"  {nom} : {n} octets sur {max(len(x), len(y))}")
    ca, cb = set(CHEMIN.findall(a)), set(CHEMIN.findall(b))
    for qui, siens in (("le premier", ca - cb), ("le second", cb - ca)):
        for c in sorted(siens)[:8]:
            dit.append(f"  chemin dans {qui} seul : {c.decode(errors='replace')}")
        if len(siens) > 8:
            dit.append(f"  … et {len(siens) - 8} autres")
    return False, dit


if __name__ == "__main__":
    memes, lignes = comparer(programme(sys.argv[1]), programme(sys.argv[2]))
    print("\n".join([f"{sys.argv[1]} et {sys.argv[2]} :", *lignes]))
    sys.exit(0 if memes else 1)
