//! **Le retour s'annonce, et l'on travaille pendant ce temps** (fiches 582 et 610) : des secondes sur un appareil lent après un mois.
//! Sans un mot, on croirait que rien n'arrive.
//!
//! La salle a tout donné : le message se pose, un fil la relit (`relire.rs`), un autre joue le retour (`jouer.rs`). Il part quand le
//! retour se pose, jamais avant.

use crate::app::collaborer::Entree;
use crate::app::GlucoseApp;
use crate::ui::Toast;

/// Le message posé.
pub struct Annonce {
    /// Jusqu'où la salle a tout donné.
    n: u64,
    message: String,
    /// Le message qu'il remplace : il revient après, s'il avait encore à dire.
    avant: Option<Toast>,
}

/// « 38 953 » : les milliers se séparent.
fn en_milliers(n: usize) -> String {
    match n / 1000 {
        0 => n.to_string(),
        milliers => format!("{} {:03}", en_milliers(milliers), n % 1000),
    }
}

/// Ce que dit le message ; `None` : rien ne dit combien de gestes manquent.
fn phrase(combien: Option<usize>) -> String {
    let debut = match combien {
        Some(0) => "Tu reviens : aucun geste à reprendre".into(),
        Some(1) => "Tu reviens : un geste à reprendre".into(),
        Some(n) => format!("Tu reviens : {} gestes à reprendre", en_milliers(n)),
        None => "Tu reviens dans le canevas partagé".into(),
    };
    format!("{debut}. Ne ferme pas Glucose.")
}

impl GlucoseApp {
    /// **La salle a tout donné** : le retour s'annonce, ou se fait tout de suite quand aucune image ne peut venir.
    pub(in crate::app::collaborer) fn annoncer_puis_revenir(&mut self, n: u64) {
        let dessine = (self.presenter.as_ref()).is_some_and(|p| p.a_sa_surface());
        if dessine {
            self.annoncer_le_retour(n);
        }
        if self.attentes.annonce.is_none() {
            self.revenir_quand_la_salle_est_la(n);
        }
    }

    /// Pose le message, une fois. Une salle vide n'a rien à relire : rien ne s'annonce.
    pub(in crate::app::collaborer) fn annoncer_le_retour(&mut self, n: u64) {
        if let Some(annonce) = self.attentes.annonce.as_mut() {
            annonce.n = n;
            return;
        }
        let partage = self.lancement.agents.partage.as_mut();
        let retour = partage.and_then(|cp| cp.retour.as_mut());
        let Some(retour) = retour.filter(|r| r.base.is_some()) else {
            return;
        };
        retour.ranger();
        let message = phrase(self.combien_manquent());
        let toast = Toast::pendant_un_travail(message.clone());
        self.attentes.annonce = Some(Annonce {
            n,
            message,
            avant: self.ui.current_toast.replace(toast),
        });
        self.relire_la_salle();
        self.sonder();
    }

    fn combien_manquent(&self) -> Option<usize> {
        let retour = self.lancement.agents.partage.as_ref()?.retour.as_ref()?;
        let etais = (self.ou_j_en_etais(retour)).filter(|_| retour.a_un_passe_commun())?;
        Some(etais.combien_manquent(&retour.lettres))
    }

    /// **Le retour avance**, et se pose quand il est joué : le message rend alors sa place. Les fils réveillent eux-mêmes la boucle ;
    /// un geste ouvert la réveille en se fermant.
    pub(in crate::app::collaborer) fn revenir_une_fois_annonce(&mut self) {
        let Some(n) = self.attentes.annonce.as_ref().map(|a| a.n) else {
            return;
        };
        let reveil = self.lancement.reveil.clone();
        let partage = self.lancement.agents.partage.as_mut();
        let Some(cp) = partage.filter(|cp| cp.entree == Entree::Revient) else {
            // Le document a été quitté entre-temps : le message part seul.
            return self.retirer_l_annonce();
        };
        if (cp.retour.as_mut()).is_some_and(|r| !r.est_relue(reveil)) {
            return;
        }
        if let Some((joue, sur)) = self.tour_du_retour(n) {
            self.retirer_l_annonce();
            self.poser_le_retour(joue, &sur);
        }
    }

    fn retirer_l_annonce(&mut self) {
        let Some(annonce) = self.attentes.annonce.take() else {
            return;
        };
        let toast = self.ui.current_toast.as_ref();
        if toast.is_some_and(|t| t.message == annonce.message) {
            self.ui.current_toast = annonce.avant;
            self.sonder();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn annonce_582_le_message_dit_le_vrai_compte() {
        assert_eq!(
            phrase(Some(38_953)),
            "Tu reviens : 38 953 gestes à reprendre. Ne ferme pas Glucose."
        );
        assert!(phrase(Some(1_000_007)).contains(" 1 000 007 gestes"));
        assert!(phrase(Some(999)).contains(" 999 gestes"));
        assert!(phrase(Some(1)).contains(" un geste à"));
        assert!(phrase(Some(0)).contains(" aucun geste à"));
        assert!(!phrase(None).contains("geste"));
    }
}
