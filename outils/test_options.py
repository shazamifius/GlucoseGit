"""**Un outil qui agit ne fait rien qu'il ne comprend pas** (🐞 211, fiche 445) : une option inconnue ou
`--help` ⇒ rien ne bouge. Chacun est lancé sur une copie, et tout programme qu'il appellerait (git, node,
npx, nix) est un faux qui laisse sa trace : même sabotée, une épreuve ne déploie ni n'installe rien.
Lancer : `python3 -m unittest test_options` dans `outils`."""
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

OUTILS = Path(__file__).resolve().parent
WORKFLOW = "    steps:\n      - uses: acteur/depot@v4\n"
SABOTAGE = '[{"nom": "x", "fichier": "rien.rs", "avant": "a", "apres": "b", "cmd": []}]'
FAUX = """#!/bin/sh
echo "$0 $*" >> "$TRACE"
case "$1" in ls-remote) printf '%040d\\trefs/tags/v4\\n' 1 ;; esac
"""


class RienNeBouge(unittest.TestCase):
    def setUp(self):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        self.racine, self.faux = Path(d.name) / "depot", Path(d.name) / "faux"
        self.trace = Path(d.name) / "trace"
        self.faux.mkdir()
        for nom in ("git", "node", "npx", "nix"):
            (self.faux / nom).write_text(FAUX)
            (self.faux / nom).chmod(0o755)
        for nom in ("porte/deployer.sh", "mettre_a_jour.sh", "epingler_actions.py", "recaler_sabotages.py"):
            (self.racine / "outils" / nom).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(OUTILS / nom, self.racine / "outils" / nom)
        (self.racine / ".github/workflows").mkdir(parents=True)
        (self.racine / ".github/workflows/ci.yml").write_text(WORKFLOW)
        (self.racine / ".cache").mkdir()  # le journal de mettre_a_jour.sh
        (self.racine / "outils/sabotages").mkdir()
        (self.racine / "outils/sabotages/x.json").write_text(SABOTAGE)

    def lancer(self, outil, *mots):
        chemin = str(self.racine / "outils" / outil)
        programme = [sys.executable, "-I", chemin] if outil.endswith(".py") else ["bash", chemin]
        env = {**os.environ, "PATH": f"{self.faux}:{os.environ['PATH']}", "TRACE": str(self.trace),
               "HOME": str(self.racine)}
        return subprocess.run([*programme, *mots], capture_output=True, text=True, env=env, timeout=60,
                              cwd=self.racine)

    def fichiers(self):
        return {p: p.read_bytes() for p in self.racine.rglob("*") if p.is_file()}

    def test_211_une_option_inconnue_ne_fait_rien(self):
        for outil in ("porte/deployer.sh", "mettre_a_jour.sh", "epingler_actions.py", "recaler_sabotages.py"):
            for mots, code in ((["--essai"], 2), (["--essai", "x"], 2), (["--help"], 0), (["-h"], 0)):
                with self.subTest(outil=outil, mots=mots):
                    avant = self.fichiers()
                    r = self.lancer(outil, *mots)
                    self.assertEqual(r.returncode, code, r.stdout + r.stderr)
                    self.assertTrue((r.stdout + r.stderr).strip(), "il dit pourquoi, ou son aide")
                    self.assertFalse(self.trace.exists(), "aucun programme n'est appelé")
                    self.assertEqual(self.fichiers(), avant, "aucun fichier n'est écrit")

    def test_211_les_faux_voient_bien_un_outil_qui_agit(self):
        """Le témoin : sans option, les mêmes outils agissent, et la trace le dit."""
        for outil in ("porte/deployer.sh", "mettre_a_jour.sh", "epingler_actions.py"):
            with self.subTest(outil=outil):
                self.trace.unlink(missing_ok=True)
                self.lancer(outil)
                self.assertTrue(self.trace.exists())
        self.assertNotIn("depot@v4", (self.racine / ".github/workflows/ci.yml").read_text())


if __name__ == "__main__":
    unittest.main()
