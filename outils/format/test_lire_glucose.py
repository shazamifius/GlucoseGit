"""**`FORMAT.md` tient-elle parole ?** Le petit lecteur, écrit d'après la page seule, relit chaque fichier d'essai que Glucose a écrit.

    python3 -m unittest -v test_lire_glucose          (dans outils/format)
    ATTENDUS=1 python3 -m unittest test_lire_glucose  récrit ce qu'on attend : à relire à l'œil contre le vrai document

Ni Glucose, ni Rust : Python seul. Qui change le format sans changer la page, ou l'inverse, le voit ici.
"""
import glob
import hashlib
import json
import os
import re
import struct
import unittest

import lire_glucose

ICI = os.path.dirname(os.path.abspath(__file__))
RACINE = os.path.dirname(os.path.dirname(ICI))
ATTENDUS = os.path.join(ICI, "attendus")
sha = lambda o: hashlib.sha256(o).digest()


def fichiers():
    """Tous les documents d'essai du dépôt : ceux de la page, et un par ancien schéma, où chaque champ a une valeur à lui."""
    ou = [os.path.join(ICI, "*.glucose"), os.path.join(RACINE, "crates/glucose-core/tests/persist_fixture/*.glucose")]
    return sorted(f for o in ou for f in glob.glob(o))


def lire(chemin):
    with open(chemin, "rb") as f:
        return f.read()


def octets(nom):
    return lire(next(f for f in fichiers() if os.path.basename(f) == nom))


def entrees(o):
    """Où commence chaque entrée de la queue, la somme d'avant elle, et la fin du fichier avec la dernière somme."""
    n = struct.unpack("<I", o[12:16])[0]
    table = o[16:16 + 56 * n]
    p = max(sum(struct.unpack("<QQ", table[56 * i + 8:56 * i + 24])) for i in range(n))
    somme, vues = sha(table)[:8], []
    while p < len(o):
        vues.append((p, somme))
        somme, p = o[p + 8:p + 16], p + 16 + struct.unpack("<I", o[p + 4:p + 8])[0]
    return vues, somme


def entree(somme, nature, contenu):
    """Une entrée de plus, telle que la page la décrit."""
    tete = bytes([nature]) + struct.pack("<I", len(contenu))
    return bytes([nature, 0, 0, 0]) + tete[1:] + sha(somme + tete + sha(contenu))[:8] + contenu


