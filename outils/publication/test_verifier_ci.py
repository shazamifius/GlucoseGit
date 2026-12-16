"""La publication exige une CI verte sur le commit même (fiche 363)."""
import unittest

from verifier_ci import verdict

SHA = "a" * 40
AUTRE = "b" * 40


def execution(sha, status="completed", conclusion="success"):
    return {"head_sha": sha, "status": status, "conclusion": conclusion}


class LaCiVerteSurLeCommit(unittest.TestCase):
    def test_une_verte_sur_ce_commit_passe(self):
        self.assertTrue(verdict([execution(SHA, conclusion="failure"), execution(SHA)], SHA)[0])

    def test_aucune_ci_refuse(self):
        ok, phrase = verdict([], SHA)
        self.assertFalse(ok)
        self.assertIn("aucune CI", phrase)

    def test_une_verte_sur_un_autre_commit_ne_prouve_rien(self):
        self.assertFalse(verdict([execution(AUTRE)], SHA)[0])

    def test_rouge_ou_en_cours_refuse(self):
        for e in (execution(SHA, conclusion="failure"), execution(SHA, status="in_progress", conclusion=None),
                  execution(SHA, conclusion="cancelled")):
            self.assertFalse(verdict([e], SHA)[0], e)


if __name__ == "__main__":
    unittest.main()
