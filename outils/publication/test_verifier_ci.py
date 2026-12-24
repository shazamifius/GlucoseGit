"""La publication exige une CI verte sur le commit même."""
import pathlib
import tempfile
import unittest

from verifier_ci import RARE, excuse, livre, meme_livraison, sans_machine, verdict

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



def tache(nom, conclusion="success", essai=1, machine=7, status="completed"):
    return {"name": nom, "status": status, "conclusion": conclusion, "run_attempt": essai, "runner_id": machine,
            "runner_name": "GitHub" if machine else "", "steps": [{}] if machine else []}


JAMAIS = tache(RARE, "cancelled", machine=0)


class GitHubSansMachine(unittest.TestCase):
    """L'exception : une seule tâche, jamais servie, et rien de livré qui ait changé."""

    def setUp(self):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        self.racine = pathlib.Path(d.name)
        for chemin, texte in {
            "crates/a/src/clavier.rs": "fn f() {}\n\n#[cfg(test)]\nmod tests;\n",
            "crates/a/src/livre.rs": "mod tests;\n",
            "crates/a/src/lib.rs": "mod clavier;\n#[cfg(test)]\nmod tests;\n",
        }.items():
            (self.racine / chemin).parent.mkdir(parents=True, exist_ok=True)
            (self.racine / chemin).write_text(texte, encoding="utf-8")

    def test_jamais_servie_et_le_reste_vert(self):
        self.assertTrue(sans_machine([tache("Linux"), JAMAIS])[0])
        deux = [tache("Linux", "failure"), JAMAIS, tache("Linux", essai=2), tache(RARE, "cancelled", 2, 0)]
        self.assertTrue(sans_machine(deux)[0], "Linux rejoué est vert")

    def test_tombee_apres_avoir_demarre_elle_bloque(self):
        self.assertFalse(sans_machine([tache("Linux"), tache(RARE, "failure")])[0])
        self.assertFalse(sans_machine([tache("Linux"), tache(RARE, "cancelled")])[0], "arrêtée en route")
        deux = [tache("Linux"), tache(RARE, "failure"), tache("Linux", essai=2), tache(RARE, "cancelled", 2, 0)]
        self.assertFalse(sans_machine(deux)[0], "tombée au premier essai, sans machine au second")

    def test_une_autre_tache_bloque(self):
        for autre in (tache("Linux", "failure"), tache("Mac Intel", "cancelled", machine=0), tache("Linux", None, status="queued")):
            self.assertFalse(sans_machine([autre, JAMAIS])[0], autre)

    def test_absente_ou_en_attente_elle_bloque(self):
        self.assertFalse(sans_machine([])[0])
        self.assertFalse(sans_machine([tache("Linux")])[0])
        ok, phrase = sans_machine([tache("Linux"), tache(RARE, None, machine=0, status="queued")])
        self.assertFalse(ok)
        self.assertIn("attend encore", phrase)

    def test_ce_qui_se_livre(self):
        for sans_effet in ("outils/sabotages/x.json", "outils/publication/notes.md", "outils/publication/verifier_ci.py",
                           "DEFAUTS-CONNUS.md",
                           "crates/a/src/clavier/tests.rs", "crates/a/src/clavier/tests/longs.rs", "crates/a/src/tests.rs",
                           "crates/a/tests/suite.rs"):
            self.assertFalse(livre(sans_effet, self.racine), sans_effet)
        for livree in ("crates/a/src/clavier.rs", "crates/a/src/livre/tests.rs", "crates/a/src/inconnu/tests.rs", "Cargo.toml",
                       "Cargo.lock", "crates/a/Cargo.toml", "crates/a/build.rs", ".github/workflows/publier.yml",
                       "outils/publication/manifeste.py", "android/app/build.gradle", "crates/a/src/clavier/tests/police.ttf"):
            self.assertTrue(livre(livree, self.racine), livree)

    def comparer(self, *chemins, status="ahead", **autres):
        return meme_livraison({"status": status, "files": [{"filename": c, **autres} for c in chemins]}, self.racine)[0]

    def test_une_livraison_differente_bloque(self):
        notes = "outils/publication/notes.md"
        self.assertTrue(self.comparer(notes, "crates/a/src/clavier/tests/longs.rs"))
        self.assertFalse(self.comparer(notes, "crates/a/src/clavier.rs"))
        self.assertFalse(self.comparer(notes, previous_filename="Cargo.lock"), "un fichier livré qui change de nom")
        self.assertFalse(self.comparer(notes, status="diverged"))
        self.assertFalse(self.comparer(*[f"outils/sabotages/{i}.json" for i in range(300)]))

    def test_l_exception_entiere(self):
        def dire(taches, avant, fichier, total=2):
            reponses = {"head_sha=": {"workflow_runs": [{"id": 2}]}, "runs/2/jobs": {"jobs": taches, "total_count": total},
                        "status=success": {"workflow_runs": [{"id": 1, "head_sha": AUTRE}]}, "runs/1/jobs": {"jobs": avant},
                        "compare/": {"status": "ahead", "files": [{"filename": fichier}]}}
            return excuse(SHA, lambda c: next(v for k, v in reponses.items() if k in c), self.racine)
        ici, vertes, notes = [tache("Linux"), JAMAIS], [tache("Linux"), tache(RARE)], "outils/publication/notes.md"
        ok, phrase = dire(ici, vertes, notes)
        self.assertTrue(ok, phrase)
        self.assertIn(AUTRE[:8], phrase)
        self.assertFalse(dire([tache("Linux", "failure"), JAMAIS], vertes, notes)[0])
        self.assertFalse(dire(ici, [tache("Linux"), JAMAIS], notes)[0], "elle n'est pas verte avant non plus")
        self.assertFalse(dire(ici, vertes, "Cargo.lock")[0])
        self.assertFalse(dire(ici, vertes, notes, total=101)[0], "un essai qu'on ne voit pas")


if __name__ == "__main__":
    unittest.main()
