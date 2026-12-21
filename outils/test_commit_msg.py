"""Le sujet d'un commit tient en une ligne courte (MÉTHODE § 5, fiche 431) : le crochet `commit-msg`
refuse un sujet de plus de 72 caractères, et laisse passer un sujet court suivi d'un long corps.
Lancer : `python3 -m unittest -v test_commit_msg` dans `outils/`."""
import os
import subprocess
import tempfile
import unittest

CROCHET = os.path.join(os.path.dirname(os.path.abspath(__file__)), "git", "commit-msg")


class Sujet(unittest.TestCase):
    def juger(self, message):
        with tempfile.NamedTemporaryFile("w", suffix=".txt", delete=False, encoding="utf-8") as f:
            f.write(message)
        self.addCleanup(os.unlink, f.name)
        return subprocess.run(["bash", CROCHET, f.name], capture_output=True, text=True)

    def test_un_sujet_court_et_un_long_corps_passent(self):
        corps = "Les chiffres, les épreuves, les sabotages. " * 40
        self.assertEqual(self.juger(f"🐞 197 : le gel du resserrement (fiche 429)\n\n{corps}\n").returncode, 0)

    def test_un_sujet_d_un_paragraphe_est_refuse(self):
        fait = self.juger("é" * 73 + "\n")
        self.assertNotEqual(fait.returncode, 0)
        self.assertIn("73 caractères", fait.stderr)

    def test_soixante_douze_caracteres_accentues_passent(self):
        """Des caractères, pas des octets : « é » en vaut un."""
        self.assertEqual(self.juger("é" * 72 + "\n").returncode, 0)

    def test_les_commentaires_de_git_ne_comptent_pas(self):
        self.assertEqual(self.juger("# " + "x" * 100 + "\nUn sujet court\n").returncode, 0)


if __name__ == "__main__":
    unittest.main()
