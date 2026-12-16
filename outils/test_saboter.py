"""🐞 150 : un saboteur interrompu rend le code tel qu'il l'a trouvé (fiche 385).

Le 16/12, la session qui jouait `saboter.py` s'est fermée au milieu d'un sabotage : le `finally` ne
s'est jamais joué, et le code saboté est resté dans le dépôt. Ici, le saboteur joue un vrai sabotage
dans un dossier jetable, on le tue au milieu, et le fichier doit revenir à l'identique.
Lancer : `python3 -m unittest -v test_saboter` dans `outils/`.
"""
import json
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import unittest

ICI = os.path.dirname(os.path.abspath(__file__))
INTACT = "fn garde() -> bool {\r\n    intact()\r\n}\n"

# La commande du sabotage : passe sur le code intact (le témoin) ; sur le code saboté, attend.
COMMANDE = (
    "import time\n"
    "if 'SABOTE' in open('garde.rs', encoding='utf-8').read(): time.sleep(120)\n"
    "print('test result: ok. 1 passed;')\n"
)


def attendre(condition, secondes=20):
    fin = time.monotonic() + secondes
    while time.monotonic() < fin:
        if condition():
            return True
        time.sleep(0.05)
    return False


class SaboteurInterrompu(unittest.TestCase):
    def setUp(self):
        self.racine = tempfile.mkdtemp()
        os.mkdir(os.path.join(self.racine, "outils"))
        shutil.copy(os.path.join(ICI, "saboter.py"), os.path.join(self.racine, "outils"))
        self.garde = os.path.join(self.racine, "garde.rs")
        with open(self.garde, "w", encoding="utf-8", newline="") as f:
            f.write(INTACT)
        self.sabotages = os.path.join(self.racine, "s.json")
        with open(self.sabotages, "w", encoding="utf-8") as f:
            json.dump([{"nom": "la garde ne garde rien", "fichier": "garde.rs", "avant": "intact()",
                        "apres": "SABOTE", "cmd": [sys.executable, "-c", COMMANDE]}], f)
        self.journal = os.path.join(self.racine, "target", "sabotage-en-cours.json")

    def tearDown(self):
        shutil.rmtree(self.racine, ignore_errors=True)

    def lire(self):
        with open(self.garde, encoding="utf-8", newline="") as f:
            return f.read()

    def saboteur(self):
        """Le saboteur, dans son propre groupe de processus : une session qui se ferme abat le groupe."""
        return subprocess.Popen([sys.executable, "-I", os.path.join(self.racine, "outils", "saboter.py"),
                                 self.sabotages], cwd=self.racine, stdout=subprocess.DEVNULL,
                                stderr=subprocess.DEVNULL, start_new_session=True)

    def tuer_au_milieu(self, sig):
        p = self.saboteur()
        self.assertTrue(attendre(lambda: "SABOTE" in self.lire()), "le sabotage ne s'est pas écrit")
        os.killpg(p.pid, sig)
        p.wait()
        self.assertTrue(attendre(lambda: self.lire() == INTACT), f"le code est resté : {self.lire()!r}")
        self.assertTrue(attendre(lambda: not os.path.exists(self.journal)), "le journal est resté")

    def test_bug_150_tue_net_sigkill_le_code_revient(self):
        self.tuer_au_milieu(signal.SIGKILL)

    def test_bug_150_tue_poliment_sigterm_le_code_revient(self):
        self.tuer_au_milieu(signal.SIGTERM)

    def test_bug_150_le_saboteur_suivant_remet_ce_qu_un_mort_a_laisse(self):
        """Le gardien abattu lui aussi : le journal reste, et le saboteur suivant remet d'abord."""
        os.makedirs(os.path.dirname(self.journal))
        with open(self.journal, "w", encoding="utf-8") as f:
            json.dump({self.garde: INTACT}, f)
        with open(self.garde, "w", encoding="utf-8", newline="") as f:
            f.write(INTACT.replace("intact()", "SABOTE"))
        r = subprocess.run([sys.executable, "-I", os.path.join(self.racine, "outils", "saboter.py"),
                            "--temoins", self.sabotages], cwd=self.racine, capture_output=True,
                           text=True, timeout=60)
        self.assertIn("REMIS", r.stdout)
        self.assertIn("TÉMOIN QUI TIENT", r.stdout)
        self.assertEqual(self.lire(), INTACT)
        self.assertFalse(os.path.exists(self.journal))

    def test_bug_150_une_fin_normale_ne_laisse_rien(self):
        with open(self.sabotages, encoding="utf-8") as f:
            s = json.load(f)
        s[0]["cmd"] = [sys.executable, "-c", COMMANDE.replace("time.sleep(120)", "print('test x ... FAILED'); raise SystemExit(1)")]
        with open(self.sabotages, "w", encoding="utf-8") as f:
            json.dump(s, f)
        r = subprocess.run([sys.executable, "-I", os.path.join(self.racine, "outils", "saboter.py"),
                            self.sabotages], cwd=self.racine, capture_output=True, text=True, timeout=60)
        self.assertIn("TOMBE : x", r.stdout)
        self.assertEqual(self.lire(), INTACT)
        self.assertFalse(os.path.exists(self.journal))


if __name__ == "__main__":
    unittest.main()
