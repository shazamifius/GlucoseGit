"""Les épreuves de `verifier_securite.py` : rouge, muet ou d'un autre contenu, rien ne se publie."""
import unittest

from verifier_securite import branches, des_alertes, ensemble, verdict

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

    def test_main_se_lit_toujours_et_la_branche_publiee_aussi(self):
        self.assertEqual(branches("main"), ["main"])
        self.assertEqual(branches(None), ["main"])
        self.assertEqual(branches("secours"), ["main", "secours"])

    def test_la_derniere_des_deux_branches_l_emporte(self):
        def a(heure, conclusion, event="workflow_dispatch"):
            return {**fait(ICI, conclusion), "created_at": f"2026-12-23T{heure}:00:00Z", "event": event}
        main, secours = [a("09", "success"), a("03", "success")], [a("05", "failure")]
        self.assertTrue(dire(*ensemble([main, secours]))[0])
        self.assertTrue(dire(*ensemble([secours, main]))[0])
        self.assertFalse(dire(*ensemble([main[1:], secours]))[0], "rouge depuis, sur la branche")
        self.assertFalse(dire(*ensemble([[a("09", "success", "pull_request")]]))[0], "le code d'une demande de fusion")


if __name__ == "__main__":
    unittest.main()
