"""La porte en ligne égale au dépôt : le déploiement et la publication refusent l'écart (fiche 363)."""
import subprocess
import tempfile
import unittest
from pathlib import Path

import verifier_porte as v


def git(racine, *args):
    subprocess.run(["git", *args], cwd=racine, check=True, capture_output=True)


class LaPorteEgaleAuDepot(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        base = Path(self.tmp.name)
        self.depot, distant = base / "depot", base / "distant.git"
        git(base, "init", "-q", "--bare", str(distant))
        git(base, "init", "-q", "-b", "main", str(self.depot))
        (self.depot / "outils/porte/src").mkdir(parents=True)
        (self.depot / "outils/porte/src/index.js").write_text("export default {};\n")
        (self.depot / "outils/porte/wrangler.jsonc").write_text("{}\n")
        (self.depot / "outils/porte/test").mkdir()
        (self.depot / "outils/porte/test/a.test.js").write_text("// une épreuve\n")
        git(self.depot, "-c", "user.name=e", "-c", "user.email=e@e", "commit", "-qam", "x", "--allow-empty")
        git(self.depot, "add", ".")
        git(self.depot, "-c", "user.name=e", "-c", "user.email=e@e", "commit", "-qm", "porte")
        git(self.depot, "remote", "add", "origin", str(distant))
        git(self.depot, "push", "-q", "origin", "main")
        git(self.depot, "fetch", "-q", "origin")

    def tearDown(self):
        self.tmp.cleanup()

    def commit(self, chemin, texte):
        (self.depot / chemin).write_text(texte)
        git(self.depot, "add", ".")
        git(self.depot, "-c", "user.name=e", "-c", "user.email=e@e", "commit", "-qm", chemin)

    def test_propre_et_envoye_se_deploie(self):
        e, raison = v.pour_deployer(self.depot)
        self.assertIsNone(raison)
        self.assertEqual(e, v.empreinte("HEAD", self.depot))

    def test_un_dossier_modifie_non_commite_refuse_le_deploiement(self):
        for chemin in ("outils/porte/src/index.js", "outils/porte/wrangler.jsonc"):
            (self.depot / chemin).write_text("// changé\n")
            self.assertIn("non commités", v.pour_deployer(self.depot)[1], chemin)
            git(self.depot, "checkout", "--", chemin)

    def test_un_commit_absent_d_origin_main_refuse_le_deploiement(self):
        self.commit("outils/porte/src/index.js", "export default { a: 1 };\n")
        self.assertIn("origin/main", v.pour_deployer(self.depot)[1])

    def test_l_empreinte_suit_le_code_et_la_configuration_pas_les_epreuves(self):
        avant = v.empreinte("HEAD", self.depot)
        self.commit("outils/porte/test/a.test.js", "// une autre épreuve\n")
        self.assertEqual(v.empreinte("HEAD", self.depot), avant)
        self.commit("outils/porte/wrangler.jsonc", '{"limits": {}}\n')
        apres_config = v.empreinte("HEAD", self.depot)
        self.assertNotEqual(apres_config, avant)
        self.commit("outils/porte/src/index.js", "export default { b: 2 };\n")
        self.assertNotEqual(v.empreinte("HEAD", self.depot), apres_config)

    def test_la_publication_refuse_un_ecart_ou_une_porte_muette(self):
        e = v.empreinte("HEAD", self.depot)
        self.assertTrue(v.verdict(e, e)[0])
        self.assertFalse(v.verdict("0" * 40, e)[0])
        self.assertFalse(v.verdict("", e)[0])


if __name__ == "__main__":
    unittest.main()
