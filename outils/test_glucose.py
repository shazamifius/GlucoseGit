"""La commande `glucose` : elle trouve ses bibliothèques, et ne laisse rien derrière elle.

Usage : python3 -m unittest test_glucose     (dans outils/)

Un faux `nix` se comporte comme le vrai : chaque `nix develop` laisse deux dossiers dans TMPDIR. Un faux programme redit la liste
des bibliothèques qu'il reçoit.
"""
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

DEPOT = Path(__file__).resolve().parents[1]
LISTE = "/nix/store/aaa-wayland/lib:/nix/store/bbb-vulkan/lib"
NIX = """#!/usr/bin/env bash
mktemp -d "$TMPDIR/nix-shell.XXXXXX" >/dev/null; mktemp -d "$TMPDIR/nix-develop-XXXXXX" >/dev/null
echo demandee-a-nix
"""


class LaCommande(unittest.TestCase):
    def setUp(self):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        d = Path(d.name)
        self.tmp, self.profil = d / "tmp", d / ".local/share/glucose-depot/environnement"
        for dossier in (self.tmp, d / "bin", d / "Projets", self.profil.parent):
            dossier.mkdir(parents=True)
        (d / "Projets/GlucoseGit").symlink_to(DEPOT)
        self.programme(d / "bin/nix", NIX)
        self.programme(d / "faux", '#!/usr/bin/env bash\necho "$LD_LIBRARY_PATH"\n')
        self.env = {"HOME": str(d), "TMPDIR": str(self.tmp), "PATH": f"{d}/bin:{os.environ['PATH']}",
                    "GLUCOSE_EXE": str(d / "faux")}

    @staticmethod
    def programme(chemin, texte):
        chemin.write_text(texte)
        chemin.chmod(0o755)

    def glucose(self):
        r = subprocess.run(["bash", str(DEPOT / "outils/glucose.sh"), "lire"], env=self.env, capture_output=True, text=True)
        self.assertEqual((r.returncode, r.stderr), (0, ""))
        return r.stdout.strip()

    def test_cent_commandes_ne_laissent_aucun_dossier(self):
        self.profil.write_text('{\n"variables": {\n    "LD_LIBRARY_PATH": {"type": "exported", "value": "' + LISTE + '"},\n'
                               '    "TMPDIR": {"type": "exported", "value": "/build"}\n}}\n')
        for _ in range(100):
            self.assertEqual(self.glucose(), LISTE)
        self.assertEqual(sorted(p.name for p in self.tmp.iterdir()), [])

    def test_un_profil_ecrit_autrement_se_demande_a_nix(self):
        self.profil.write_text('{"une": "autre forme"}\n')
        self.assertEqual(self.glucose(), "demandee-a-nix")

    def test_le_vrai_profil_de_ce_poste_se_lit_sans_nix(self):
        vrai = Path.home() / ".local/share/glucose-depot/environnement"
        if not vrai.exists():
            self.skipTest("pas de profil Nix ici")
        env = {**self.env, "HOME": str(Path.home())}
        r = subprocess.run(["bash", str(DEPOT / "outils/bibliotheques.sh"), str(vrai)], env=env, capture_output=True, text=True)
        self.assertIn("/nix/store/", r.stdout)
        self.assertNotIn("demandee-a-nix", r.stdout)


if __name__ == "__main__":
    unittest.main()
