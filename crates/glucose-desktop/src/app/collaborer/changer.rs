//! **Changer les codes** (demande du 26/11 :
//! *« Changer les codes »* ; fiche 194). Un code donné se reprend : celui qui partage ouvre une
//! salle neuve, sous deux codes neufs, avec le canevas tel qu'il est ; l'ancienne salle reste à
//! ceux qui y sont — ils n'y voient plus rien venir de lui. Il redonne les nouveaux codes à qui doit
//! rester. Un lecteur ne le peut pas : son code ne donne rien.

use crate::agents::publique::lien::EtatDuLien;
use crate::app::GlucoseApp;
use crate::salle::lien::Ordre;
use crate::ui::question::{Question, Reponse, Suite};

/// « Changer les codes… », dans la fenêtre de Collaborer.
pub(super) const CHANGER: Reponse = Reponse::Choix(7);
/// Sa confirmation.
pub(super) const CHANGER_VRAIMENT: Reponse = Reponse::Choix(9);
const RETOUR: Reponse = Reponse::Choix(15);
/// La salle neuve partirait sans ce que les autres ont fait, et l'ancienne se fermerait.
const ARRIVE_ENCORE: &str =
    "Le canevas arrive encore du relais : tes codes n'ont pas changé. Réessaie quand il est là en entier.";

/// **Ce que la confirmation promet**, selon qu'on administre la salle : seul l'administrateur la
/// ferme ; le travailleur part ailleurs, et l'ancienne reste ouverte à ses codes.
fn ce_que_changer_fera(administre: bool) -> &'static str {
    if administre {
        "Ce canevas passe dans une salle neuve, sous des codes neufs. Ceux qui ont les codes \
         d'aujourd'hui n'y entrent plus, et ne voient plus tes changements : redonne les \
         nouveaux codes à qui doit rester. L'ancienne salle s'efface du relais quand le dernier \
         en sort ; chacun garde son fichier."
    } else {
        "Ce canevas passe dans une salle neuve, sous des codes neufs, et tes changements n'iront \
         plus que là. L'ancienne salle reste ouverte à ses codes : seul son administrateur peut \
         la fermer. Redonne les nouveaux codes à qui doit te suivre."
    }
}

/// Les accès vivent dans la salle qu'on quitte : l'on change les codes pour reprendre la main, ils ne suivent pas.
const LES_IA: &str =
    "\n\nLes IA de ce canevas perdent leur accès : redonne-le à celles qui doivent rester.";

/// L'administrateur promet de fermer l'ancienne salle : sans lien avec elle, il ne le peut pas, et
/// rien ne se fait à moitié.
fn fermeture_impossible(administre: bool, etat: &EtatDuLien) -> bool {
    administre && *etat != EtatDuLien::Relie
}

impl GlucoseApp {
    /// **Ce que changer les codes fera**, avant de le faire : ceux qui ont les codes d'aujourd'hui
    /// restent dehors.
    pub(super) fn demander_de_changer_les_codes(&mut self) {
        let administre =
            (self.lancement.agents.partage.as_ref()).is_some_and(|cp| cp.code.peut_administrer());
        let question = Question {
            titre: "Collaborer › Changer les codes".into(),
            texte: format!(
                "{}{}",
                ce_que_changer_fera(administre),
                if self.le_canevas_a_des_ia() {
                    LES_IA
                } else {
                    ""
                }
            ),
            choix: vec![
                ("Changer les codes".into(), CHANGER_VRAIMENT),
                ("Retour".into(), RETOUR),
            ],
            ..Default::default()
        };
        self.demander(question, Suite::Collaborer);
    }

    /// **Change les codes** : la salle neuve se prépare d'abord — sans réseau, rien ne change et il
    /// reste dans la sienne ; puis il quitte l'ancienne, et le canevas part dans la neuve, son code
    /// copié. Le souvenir de sa salle (fiche 148) devient celui de la neuve : « Partager », plus
    /// tard, n'y ramène jamais l'ancienne.
    pub(super) fn changer_les_codes(&mut self) {
        let peut = (self.lancement.agents.partage.as_ref()).is_some_and(|cp| cp.code.peut_ecrire());
        if !peut {
            return self.montrer_collaborer();
        }
        if (self.lancement.agents.partage.as_ref())
            .is_some_and(|cp| fermeture_impossible(cp.code.peut_administrer(), &cp.lien.etat()))
        {
            let dit = "Pas relié à l'ancienne salle : je ne pourrais pas la fermer. Rien n'a \
                       changé ; réessaie une fois relié.";
            return self.montrer_collaborer_avec(Some(dit.to_string()));
        }
        if (self.lancement.agents.partage.as_ref()).is_some_and(|cp| cp.entree.attend()) {
            return self.montrer_collaborer_avec(Some(ARRIVE_ENCORE.to_string()));
        }
        let salle = match self.preparer_une_salle() {
            Ok(s) => s,
            Err(e) => return self.montrer_collaborer_avec(Some(e)),
        };
        // L'ancienne salle se ferme à qui n'y est pas encore : ses codes ne mènent plus nulle part
        // (le serveur ne l'accepte que de son administrateur).
        if let Some(cp) =
            (self.lancement.agents.partage.as_ref()).filter(|c| c.code.peut_administrer())
        {
            cp.lien.envoyer(Ordre::Admin(super::limiter::dire_fermer()));
        }
        self.consigner();
        self.quitter_le_canevas_partage();
        self.ouvrir_la_salle(salle);
    }
}

#[cfg(test)]
mod tests {
    use super::{ce_que_changer_fera, fermeture_impossible};
    use crate::agents::publique::lien::EtatDuLien;

    #[test]
    fn changer_2_hors_ligne_l_administrateur_ne_change_rien_a_moitie() {
        let hors = EtatDuLien::Hors("pas de réseau".into());
        assert!(fermeture_impossible(true, &hors));
        assert!(!fermeture_impossible(true, &EtatDuLien::Relie));
        assert!(!fermeture_impossible(false, &hors));
    }

    #[test]
    fn changer_1_seul_l_administrateur_promet_la_fermeture() {
        assert!(ce_que_changer_fera(true).contains("n'y entrent plus"));
        assert!(!ce_que_changer_fera(false).contains("n'y entrent plus"));
        assert!(ce_que_changer_fera(true).contains("s'efface du relais"));
        assert!(!ce_que_changer_fera(false).contains("s'efface"));
        assert!(ce_que_changer_fera(false).contains("reste ouverte"));
    }
}
