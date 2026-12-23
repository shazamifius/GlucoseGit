"""Nix ne reçoit qu'une version plus neuve, avec l'empreinte du fichier publié (fiche 530)."""
import json
import tempfile
import unittest
from pathlib import Path

import nix


class LeProgrammePublie(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.ou, self.deb = (Path(self.tmp.name) / n for n in ("publie.json", "glucose.deb"))
        self.deb.write_bytes(b"abc")

    def tearDown(self):
        self.tmp.cleanup()

    def test_l_empreinte_est_celle_du_fichier_comme_nix_l_ecrit(self):
        self.assertTrue(nix.nommer("2.0.4-beta.27", self.deb, self.ou))
        # Le SHA-256 de « abc », tel que `nix hash` le rend.
        attendu = {"version": "2.0.4-beta.27", "hash": "sha256-ungWv48Bz+pBQUDeXa4iI7ADYaOWF3qctBD/YfIAFa0="}
        self.assertEqual(json.loads(self.ou.read_text()), attendu)
        self.assertFalse(nix.nommer("2.0.4-beta.27", self.deb, self.ou), "une seconde fois, rien ne change")

    def test_une_version_plus_ancienne_ne_fait_reculer_personne(self):
        nix.nommer("2.0.4-beta.10", self.deb, self.ou)
        for ancienne in ("2.0.4-beta.9", "2.0.3"):
            with self.assertRaises(SystemExit):
                nix.nommer(ancienne, self.deb, self.ou)
        for neuve in ("2.0.4-beta.11", "2.0.4", "2.0.5-beta.1"):
            self.assertTrue(nix.nommer(neuve, self.deb, self.ou), neuve)

    def test_un_nom_qui_n_est_pas_une_version_n_ecrit_rien(self):
        for faux in ("v2.0.4", "2.0.4-dev", '2.0.4"; rm'):
            with self.assertRaises(SystemExit):
                nix.nommer(faux, self.deb, self.ou)
        self.assertFalse(self.ou.exists())

    def test_nix_et_les_notes_nomment_la_meme_version(self):
        publie = json.loads(nix.ICI.read_text(encoding="utf-8"))
        self.assertRegex(publie["hash"], r"^sha256-[A-Za-z0-9+/]{43}=$")
        notes = nix.NOTES.read_text(encoding="utf-8")
        self.assertEqual(publie["version"], nix.nommee(notes), "python3 -I outils/publication/nix.py les accorde")

    def test_dater_ne_change_que_la_version(self):
        avant = "**Glucose {version}**\n\n**Ce qui change depuis la 2.0.4-beta.26** — depuis la 2.0.4-beta.26, tout."
        apres = nix.dater(avant, "2.0.4-beta.27")
        self.assertEqual(nix.nommee(apres), "2.0.4-beta.27")
        self.assertEqual(apres, avant.replace("beta.26**", "beta.27**"))
        with self.assertRaises(SystemExit):
            nix.dater("des notes sans cette ligne", "2.0.4-beta.27")

    def test_la_cle_se_lit_dans_glucose(self):
        source = (nix.RACINE / "crates/glucose-desktop/src/mise_a_jour.rs").read_text(encoding="utf-8")
        self.assertRegex(nix.cle_publique(source), r"^RW[A-Za-z0-9+/=]{54}$")


if __name__ == "__main__":
    unittest.main()
