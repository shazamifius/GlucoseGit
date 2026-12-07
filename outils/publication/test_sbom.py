"""Épreuves du SBOM (fiche 276) : `cd outils/publication && python3 -m unittest test_sbom`."""
import hashlib
import os
import tempfile
import unittest
from unittest import mock

import sbom

RACINE = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))


def ecrire(racine, chemin, octets=b"x"):
    plein = os.path.join(racine, chemin)
    os.makedirs(os.path.dirname(plein), exist_ok=True)
    with open(plein, "wb") as f:
        f.write(octets)


class Embarques(unittest.TestCase):
    def test_chaque_fichier_tiers_du_depot_a_sa_licence_et_son_empreinte(self):
        entrees = sbom.embarques(RACINE)
        noms = {e["name"] for e in entrees}
        self.assertIn("Twemoji (GlucoseEmoji-Couleur.ttf)", noms)
        self.assertIn("U-2-Net u2netp (detourage-u2netp.bin)", noms)
        inter = next(e for e in entrees if e["name"] == "Inter (Inter-Regular.ttf)")
        with open(os.path.join(RACINE, "crates/glucose-desktop/assets/Inter-Regular.ttf"), "rb") as f:
            attendu = hashlib.sha256(f.read()).hexdigest()
        self.assertEqual(inter["checksums"], [{"algorithm": "SHA256", "checksumValue": attendu}])
        self.assertEqual(inter["licenseDeclared"], "OFL-1.1")

    def test_une_licence_tierce_que_la_liste_ne_cite_pas_arrete_tout(self):
        with tempfile.TemporaryDirectory() as r:
            ecrire(r, "crates/a/LICENSE-A.txt")
            ecrire(r, "crates/a/a.ttf")
            ecrire(r, "crates/b/LICENSE-Oublie.txt")
            liste = [("A", "MIT", "https://a", "crates/a/LICENSE-A.txt", ["crates/a/*.ttf"], None)]
            with mock.patch.object(sbom, "EMBARQUES", liste):
                with self.assertRaises(SystemExit) as e:
                    sbom.embarques(r)
            self.assertIn("LICENSE-Oublie.txt", str(e.exception))

    def test_un_motif_qui_ne_trouve_rien_arrete_tout(self):
        with tempfile.TemporaryDirectory() as r:
            ecrire(r, "crates/a/LICENSE-A.txt")
            liste = [("A", "MIT", "https://a", "crates/a/LICENSE-A.txt", ["crates/a/*.ttf"], None)]
            with mock.patch.object(sbom, "EMBARQUES", liste):
                with self.assertRaises(SystemExit) as e:
                    sbom.embarques(r)
            self.assertIn("aucun fichier", str(e.exception))


class Java(unittest.TestCase):
    def test_les_bibliotheques_declarees_de_l_apk_y_sont(self):
        entrees = sbom.java(RACINE)
        purls = [e["externalRefs"][0]["referenceLocator"] for e in entrees]
        self.assertTrue(any(p.startswith("pkg:maven/androidx.games/games-activity@") for p in purls))
        self.assertTrue(all("pas listé" in e["comment"] for e in entrees))

    def test_aucune_declaration_lue_arrete_tout(self):
        with tempfile.TemporaryDirectory() as r:
            ecrire(r, "android/app/build.gradle.kts", b'dependencies {\n    api("a:b:1")\n}\n')
            with self.assertRaises(SystemExit):
                sbom.java(r)


class Document(unittest.TestCase):
    def test_le_document_publie_porte_les_trois_sources(self):
        with tempfile.TemporaryDirectory() as r:
            sortie = os.path.join(r, "sbom.json")
            argv = ["sbom.py", os.path.join(RACINE, "Cargo.lock"), "9.9.9", "abc", "2026-12-07T00:00:00Z", sortie]
            with mock.patch("sys.argv", argv):
                sbom.main()
            import json
            with open(sortie, encoding="utf-8") as f:
                noms = [p["name"] for p in json.load(f)["packages"]]
        self.assertIn("glucose-desktop", noms)
        self.assertIn("KaTeX fonts (KaTeX_Main-Regular.ttf)", noms)
        self.assertIn("androidx.core:core", noms)


if __name__ == "__main__":
    unittest.main()
