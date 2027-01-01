//! **Un champ qui n'attend que des chiffres** (🐞 530) : le code d'une page. Il refuse le reste, et la réponse s'allume quand ils y
//! sont tous.

use super::{Question, Reponse};

impl Question {
    /// **Après chaque changement du champ**, tapé, collé, ou réécrit par le clavier d'un téléphone. Complet, « oui » s'allume et
    /// Entrée la donne : on vient de taper ce que la question demande, ce n'est plus la fin d'une phrase d'ailleurs (🐞 433).
    pub fn suivre_les_chiffres(&mut self) {
        let (Some(combien), Some(champ)) = (self.chiffres, self.champ.as_mut()) else {
            return;
        };
        champ.texte.retain(|c| c.is_ascii_digit());
        champ.texte.truncate(combien);
        let fin = champ.texte.len();
        champ.selection.anchor = champ.selection.anchor.min(fin);
        champ.selection.head = champ.selection.head.min(fin);
        let complet = fin == combien;
        self.eteintes.retain(|r| *r != Reponse::Oui);
        if !complet {
            return self.eteintes.push(Reponse::Oui);
        }
        self.venue_seule = false;
        if let Some(rang) = self.choix.iter().position(|(_, r)| *r == Reponse::Oui) {
            self.focus = rang;
        }
    }
}
