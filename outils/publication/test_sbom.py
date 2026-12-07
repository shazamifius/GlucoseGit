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


# La forme de `gradle :app:dependencies --configuration releaseRuntimeClasspath` (Gradle 9).
ARBRE = """
releaseRuntimeClasspath - Runtime classpath of '/release'.
+--- androidx.games:games-activity:4.4.0
|    +--- androidx.appcompat:appcompat:1.2.0 -> 1.7.1
|    |    +--- androidx.annotation:annotation:1.3.0 -> 1.8.1
|    |    |    \\--- androidx.annotation:annotation-jvm:1.8.1
|    |    |         \\--- org.jetbrains.kotlin:kotlin-stdlib:1.9.24 -> 2.0.21
|    |    \\--- androidx.core:core:1.9.0 -> 1.16.0 (*)
|    \\--- androidx.lifecycle:lifecycle-common:2.8.7 (c)
+--- androidx.appcompat:appcompat:1.7.1 (*)
+--- androidx.core:core:1.16.0
|    +--- androidx.annotation:annotation:1.8.1 (*)
|    \\--- androidx.collection:collection:1.4.2 -> androidx.collection:collection-jvm:1.4.2
+--- project :glucose (n)
\\--- androidx.lifecycle:lifecycle-runtime:2.6.1 (n)

(c) - A dependency constraint, not a dependency.
"""


class ArbreGradle(unittest.TestCase):
    def test_l_arbre_donne_chaque_bibliotheque_a_sa_version_retenue_une_fois(self):
        vues = sbom.arbre_gradle(ARBRE)
        self.assertIn(("androidx.appcompat", "appcompat", "1.7.1"), vues)
        self.assertIn(("org.jetbrains.kotlin", "kotlin-stdlib", "2.0.21"), vues)
        self.assertIn(("androidx.collection", "collection-jvm", "1.4.2"), vues, "la substitution")
        self.assertNotIn(("androidx.appcompat", "appcompat", "1.2.0"), vues, "la version retenue seule")
        self.assertEqual(len(vues), len(set(vues)), "chacune une fois")
        noms = {(g, n) for g, n, _ in vues}
        self.assertNotIn(("androidx.lifecycle", "lifecycle-runtime"), noms, "(n) n'est pas résolu")
        self.assertNotIn(("androidx.lifecycle", "lifecycle-common"), noms, "(c) est une contrainte")
        self.assertEqual(len(vues), 7)

    def test_avec_l_arbre_les_tirees_y_sont_et_sont_dites(self):
        with tempfile.TemporaryDirectory() as r:
            chemin = os.path.join(r, "arbre.txt")
            with open(chemin, "w", encoding="utf-8") as f:
                f.write(ARBRE)
            entrees = sbom.java(RACINE, chemin)
        par_nom = {e["name"]: e for e in entrees}
        self.assertIn("Tirée", par_nom["org.jetbrains.kotlin:kotlin-stdlib"]["comment"])
        self.assertIn("Déclarée", par_nom["androidx.core:core"]["comment"])
        self.assertFalse(any("pas listé" in e["comment"] for e in entrees))

    def test_un_arbre_d_un_autre_apk_arrete_tout(self):
        with tempfile.TemporaryDirectory() as r:
            chemin = os.path.join(r, "arbre.txt")
            with open(chemin, "w", encoding="utf-8") as f:
                f.write("+--- a:b:1\n")
            with self.assertRaises(SystemExit) as e:
                sbom.java(RACINE, chemin)
            self.assertIn("games-activity", str(e.exception))

    def test_une_ligne_illisible_arrete_tout(self):
        with self.assertRaises(SystemExit):
            sbom.arbre_gradle("+--- seulement-un-nom\n")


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

    def test_avec_l_arbre_le_document_porte_les_tirees(self):
        with tempfile.TemporaryDirectory() as r:
            sortie, arbre = os.path.join(r, "sbom.json"), os.path.join(r, "arbre.txt")
            with open(arbre, "w", encoding="utf-8") as f:
                f.write(ARBRE)
            argv = ["sbom.py", os.path.join(RACINE, "Cargo.lock"), "9.9.9", "abc", "2026-12-07T00:00:00Z",
                    sortie, arbre]
            with mock.patch("sys.argv", argv):
                sbom.main()
            import json
            with open(sortie, encoding="utf-8") as f:
                noms = [p["name"] for p in json.load(f)["packages"]]
        self.assertIn("org.jetbrains.kotlin:kotlin-stdlib", noms)



class Publication(unittest.TestCase):
    def test_la_publication_ecrit_l_arbre_le_transmet_et_le_donne_au_sbom(self):
        with open(os.path.join(RACINE, ".github", "workflows", "publier.yml"), encoding="utf-8") as f:
            texte = f.read()
        arbre = '"$RUNNER_TEMP/publie/dependances-android.txt"'
        self.assertIn(f":app:dependencies --configuration releaseRuntimeClasspath > {arbre}", texte)
        self.assertIn("${{ runner.temp }}/publie/dependances-android.txt\n          if-no-files-found", texte)
        appel = texte[texte.index("python outils/publication/sbom.py"):]
        self.assertIn(arbre, appel[: appel.index("\n\n")])


if __name__ == "__main__":
    unittest.main()
