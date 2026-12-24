"""Les défauts connus ne s'écrivent qu'à un endroit : la page publique, d'où les notes de version les tirent."""
import re
import unittest

import notes as n

TEMOIN = f"""# Défauts connus

## {n.GRAVE}

- **Un grave.** Quand ceci,
  arrive cela.
  *En attendant* : faites ceci.

## Ce qui gêne

- **Un bénin.** Il gêne. *En attendant* : rien.

---

- une ligne d'après la fin
"""
MODELE = "**Glucose {version}**\n\n{defauts}\n"


class LesDefautsConnus(unittest.TestCase):
    def setUp(self):
        self.notes = n.NOTES.read_text(encoding="utf-8")
        self.page = n.PAGE.read_text(encoding="utf-8")

    def test_les_notes_viennent_de_la_page(self):
        self.assertIsNone(n.probleme(self.notes, self.page))
        publie = n.composer(self.notes, self.page, "9.9.9-beta.1")
        graves = n.defauts(self.page)[n.GRAVE]
        self.assertEqual(re.findall(r"(?m)^\* (.+)$", publie.split("**Encore connu**")[1]), graves)
        self.assertIn("/blob/v9.9.9-beta.1/DEFAUTS-CONNUS.md", publie)
        self.assertNotRegex(publie, r"\{[a-z]+\}", "une place est restée vide")

    def test_un_defaut_de_plus_dans_la_page_est_dans_les_notes(self):
        publie = n.composer(MODELE, TEMOIN, "1.0.0")
        self.assertIn("\n* Un grave.\n", publie)
        self.assertNotIn("Un bénin", publie)
        self.assertIn("1 autres points", publie)
        plus = TEMOIN.replace("## Ce qui gêne", "- **Un neuf.** Là. *En attendant* : attendez.\n\n## Ce qui gêne")
        self.assertIn("\n* Un grave.\n* Un neuf.\n", n.composer(MODELE, plus, "1.0.0"))

    def test_une_seconde_liste_est_refusee(self):
        for faux in ("sans place", MODELE + "{defauts}", MODELE + "* Réparé. Encore connu : le reste.\n"):
            self.assertIsNotNone(n.probleme(faux, TEMOIN), faux)
            with self.assertRaises(ValueError):
                n.composer(faux, TEMOIN, "1.0.0")

    def test_un_defaut_dit_quoi_faire_et_le_grave_passe_devant(self):
        muet = TEMOIN.replace("*En attendant* : faites ceci.", "")
        sans_titre = TEMOIN.replace("- **Un grave.**", "- Un grave.")
        apres = TEMOIN.replace(f"## {n.GRAVE}", "## Autre chose\n\n" f"## {n.GRAVE}")
        for faux in (muet, sans_titre, apres, "# Rien\n"):
            self.assertIn("DEFAUTS-CONNUS.md", n.probleme(MODELE, faux) or "", faux)

    def test_la_publication_passe_par_la_page(self):
        flux = (n.RACINE / ".github/workflows/publier.yml").read_text(encoding="utf-8")
        self.assertEqual(flux.count('python outils/publication/notes.py "$VERSION" "$RUNNER_TEMP/notes.md"'), 1)
        self.assertEqual(flux.count('--notes-file "$RUNNER_TEMP/notes.md"'), 1)
        self.assertNotRegex(flux, r"notes\.md\s*>", "les notes brutes ne se publient pas")

    def test_la_page_est_publique_et_se_trouve(self):
        self.assertNotRegex(self.page, r"(?i)\bfiches?\b|🐞|docs/|\btext-[a-z0-9]{4}-")
        for ou in ("README.md", "INSTITUTION.md"):
            self.assertIn("](DEFAUTS-CONNUS.md)", (n.RACINE / ou).read_text(encoding="utf-8"), ou)


if __name__ == "__main__":
    unittest.main()
