"""Les épreuves de `verifier_securite.py` : rouge, muet ou d'un autre contenu, rien ne se publie."""
import unittest

from verifier_securite import des_alertes, verdict

ICI, AVANT, AUTRE = "a" * 40, "b" * 40, "c" * 40
# AVANT porte les mêmes dépendances qu'ICI ; AUTRE, non.
CONTENU = {ICI: ["1"], AVANT: ["1"], AUTRE: ["2"]}


def fait(commit, conclusion, status="completed"):
    return {"head_sha": commit, "conclusion": conclusion, "status": status}


def dire(*executions):
    return verdict("securite.yml", list(executions), CONTENU.get, ICI)


def alerte(outil="CodeQL", state="open"):
    return {"state": state, "tool": {"name": outil}, "rule": {"id": "rust/x"}}


class Securite(unittest.TestCase):
    def test_vert_sur_le_meme_contenu(self):
        self.assertTrue(dire(fait(ICI, "success"))[0])
        self.assertTrue(dire(fait(AVANT, "success"))[0], "mêmes dépendances, autre commit")

    def test_rouge_refuse(self):
        ok, phrase = dire(fait(ICI, "failure"))
        self.assertFalse(ok)
        self.assertIn("rouge", phrase)

    def test_la_derniere_l_emporte(self):
        self.assertFalse(dire(fait(AVANT, "failure"), fait(ICI, "success"))[0], "une faille connue depuis")
        self.assertTrue(dire(fait(ICI, "success"), fait(AVANT, "failure"))[0], "corrigée depuis")

    def test_un_autre_contenu_ne_prouve_rien(self):
        ok, phrase = dire(fait(AUTRE, "success"))
        self.assertFalse(ok)
        self.assertIn("jamais", phrase)
        self.assertFalse(dire()[0])

    def test_en_cours_on_attend(self):
        ok, phrase = dire(fait(ICI, None, "in_progress"), fait(AVANT, "success"))
        self.assertFalse(ok)
        self.assertIn("attendre", phrase)

    def test_arretee_en_route_elle_ne_dit_rien(self):
        self.assertTrue(dire(fait(ICI, "cancelled"), fait(AVANT, "success"))[0])
        self.assertFalse(dire(fait(ICI, "cancelled"), fait(AVANT, "failure"))[0])

    def test_une_alerte_ouverte_de_codeql_refuse(self):
        ok, phrase = des_alertes([alerte()])
        self.assertFalse(ok)
        self.assertIn("rust/x", phrase)
        self.assertTrue(des_alertes([alerte("Scorecard"), alerte(state="dismissed")])[0])


if __name__ == "__main__":
    unittest.main()
