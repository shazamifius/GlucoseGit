"""Le filtre de la sortie des compilations : `python3 -I outils/relais/test_filtrer_sortie.py`."""
import io
import json
import subprocess
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import filtrer_sortie as f  # noqa: E402

SUITE = """evaluation warning: The xorg package set has been deprecated
   Compiling glucose-desktop v2.0.4-dev (/x)
    Finished `test` profile [optimized + debuginfo] target(s) in 31.79s
     Running unittests src/lib.rs (target/debug/deps/glucose_desktop-1)

running 3 tests
test a ... ok
test b ... FAILED
test c ... ignored, lent

failures:

---- b stdout ----
thread 'b' panicked at src/b.rs:3:5:
le passé ne revient pas

failures:
    b

test result: FAILED. 1 passed; 1 failed; 1 ignored; 0 measured; 0 filtered out
[Glucose] pas relié
[Glucose] pas relié
[Glucose] pas relié
"""


class Filtre(unittest.TestCase):
    def test_garde_ce_qui_echoue_retire_ce_qui_passe(self):
        sortie = list(f.filtrer(io.StringIO(SUITE)))
        texte = "\n".join(sortie)
        for garde in ("test b ... FAILED", "le passé ne revient pas", "---- b stdout ----",
                      "test result: FAILED.", "Finished `test`"):
            self.assertIn(garde, texte)
        for retire in ("evaluation warning", "Compiling", "test a ... ok", "test c ... ignored",
                       "running 3 tests"):
            self.assertNotIn(retire, texte)
        self.assertEqual(sortie[-1].split(" (")[0], "[filtre] épreuves : 1 passées, 1 échouées, 1 ignorées")

    def test_une_ligne_repetee_passe_une_fois(self):
        sortie = list(f.filtrer(io.StringIO(SUITE)))
        self.assertEqual(sortie.count("[Glucose] pas relié"), 1)
        self.assertIn("[filtre] (la ligne d'avant, encore 2 fois)", sortie)

    def test_le_code_de_sortie_reste_celui_de_la_commande(self):
        commande = 'echo "test a ... ok"; echo "test b ... FAILED"; exit 3  # cargo test'
        r = subprocess.run(["bash", "-c", f.entourer(commande)], capture_output=True, text=True)
        self.assertEqual(r.returncode, 3)
        self.assertEqual(r.stdout.splitlines()[0], "test b ... FAILED")
        self.assertNotIn("test a ... ok", r.stdout)

    def test_seules_les_commandes_de_cargo_s_entourent(self):
        self.assertIsNone(f.entourer("git status"))
        self.assertIsNone(f.entourer("SORTIE_BRUTE=1 cargo test"))
        self.assertIsNotNone(f.entourer("bash outils/borne.sh nix develop -c cargo clippy --workspace"))
        self.assertIsNotNone(f.entourer("python3 outils/saboter.py a.json"))
        self.assertIsNone(f.entourer(f.entourer("cargo test")))

    def crochet(self, entree):
        r = subprocess.run([sys.executable, "-I", str(f.FILTRE), "crochet"], input=json.dumps(entree),
                           capture_output=True, text=True)
        return json.loads(r.stdout) if r.stdout.strip() else None

    def test_le_crochet_reecrit_la_commande_dans_le_depot_seulement(self):
        entree = {"tool_name": "Bash", "cwd": str(f.DEPOT),
                  "tool_input": {"command": "cargo test", "description": "x"}}
        neuve = self.crochet(entree)["hookSpecificOutput"]["updatedInput"]
        self.assertEqual(neuve["command"], f.entourer("cargo test"))
        self.assertEqual(neuve["description"], "x")
        self.assertIsNone(self.crochet(dict(entree, cwd="/")))
        self.assertIsNone(self.crochet(dict(entree, tool_name="Read")))


if __name__ == "__main__":
    unittest.main()
