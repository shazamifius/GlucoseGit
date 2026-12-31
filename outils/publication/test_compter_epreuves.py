"""Le compte des épreuves vient des journaux, et un journal muet ou une épreuve tombée arrête la publication."""
import unittest

from compter_epreuves import celle_du_commit, compter, rapport

H = "2026-12-23T02:00:00.1234567Z "
RUST = (H + "test result: ok. 3514 passed; 0 failed; 29 ignored; 0 measured; 0 filtered out; finished in 63.66s\n"
        + H + "test result: ok. 30 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.51s\n")
NODE = H + "# tests 21\n" + H + "# pass 20\n" + H + "# fail 0\n" + H + "# skipped 1\n"
PYTHON = H + "Ran 41 tests in 0.120s\n" + H + "\n" + H + "OK\n"


def dit(*taches):
    return rapport(taches, "a" * 40, "2.0.4-beta.25", "https://exemple/1", "2026-12-23T02:10:00Z")


class LeCompteDesEpreuves(unittest.TestCase):
    def test_chaque_langue_se_compte(self):
        self.assertEqual(compter(RUST), (3544, 0, 29))
        self.assertEqual(compter(NODE), (20, 0, 1))
        self.assertEqual(compter(NODE.replace("#", "ℹ")), (20, 0, 1))
        self.assertEqual(compter(PYTHON), (41, 0, 0))
        self.assertEqual(compter("Ran 5 tests in 1s\nFAILED (failures=2)"), (3, 2, 0))
        heure = "2026-12-31T00:43:54.3343033Z "
        self.assertEqual(compter(f"{heure}Ran 9 tests in 1s\n{heure}\n{heure}FAILED (failures=1, errors=3)\n"), (5, 4, 0))

    def test_un_titre_qui_cite_une_chute_n_en_est_pas_une(self):
        cite = "2026-12-31T00:43:54.3343033Z « FAILED (failures=1, errors=49) » ne disait pas quoi réparer (30/12). ... ok\n"
        self.assertEqual(compter(cite + PYTHON), compter(PYTHON))

    def test_la_verte_se_lit_sinon_la_plus_recente(self):
        rouge, verte = {"id": 2, "conclusion": "failure"}, {"id": 1, "conclusion": "success"}
        self.assertEqual(celle_du_commit([rouge, verte])["id"], 1)
        self.assertEqual(celle_du_commit([rouge, {"id": 1, "conclusion": "cancelled"}])["id"], 2)

    def test_le_rapport_dit_chaque_machine_et_le_total(self):
        texte = dit(("Linux", RUST), ("Les serveurs", NODE + PYTHON), ("Un paquet", "construit"))
        self.assertIn("a" * 40, texte)
        self.assertRegex(texte, r"Linux +3544 passées +29 de côté")
        self.assertRegex(texte, r"Les serveurs +61 passées +1 de côté")
        self.assertRegex(texte, r"en tout +3605 passées +30 de côté")
        self.assertNotIn("Un paquet", texte)

    def test_rien_de_lu_ou_une_tombee_arrete(self):
        for taches in ([], [("Linux", "autre format")], [("Linux", RUST.replace("30 passed; 0 failed", "29 passed; 1 failed"))]):
            with self.assertRaises(ValueError):
                dit(*taches)


if __name__ == "__main__":
    unittest.main()
