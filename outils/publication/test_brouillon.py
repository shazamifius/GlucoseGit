"""Les épreuves de `brouillon.py` : une étiquette perdue, un fichier manquant, et il n'est pas prêt."""
import unittest

from brouillon import manques, retouche

DEPOT = "un/depot"


def fichier(nom, state="uploaded"):
    return {"name": nom, "state": state}


def release(**change):
    r = {"draft": True, "tag_name": "v1.0.0", "assets": [fichier("g.exe"), fichier("latest.json")]}
    return {**r, **change}


def manifeste(version="1.0.0", etiquette="v1.0.0", nom="g.exe"):
    url = f"https://github.com/{DEPOT}/releases/download/{etiquette}/{nom}"
    return {"version": version, "platforms": {"windows-x86_64": {"url": url}}}


def dire(r, m):
    return manques(r, m, "1.0.0", DEPOT)


class Brouillon(unittest.TestCase):
    def test_entier_il_est_pret(self):
        self.assertEqual(dire(release(), manifeste()), [])

    def test_une_etiquette_perdue_se_dit(self):
        (dit,) = dire(release(tag_name="untagged-627a"), manifeste())
        self.assertIn("untagged-627a", dit)

    def test_deja_publie(self):
        self.assertEqual(len(dire(release(draft=False), manifeste())), 1)

    def test_un_fichier_en_route_ou_absent(self):
        en_route = release(assets=[fichier("g.exe", "starter"), fichier("latest.json")])
        self.assertEqual(len(dire(en_route, manifeste())), 1)
        self.assertEqual(len(dire(release(), manifeste(nom="autre.exe"))), 1)
        self.assertEqual(len(dire(release(), manifeste(etiquette="v0.9.0"))), 1)

    def test_le_manifeste(self):
        self.assertEqual(len(dire(release(), None)), 1)
        self.assertEqual(len(dire(release(), manifeste(version="0.9.0"))), 1)
        self.assertEqual(len(dire(release(), {"version": "1.0.0", "platforms": {}})), 1)

    def test_une_retouche_redit_toujours_l_etiquette(self):
        self.assertEqual(retouche("1.0.0", "texte"), {"tag_name": "v1.0.0", "body": "texte"})


if __name__ == "__main__":
    unittest.main()
