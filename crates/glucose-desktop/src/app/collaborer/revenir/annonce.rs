//! **Le retour s'annonce, et l'on travaille pendant ce temps** (fiches 582 et 610) : des secondes sur un appareil lent après un mois.
//! Sans un mot, on croirait que rien n'arrive.
//!
//! La salle a tout donné : un fil la relit (`relire.rs`), un autre joue le retour (`jouer.rs`). Au bout d'une seconde, un message le
//! dit ; il part quand le retour se pose, jamais avant. Plus court, il ne dit rien : il ne ferait que clignoter.

use crate::app::collaborer::Entree;
use crate::app::rideaux::reprendre::PATIENCE;
use crate::app::GlucoseApp;
use crate::ui::Toast;
use std::time::Instant;

/// Un retour en route, et ce qu'on en dit.
pub struct Annonce {
    /// Jusqu'où la salle a tout donné.
    n: u64,
    message: String,
    depuis: Instant,
    /// Le message est à l'écran.
    dite: bool,
    /// Le message qu'il remplace : il revient après, s'il avait encore à dire.
    avant: Option<Toast>,
}

/// « 38 953 » : les milliers se séparent.
pub(super) fn en_milliers(n: usize) -> String {
    match n / 1000 {
        0 => n.to_string(),
        milliers => format!("{} {:03}", en_milliers(milliers), n % 1000),
    }
}

/// Ce que dit le message ; `None` : rien ne dit combien de gestes manquent.
fn phrase(combien: Option<usize>) -> String {
    let debut = match combien {
        Some(0) => "Tu reviens : rien de neuf chez les autres".into(),
        Some(1) => "Tu reviens : un geste des autres arrive".into(),
        Some(n) => format!("Tu reviens : {} gestes des autres arrivent", en_milliers(n)),
        None => "Tu reviens dans le canevas partagé".into(),
    };
    format!("{debut}. Tu peux continuer.")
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

    /// Le retour part, une fois. Une salle vide n'a rien à relire : rien ne s'annonce.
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
        self.attentes.annonce = Some(Annonce {
            n,
            message: phrase(self.combien_manquent()),
            depuis: Instant::now(),
            dite: false,
            avant: None,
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
            return self.dire_qu_on_revient();
        }
        match self.tour_du_retour(n) {
            Some((joue, sur)) => {
                self.retirer_l_annonce();
                self.poser_le_retour(joue, &sur);
            }
            None => self.dire_qu_on_revient(),
        }
    }

    /// Le message, une fois que ce retour a duré.
    pub(in crate::app::collaborer) fn dire_qu_on_revient(&mut self) {
        let annonce = self.attentes.annonce.as_mut();
        let Some(a) = annonce.filter(|a| !a.dite && a.depuis.elapsed() >= PATIENCE) else {
            return;
        };
        let toast = Toast::pendant_un_travail(a.message.clone());
        a.avant = self.ui.current_toast.replace(toast);
        a.dite = true;
        self.sonder();
    }

    /// Dans combien de temps un retour qui dure devra se dire.
    pub(crate) fn attente_du_retour(&mut self) -> Option<u64> {
        let muette = self.attentes.annonce.as_ref().filter(|a| !a.dite)?;
        let reste = PATIENCE.saturating_sub(muette.depuis.elapsed());
        Some(u64::try_from(reste.as_millis()).map_or(u64::MAX, |ms| ms + 1))
    }

    /// Un retour se joue : l'écran et la copie peuvent différer de ce qu'aucune version ne dit.
    pub(crate) fn un_retour_se_joue(&self) -> bool {
        self.attentes.annonce.is_some()
    }

    pub(super) fn retirer_l_annonce(&mut self) {
        let Some(annonce) = self.attentes.annonce.take() else {
            return;
        };
        let toast = self.ui.current_toast.as_ref().filter(|_| annonce.dite);
        if toast.is_some_and(|t| t.message == annonce.message) {
            self.ui.current_toast = annonce.avant;
            self.sonder();
        }
    }
}

#[cfg(test)]
impl Annonce {
    /// Comme s'il durait depuis plus d'une seconde.
    pub(in crate::app::collaborer) fn vieillir(&mut self) {
        self.depuis = Instant::now().checked_sub(PATIENCE).expect("une seconde");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn annonce_582_le_message_dit_le_vrai_compte() {
        assert_eq!(
            phrase(Some(38_953)),
            "Tu reviens : 38 953 gestes des autres arrivent. Tu peux continuer."
        );
        assert!(phrase(Some(1_000_007)).contains(" 1 000 007 gestes"));
        assert!(phrase(Some(999)).contains(" 999 gestes"));
        assert!(phrase(Some(1)).contains(" un geste des"));
        assert!(phrase(Some(0)).contains(" rien de neuf"));
        assert!(!phrase(None).contains("geste"));
    }
}
