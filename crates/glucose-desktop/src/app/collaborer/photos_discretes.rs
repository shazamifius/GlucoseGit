//! **Collaborer › Ce que disent tes photos** (🐞 323, fiche 545 § 13) : un appareil écrit dans une photo où elle a été prise, qui
//! l'a prise, et son propre numéro — le même sur deux photos publiées sous deux noms. Cela ne part pas chez les autres, sauf
//! si on le demande. **Au moment où elle part** ([`crate::persist::photo_discrete`]), et là seulement : le document de celui qui l'a posée la garde entière.

use crate::app::GlucoseApp;
use crate::persist::photo_discrete::{entieres, retenir};
use crate::ui::question::{Question, Reponse, Suite};

pub(super) const PHOTOS: Reponse = Reponse::Choix(40);
const ENTIERES: Reponse = Reponse::Choix(41);
const DISCRETES: Reponse = Reponse::Choix(42);
const RETOUR: Reponse = Reponse::Choix(15);

impl GlucoseApp {
    pub(super) fn photos_entieres(&self) -> bool {
        entieres(&self.lancement.reglages)
    }

    /// Prend la réponse, si elle est à cette page.
    pub(super) fn regler_les_photos(&mut self, reponse: Reponse) -> bool {
        match reponse {
            PHOTOS => self.montrer_les_photos(),
            ENTIERES | DISCRETES => match retenir(&self.lancement.reglages, reponse == ENTIERES) {
                Ok(()) => self.montrer_les_photos(),
                Err(e) => self
                    .ui
                    .show_alerte(format!("Ton choix n'a pas pu être retenu : {e}")),
            },
            _ => return false,
        }
        true
    }

    fn montrer_les_photos(&mut self) {
        let (etat, bouton) = match self.photos_entieres() {
            false => (
                "Les photos que tu envoies à un canevas partagé, ou que tu exportes en SVG ou en page web, partent sans le lieu, l'auteur, le propriétaire ni les \
                 numéros de série que ton appareil y a écrits. Un copyright, lui, part avec. Dans un canevas partagé, le nom du \
                 fichier reste chez toi ; une photo posée avec une version d'avant le dit encore.\n\nL'image ne change pas, et \
                 ton document garde tes photos entières. Ton autre appareil les reçoit comme les autres : sans leur lieu.",
                (
                    "Envoyer les photos avec leur lieu et leur auteur".into(),
                    ENTIERES,
                ),
            ),
            true => (
                "Les photos que tu envoies à un canevas partagé, ou que tu exportes en SVG ou en page web, partent entières : avec le lieu, l'auteur, le propriétaire et \
                 les numéros de série que ton appareil y a écrits. Dans un canevas partagé, le nom du fichier part aussi.",
                (
                    "Envoyer les photos sans leur lieu ni leur auteur".into(),
                    DISCRETES,
                ),
            ),
        };
        let question = Question {
            titre: "Collaborer › Ce que disent tes photos".into(),
            texte: format!(
                "{etat}\n\nUne vidéo part toujours telle quelle, un GIF aussi.\n\nCe qui est déjà parti ne se rappelle pas."
            ),
            choix: vec![
                bouton,
                ("Retour".into(), RETOUR),
                ("Fermer".into(), Reponse::Annuler),
            ],
            ..Default::default()
        };
        self.demander(question, Suite::Collaborer);
    }
}
