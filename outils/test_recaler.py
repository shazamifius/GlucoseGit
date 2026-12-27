"""🐞 199 : le recalage des sabotages ne crie pas au loup (fiche 433).

Le 21/12, `recaler_sabotages.py` disait « fichier disparu » pour un manifeste Android, un workflow, un
crochet sans suffixe : il ne lisait que `crates/` et `outils/`, et certains suffixes. Un outil de garde
qui crie au loup apprend à ignorer ses alertes. Ici, dans un dépôt jetable : un fichier présent hors
de `crates/`, sans suffixe connu, n'est pas dit disparu ; un fichier vraiment retiré l'est encore.
Lancer : `python3 -m unittest -v test_recaler` dans `outils/`.
"""
import json
import os
import shutil
import subprocess
import tempfile
import unittest

ICI = os.path.dirname(os.path.abspath(__file__))


def ecrire(racine, chemin, texte):
    chemin = os.path.join(racine, chemin)
    os.makedirs(os.path.dirname(chemin), exist_ok=True)
    with open(chemin, "w", encoding="utf-8") as h:
        h.write(texte)


def git(racine, *args):
    subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", *args], cwd=racine,
                   check=True, capture_output=True)


class RecalageSansFausseAlerte(unittest.TestCase):
    def setUp(self):
        self.racine = tempfile.mkdtemp()
        ecrire(self.racine, "outils/recaler_sabotages.py",
               open(os.path.join(ICI, "recaler_sabotages.py"), encoding="utf-8").read())
        ecrire(self.racine, "Cargo.toml", "[workspace]\n")
        ecrire(self.racine, "android/app/AndroidManifest.xml", "<application exported=\"false\"/>\n")
        ecrire(self.racine, "outils/git/commit-msg", "if len(sujet) > 72:\n")
        ecrire(self.racine, "outils/retire.sh", "garde_retiree\n")
        git(self.racine, "init", "-q")
        git(self.racine, "add", "-A")
        git(self.racine, "commit", "-q", "-m", "un")
        git(self.racine, "rm", "-q", "outils/retire.sh")
        git(self.racine, "commit", "-q", "-m", "deux")

    def tearDown(self):
        shutil.rmtree(self.racine, ignore_errors=True)

    def recaler(self, fichier, avant):
        ecrire(self.racine, "outils/sabotages/s.json", json.dumps(
            [{"nom": "s", "fichier": fichier, "avant": avant, "apres": "", "cmd": ["true"]}]))
        sortie = subprocess.run(["python3", "-I", "outils/recaler_sabotages.py"], cwd=self.racine,
                                capture_output=True, text=True, check=True).stdout
        return sortie

    def test_un_sabotage_neuf_qui_cite_le_passage_ne_l_accueille_pas(self):
        """Le 27/12 : un passage récrit, et le sabotage qui en cite l'ancien texte, dans le même commit."""
        ecrire(self.racine, "code.rs", "si_ici(tableau, moi)\n")
        git(self.racine, "add", "code.rs")
        git(self.racine, "commit", "-q", "-m", "trois")
        ecrire(self.racine, "code.rs", "reste(tableau)\n")
        ecrire(self.racine, "outils/sabotages/neuf.json", json.dumps(
            [{"nom": "n", "fichier": "code.rs", "avant": "reste(tableau)", "apres": "si_ici(tableau, moi)", "cmd": ["true"]}]))
        git(self.racine, "add", "-A")
        git(self.racine, "commit", "-q", "-m", "quatre")
        sortie = self.recaler("code.rs", "si_ici(tableau, moi)")
        self.assertIn("0 recalée(s), 1 à la main", sortie, sortie)

    def test_un_fichier_present_hors_de_crates_n_est_pas_disparu(self):
        for fichier, avant in [("android/app/AndroidManifest.xml", "exported=\"false\""),
                               ("outils/git/commit-msg", "if len(sujet) > 72:")]:
            sortie = self.recaler(fichier, avant)
            self.assertIn("0 recalée(s), 0 à la main", sortie, f"{fichier} : {sortie}")

    def test_un_fichier_retire_est_dit_disparu(self):
        sortie = self.recaler("outils/retire.sh", "garde_retiree")
        self.assertIn("fichier disparu", sortie)
        self.assertIn("1 à la main", sortie)


if __name__ == "__main__":
    unittest.main()
