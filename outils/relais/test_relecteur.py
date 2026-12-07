"""Le relecteur : `python3 -I outils/relais/test_relecteur.py`."""
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import relecteur as r  # noqa: E402

AVANT = '''
fn aide() { let s = "}"; }

#[test]
fn garde_le_titre() {
    let t = "{ pas une accolade";
    assert_eq!(t.len(), 18);
    assert!(true); // assert!(compté ? non)
}

#[test]
#[should_panic]
fn refuse_le_vide() { panic!("vide") }

/* #[test] fn fantome() { } */
#[test]
fn reste() { assert!(1 == 1); }
'''


class Extraire(unittest.TestCase):
    def test_une_accolade_dans_une_chaine_ne_ferme_rien(self):
        ep = r.epreuves_rust(AVANT)
        self.assertEqual(sorted(ep), ["garde_le_titre", "refuse_le_vide", "reste"])
        self.assertIn("assert!(true)", ep["garde_le_titre"][1])
        self.assertTrue(ep["garde_le_titre"][1].endswith("}"))

    def test_les_assertions_des_commentaires_ne_comptent_pas(self):
        corps = r.epreuves_rust(AVANT)["garde_le_titre"][1]
        self.assertEqual(r.assertions("a.rs", corps), 2)

    def test_les_attributs_sont_ceux_de_l_epreuve(self):
        ep = r.epreuves_rust(AVANT)
        self.assertIn("should_panic", ep["refuse_le_vide"][0])
        self.assertNotIn("should_panic", ep["reste"][0])

    def test_python(self):
        source = "class T:\n    @unittest.skip('x')\n    def test_a(self):\n        self.assertEqual(1, 1)\n\n    def aide(self):\n        pass\n"
        ep = r.epreuves_python(source)
        self.assertEqual(list(ep), ["test_a"])
        self.assertTrue(r.mise_de_cote(ep["test_a"][0]))
        self.assertEqual(r.assertions("t.py", ep["test_a"][1]), 1)


class Comparer(unittest.TestCase):
    def soupcons(self, apres):
        return r.comparer_fichier("a.rs", AVANT, apres)[1]

    def test_rien_de_change_rien_a_relire(self):
        self.assertEqual(r.comparer_fichier("a.rs", AVANT, AVANT), ([], []))

    def test_une_assertion_de_moins(self):
        apres = AVANT.replace("    assert!(true); // assert!(compté ? non)\n", "")
        self.assertEqual(self.soupcons(apres), ["a.rs::garde_le_titre — assertions 2 → 1"])

    def test_mise_de_cote(self):
        apres = AVANT.replace("#[test]\nfn reste", "#[test]\n#[ignore]\nfn reste")
        self.assertEqual(self.soupcons(apres), ["a.rs::reste — mise de côté (ignore ou skip)"])

    def test_retiree(self):
        apres = AVANT.replace("#[test]\nfn reste() { assert!(1 == 1); }\n", "")
        self.assertEqual(self.soupcons(apres), ["a.rs::reste — retirée"])

    def test_should_panic(self):
        apres = AVANT.replace("#[should_panic]\n", "")
        self.assertIn("a.rs::refuse_le_vide — #[should_panic] change", self.soupcons(apres))

    def test_une_epreuve_ajoutee_ou_renforcee_n_est_pas_soupconnee(self):
        apres = AVANT + "\n#[test]\nfn neuve() { assert!(2 > 1); }\n"
        apres = apres.replace("assert!(1 == 1);", "assert!(1 == 1); assert!(2 == 2);")
        rapport, soupcons = r.comparer_fichier("a.rs", AVANT, apres)
        self.assertEqual(soupcons, [])
        self.assertEqual(len(rapport), 2)


class DansUnDepot(unittest.TestCase):
    def test_le_dossier_de_travail_et_les_cliquets(self):
        with tempfile.TemporaryDirectory() as dossier:
            ici = os.getcwd()
            os.chdir(dossier)
            try:
                git = lambda *a: subprocess.run(["git", *a], check=True, capture_output=True)  # noqa: E731
                git("init", "-q")
                git("config", "user.email", "x@x")
                git("config", "user.name", "x")
                Path("a.rs").write_text(AVANT)
                cliquets = Path(r.CLIQUETS)
                cliquets.parent.mkdir(parents=True)
                cliquets.write_text("#[test]\nfn borne() { assert!(80 <= 80); }\n")
                git("add", ".")
                git("commit", "-qm", "un")
                Path("a.rs").write_text(AVANT.replace("#[test]\nfn reste", "#[test]\n#[ignore]\nfn reste"))
                cliquets.write_text("#[test]\nfn borne() { assert!(81 <= 81); }\n")
                Path("b.py").write_text("def test_neuf():\n    assert True\n")
                rapport, soupcons = r.relire("HEAD")
            finally:
                os.chdir(ici)
        self.assertIn("a.rs::reste — mise de côté (ignore ou skip)", soupcons)
        self.assertTrue(any(s.startswith(r.CLIQUETS) and "cliquets" in s for s in soupcons))
        self.assertTrue(any("b.py::test_neuf" in ligne for ligne in rapport))


if __name__ == "__main__":
    unittest.main()
