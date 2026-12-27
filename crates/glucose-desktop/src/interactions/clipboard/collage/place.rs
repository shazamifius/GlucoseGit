//! **La place d'un collage dans un texte** : elle suit ce qu'on écrit pendant qu'il se lit (🐞 305, fiche 553).
//!
//! # COLLER-5 — le résultat se lit dans l'ordre des gestes
//!
//! Que l'autre application réponde en une milliseconde ou en dix secondes, coller puis écrire la suite donne le
//! texte collé, puis la suite. Le geste retient ce qu'il remplacera ; le curseur passe derrière ; chaque écriture
//! déplace les places qui attendent ([`GlucoseApp::en_suivant_les_places`], et PLACE-1 dans le noyau). `Entrée`, elle,
//! attend que le texte soit là : elle ne valide jamais ce qu'on n'a pas fini de coller.

use super::Cible;
use crate::app::GlucoseApp;
use crate::interactions::clipboard::lot::Echanges;
use crate::interactions::question::frappe::OuEcrire;
use crate::ui::question::{reponse_en_evidence, Reponse, Suite};
use glucose_core::text::selection::retouche::Retouche;
use glucose_core::text::Selection;

/// **Ce qu'un collage visait**, tenu à jour pendant qu'il se lit.
pub(super) struct Vise {
    pub(super) cible: Cible,
    /// Dans un texte, ce qu'il remplacera.
    place: Selection,
    /// Les annulations que la saisie comptait au moment du geste.
    profondeur: usize,
}

/// **Une validation qui attend son collage.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Valider {
    /// La question : cette réponse, ou celle qui sera en évidence.
    Question(Option<Reponse>),
    /// Le message écrit à l'IA.
    Message,
    /// Le titre d'une membrane.
    Saisie,
    /// Le champ d'une ligne.
    Ligne,
}

impl Echanges {
    /// Un collage est-il en route pour ce texte ?
    fn vise(&self, cible: &Cible) -> bool {
        self.collages.iter().any(|c| c.vise.cible == *cible)
    }

    /// Fait suivre les places de ce texte ; un collage dont la place n'est plus ne se fera pas.
    fn suivre(&mut self, cible: &Cible, mut f: impl FnMut(usize, Selection) -> Option<Selection>) {
        let mut rang = 0;
        self.collages.retain_mut(|c| {
            let suivie = if c.vise.cible == *cible {
                f(rang, c.vise.place)
            } else {
                Some(c.vise.place)
            };
            rang += 1;
            c.vise.place = suivie.unwrap_or_default();
            suivie.is_some()
        });
    }

    /// La saisie continue dans un autre nœud : ce qui s'y collait la suit.
    pub(crate) fn la_saisie_change_de_noeud(&mut self, avant: &str, apres: &str) {
        for c in &mut self.collages {
            if matches!(&c.vise.cible, Cible::Saisie(id) if id == avant) {
                c.vise.cible = Cible::Saisie(apres.into());
            }
        }
    }

    /// La question se retire : ce qui se collait dans son champ ne vient plus.
    pub(crate) fn la_question_se_retire(&mut self) {
        let sienne = |c: &Cible| matches!(c, Cible::Champ(OuEcrire::Question, _));
        self.collages.retain(|c| !sienne(&c.vise.cible));
        self.validation = None;
    }
}

impl GlucoseApp {
    /// **Le geste vise** : il retient ce qu'il remplacera, et le curseur passe derrière.
    pub(super) fn viser(&mut self, cible: Cible) -> Vise {
        let place = self.ecrit_dans(&cible).map(|(_, choix)| choix);
        if let Some(place) = place {
            self.choisir_dans(&cible, Selection::at(place.end()));
            // Ce qu'on tapera après lui s'annulera à part de ce qu'on tapait avant.
            self.historique_du_texte.couper();
        }
        Vise {
            cible,
            place: place.unwrap_or_default(),
            profondeur: self.historique_du_texte.profondeur(),
        }
    }

    /// Ce que porte ce texte et ce qui y est choisi, si l'on y écrit encore.
    fn ecrit_dans(&self, cible: &Cible) -> Option<(&str, Selection)> {
        match cible {
            Cible::Saisie(id) => (self.editing_session.as_ref())
                .filter(|s| s.ann_id == *id)
                .map(|s| (s.buffer.as_str(), s.selection)),
            Cible::Champ(ou, _) if self.le_champ(*ou) == *cible => self
                .champ_ecrit(*ou)
                .map(|c| (c.texte.as_str(), c.selection)),
            _ => None,
        }
    }

    fn choisir_dans(&mut self, cible: &Cible, choix: Selection) {
        match (cible, &mut self.editing_session) {
            (Cible::Saisie(_), Some(s)) => s.selection = choix,
            (Cible::Champ(ou, _), _) => self.retoucher_le_champ(*ou, |c| c.selection = choix),
            _ => {}
        }
    }

    /// Rien n'est venu : ce qu'il devait remplacer est de nouveau choisi, si le curseur n'a pas bougé.
    pub(super) fn rendre_le_choix(&mut self, vise: &Vise) {
        let la = self.ecrit_dans(&vise.cible);
        if la.is_some_and(|(_, choix)| choix == Selection::at(vise.place.end())) {
            self.choisir_dans(&vise.cible, vise.place);
        }
    }