class LaPageTientParole(unittest.TestCase):
    maxDiff = 2000

    def test_chaque_fichier_dit_ce_qu_il_doit_dire(self):
        self.assertGreaterEqual(len(fichiers()), 10, "aveugle : où sont les fichiers d'essai ?")
        for f in fichiers():
            nom = os.path.basename(f)[:-len(".glucose")]
            with self.subTest(nom):
                doc, images, vu = lire_glucose.ouvrir(lire(f))
                self.assertEqual(vu["abîmé"], [])
                lu = {"document": doc, "images": {c: o and hashlib.sha256(o).hexdigest() for c, o in images.items()}, "vu": vu}
                lu = json.loads(json.dumps(lu, ensure_ascii=False))
                attendu = os.path.join(ATTENDUS, nom + ".json")
                if os.environ.get("ATTENDUS"):
                    os.makedirs(ATTENDUS, exist_ok=True)
                    with open(attendu, "w", encoding="utf-8") as g:
                        json.dump(lu, g, ensure_ascii=False, indent=1)
                        g.write("\n")
                self.assertEqual(lu, json.loads(lire(attendu)))

    def test_la_page_le_lecteur_et_glucose_en_sont_au_meme_schema(self):
        page = lire(os.path.join(RACINE, "FORMAT.md")).decode()
        code = lire(os.path.join(RACINE, "crates/glucose-core/src/persist.rs")).decode()
        page = re.search(r"un schéma plus récent que (\d+)", page)[1]
        code = re.search(r"DOCUMENT_VERSION: u16 = (\d+);", code)[1]
        self.assertEqual((page, code), (str(lire_glucose.SCHEMA_MAX),) * 2)

    def test_chaque_schema_a_son_fichier(self):
        """Un schéma sans fichier d'essai est un « dès N » que personne n'a relu."""
        vus = set()
        for f in fichiers():
            o = lire(f)
            vus.add(lire_glucose.ouvrir(o)[2]["schéma de la base"])
            for p, _ in entrees(o)[0]:
                if o[p] in (2, 3):
                    vus.add(struct.unpack("<H", o[p + 16:p + 18])[0])
        manquent = set(range(1, lire_glucose.SCHEMA_MAX + 1)) - vus
        self.assertLessEqual(manquent, SANS_FICHIER, "un schéma de plus sans fichier d'essai")
        self.assertEqual(manquent, SANS_FICHIER, "celui-ci a son fichier : le retirer de la liste")

    def test_chaque_edition_est_rejouee(self):
        """Une édition qu'aucun fichier ne porte est une ligne de la page que personne n'a relue."""
        vues, vraie = set(), lire_glucose.edition

        def noter(r, doc):
            vues.add(r.o[r.p])
            vraie(r, doc)

        lire_glucose.edition = noter
        try:
            for f in fichiers():
                lire_glucose.ouvrir(lire(f))
        finally:
            lire_glucose.edition = vraie
        self.assertEqual(vues, set(range(14)))

    def test_une_queue_coupee_rend_le_document_d_avant(self):
        o = octets("exemple.glucose")
        ou = entrees(o)[0]
        self.assertGreater(len(ou), 10, "aveugle")
        for k, (p, _) in enumerate(ou):
            vu = lire_glucose.ouvrir(o[:p])[2]
            self.assertEqual((sum(vu["entrées"].values()), vu["abîmé"]), (k, []))
            vu = lire_glucose.ouvrir(o[:p + 9])[2]
            self.assertEqual((sum(vu["entrées"].values()), len(vu["abîmé"])), (k, 1), "il manque, et il le dit")

    def test_un_octet_change_se_voit_partout(self):
        o = octets("exemple.glucose")
        for p in range(0, len(o), 7):
            abime = bytearray(o)
            abime[p] ^= 0x10
            try:
                vu = lire_glucose.ouvrir(bytes(abime))[2]
            except (ValueError, KeyError, IndexError, struct.error):
                continue
            self.assertTrue(vu["abîmé"], f"l'octet {p} a changé et rien ne le dit")

    def test_ce_qui_viendra_se_saute_ou_se_refuse(self):
        o = octets("exemple.glucose")
        doc, _, vu = lire_glucose.ouvrir(o)
        somme = entrees(o)[1]
        plus = lire_glucose.ouvrir(o + entree(somme, 0xF0, b"une idee de 2040"))
        self.assertEqual((plus[0], plus[2]["abîmé"]), (doc, []), "une nature de 0x80 ou plus se saute")
        with self.assertRaises(ValueError):
            lire_glucose.ouvrir(o + entree(somme, 0x40, b"une idee de 2040"))
        with self.assertRaises(ValueError):
            lire_glucose.ouvrir(o[:10] + struct.pack("<H", lire_glucose.SCHEMA_MAX + 1) + o[12:])
        with self.assertRaises(ValueError):
            lire_glucose.ouvrir(o[:8] + struct.pack("<HH", 3, 6) + o[12:])


    def test_un_deplacement_emporte_la_fleche_et_une_vue_pose_la_camera(self):
        """Aucun fichier d'essai n'en porte : ce geste et cette vue sont écrits ici d'après la page."""
        o = octets("riche-v5.glucose")
        avant = lire_glucose.ouvrir(o)[0]
        tableau = avant["tableaux"][0]
        sortes = [a["sorte"] for a in tableau["annotations"]]
        fleche, texte = sortes.index("fleche"), sortes.index("texte")
        nom = tableau["id"].encode()
        nom = bytes([len(nom)]) + nom
        geste = struct.pack("<HqQ", 5, 0, 0) + b"\x01\x06" + nom + struct.pack("<dd", 10, -3)
        # Aucune image ; le texte et la flèche ; aucun dossier ; aucun bout qui suive.
        geste += bytes([0, 2, texte, fleche, 0, 0])
        somme = entrees(o)[1]
        un = entree(somme, 2, geste)
        vue = nom + b"\x01" + nom + struct.pack("<ddd", 7, 8, 0.5) + b"\x00"
        apres = lire_glucose.ouvrir(o + un + entree(un[8:16], 6, vue))[0]["tableaux"][0]
        for i in (texte, fleche):
            attendu = json.loads(json.dumps(tableau["annotations"][i]))
            for p in [attendu, *attendu.get("points", [])]:
                p["x"], p["y"] = p["x"] + 10, p["y"] - 3
            if i == fleche:
                attendu["x2"], attendu["y2"] = attendu["x2"] + 10, attendu["y2"] - 3
            self.assertEqual(apres["annotations"][i], attendu)
        self.assertEqual((apres["camera"], apres["signets"]), ({"x": 7, "y": 8, "echelle": 0.5}, []))


    def test_les_gestes_d_un_vieux_storyboard_se_rejouent(self):
        """Deux gestes écrits par les Glucose des schémas 3 et 4 : l'avant et l'après du storyboard y sont sans rang."""
        for schema, cases in ((3, 8), (4, 1)):
            with self.subTest(schema):
                chemin = os.path.join(RACINE, "crates/glucose-core/tests/persist_fixture", f"storyboard-v{schema}.geste")
                r = lire_glucose.Lecteur(lire(chemin))
                r.v = r.u16()
                self.assertEqual(r.v, schema)
                r.i64(), r.u64()
                n = r.compte()
                # Le tableau qu'ils touchent : son nom est au début de la première édition.
                nom = lire_glucose.Lecteur(r.o[r.p + 1:]).texte()
                tableau = {"id": nom, "panneaux": [], "storyboards": []}
                for _ in range(n):
                    lire_glucose.edition(r, {"tableaux": [tableau]})
                r.fini()
                self.assertEqual((len(tableau["storyboards"]), len(tableau["panneaux"])), (1, cases))


# Les schémas qui n'ont encore aucun fichier d'essai. Cette liste ne fait que raccourcir.
SANS_FICHIER = {8, 12, 13, 14, 15}

if __name__ == "__main__":
    unittest.main()
