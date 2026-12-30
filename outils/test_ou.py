"""`ou.py` (fiche 648) : le bon endroit d'abord, qui l'appelle, ce qu'il appelle, et une réponse qui reste courte.
Lancer : `python3 -m unittest -v test_ou` dans `outils/`.
"""
import os
import tempfile
import unittest

import ou

PORTE = '''//! La porte du jardin.

/// **Ouvre le portail** au jardinier, s'il a sa clé.
pub fn ouvrir_le_portail(cle: u8) -> bool {
    verifier_la_cle(cle) && lire(cle)
}

/// Un accès d'épreuve.
#[cfg(test)]
mod tests {
    fn ouvrir_le_portail_en_epreuve() {}
}
'''
CLE = '''//! Les clés.

/// Cette clé vaut-elle encore ?
pub fn verifier_la_cle(cle: u8) -> bool {
    lire(cle)
}

fn lire(_: u8) -> bool {
    true
}
'''
MAISON = '''//! La maison.

fn lire(_: u8) {}

/// Rentre chez soi.
pub fn rentrer() {
    crate::porte::ouvrir_le_portail(3);
}
'''


class Ou(unittest.TestCase):
    def setUp(self):
        self.d = tempfile.TemporaryDirectory()
        self.addCleanup(self.d.cleanup)
        for nom, texte in (("porte.rs", PORTE), ("cle.rs", CLE), ("maison.rs", MAISON), ("porte_tests.rs", PORTE)):
            chemin = os.path.join(self.d.name, "crates/jardin/src", nom)
            os.makedirs(os.path.dirname(chemin), exist_ok=True)
            with open(chemin, "w", encoding="utf-8") as f:
                f.write(texte)
        self.carte = ou.carte(self.d.name)

    def test_le_bon_endroit_vient_en_tete_quels_que_soient_l_accent_et_le_nombre(self):
        for question in ("ouvrir le portail", "OUVRE LES PORTAILS", "qui ouvre au jardinier"):
            tete = ou.repondre(self.carte, question).split("\n")[0]
            self.assertTrue(tete.startswith("crates/jardin/src/porte.rs:4 fn ouvrir_le_portail"), (question, tete))

    def test_il_dit_qui_appelle_et_ce_qui_est_appele_a_un_saut(self):
        tete = ou.repondre(self.carte, "ouvrir le portail").split("\n")[0]
        self.assertIn("← maison.rs", tete)
        self.assertIn("→ verifier_la_cle cle.rs:4", tete)
        self.assertNotIn("lire", tete, "ce nom désigne deux fonctions")

    def test_les_epreuves_ne_repondent_pas(self):
        dit = ou.repondre(self.carte, "ouvrir le portail en épreuve")
        self.assertNotIn("en_epreuve", dit)
        self.assertNotIn("porte_tests", dit)

    def test_la_reponse_reste_courte(self):
        self.assertLess(len(ou.repondre(ou.carte(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))), "ouvrir un document")), 2000)


if __name__ == "__main__":
    unittest.main()