    /// **Fait ce geste dans ce texte** ; les places qui y attendent suivent ce qu'il écrit.
    pub(crate) fn en_suivant_les_places(
        &mut self,
        cible: Option<Cible>,
        geste: impl FnOnce(&mut Self),
    ) {
        let avant = cible.filter(|c| self.echanges.vise(c)).and_then(|cible| {
            let (texte, choix) = self.ecrit_dans(&cible)?;
            Some((texte.to_string(), choix, cible))
        });
        geste(self);
        let Some((avant, choix, cible)) = avant else {
            return;
        };
        let Some((apres, ici)) = self.ecrit_dans(&cible) else {
            return;
        };
        if apres == avant {
            return;
        }
        let retouche = Retouche::du_geste(&avant, choix, apres, ici.head);
        self.echanges
            .suivre(&cible, |_, place| retouche.suivre(place));
        // On écrit encore : ce qu'on validait n'est plus ce qu'on voulait valider.
        self.echanges.validation = None;
        self.update_cursor();
    }

    /// **Écrit ce qui arrive à sa place**, et pousse ce qui est venu après ; faux si l'on n'y écrit plus.
    pub(super) fn ecrire_a_sa_place(&mut self, rang: usize, vise: &Vise, colle: &str) -> bool {
        let Some((texte, choix)) = self.ecrit_dans(&vise.cible) else {
            return false;
        };
        let mut texte = texte.to_string();
        let admis = match &vise.cible {
            Cible::Champ(ou, _) => self.ce_que_le_champ_admet(*ou, vise.place, colle),
            _ => colle.to_string(),
        };
        let retouche = Retouche::remplacer(&mut texte, vise.place, &admis);
        let choix = retouche.pousser(choix);
        self.echanges.suivre(&vise.cible, |autre, sa_place| {
            if autre < rang {
                retouche.suivre(sa_place)
            } else {
                Some(retouche.pousser(sa_place))
            }
        });
        // L'annulation rendra ce qu'il a remplacé, choisi comme avant.
        self.rendre_le_choix(vise);
        match &vise.cible {
            Cible::Champ(ou, _) => self.retoucher_le_champ(*ou, |c| {
                (c.texte, c.selection) = (texte, choix);
            }),
            _ => self.ecrire_le_texte_colle(texte, choix),
        }
        true
    }

    /// **`Ctrl+Z` juste après `Ctrl+V`** : c'est ce collage qu'il annule, avant même qu'il arrive.
    pub(crate) fn renoncer_au_dernier_collage(&mut self) -> bool {
        let Some(id) = self.editing_session.as_ref().map(|s| s.ann_id.clone()) else {
            return false;
        };
        let (cible, profondeur) = (Cible::Saisie(id), self.historique_du_texte.profondeur());
        let collages = &mut self.echanges.collages;
        let dernier = collages.iter().rposition(|c| c.vise.cible == cible);
        let Some(rang) = dernier.filter(|r| collages[*r].vise.profondeur == profondeur) else {
            return false;
        };
        let vise = collages.remove(rang).vise;
        self.rendre_le_choix(&vise);
        self.echanges.validation = None;
        self.update_cursor();
        self.sonder();
        true
    }

    /// **`Entrée` attend le collage** qui va dans ce texte ; faux s'il n'y en a pas.
    pub(crate) fn valider_attend(&mut self, cible: Cible, quoi: Valider) -> bool {
        let attend = self.echanges.vise(&cible);
        if attend {
            self.echanges.validation = Some((cible, quoi));
        }
        attend
    }

    /// La même attente, pour la question posée. Celle du code se remplit toute seule du code copié : tant qu'il se
    /// lit et que rien n'est tapé, il n'y a rien à valider, et le code se montrera avant.
    pub(crate) fn la_question_attend(&mut self, reponse: Option<Reponse>) -> bool {
        let cible = self.le_champ(OuEcrire::Question);
        if self.valider_attend(cible, Valider::Question(reponse)) {
            return true;
        }
        let vide = matches!(&self.ui.question, Some((q, Suite::Rejoindre))
            if q.champ.as_ref().is_some_and(|c| c.texte.is_empty()));
        vide && self.echanges.vise(&Cible::Code)
    }

    /// Un collage est-il en route pour le champ de la question ?
    pub(crate) fn un_collage_va_a_la_question(&self) -> bool {
        self.echanges.vise(&self.le_champ(OuEcrire::Question))
    }

    /// **Le collage est là** : ce qu'on validait se valide. Rien n'est venu, rien ne se valide.
    pub(super) fn valider_apres_le_collage(&mut self, cible: &Cible, ecrit: bool) {
        let attend = (self.echanges.validation.as_ref()).is_some_and(|(c, _)| c == cible);
        if !attend || (ecrit && self.echanges.vise(cible)) {
            return;
        }
        let quoi = self.echanges.validation.take().filter(|_| ecrit);
        match quoi.map(|(_, quoi)| quoi) {
            None => {}
            Some(Valider::Message) => self.envoyer_dans_la_discussion(),
            Some(Valider::Saisie) => self.commit_editing(),
            Some(Valider::Ligne) => self.valider_la_ligne(),
            Some(Valider::Question(reponse)) => {
                // Les rangées d'une palette sont celles de ce qui vient de s'écrire.
                self.suivre_la_palette();
                let evidence =
                    (self.ui.question.as_ref()).and_then(|(q, _)| reponse_en_evidence(q));
                self.repondre_a_la_question(reponse.or(evidence));
            }
        }
    }
}

#[cfg(test)]
mod tests;
