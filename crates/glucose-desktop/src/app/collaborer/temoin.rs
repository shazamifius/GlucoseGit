//! **Le témoin de la rangée des onglets** : où en est le canevas partagé (SYNCHRO-1), et ce que le disque refuse (🐞 278).

use crate::agents::publique::lien::EtatDuLien;
use crate::app::GlucoseApp;
use crate::ui::Synchro;

impl GlucoseApp {
    /// **Le témoin du partage** (SYNCHRO-1) : ce que le fil et la salle disent, posé dans la
    /// rangée des onglets ; elle se redessine quand il change. Le fil réveille la boucle à chaque
    /// changement d'état : le témoin ne retarde jamais.
    pub(super) fn tenir_le_temoin(&mut self) {
        let attente = self.store.partage.as_ref().map_or(0, |p| p.en_attente());
        let temoin = self
            .lancement
            .agents
            .partage
            .as_ref()
            .map(|cp| match cp.lien.etat() {
                _ if !cp.code.peut_ecrire() => Synchro::Regarde,
                EtatDuLien::Hors(_) => Synchro::Coupee(attente),
                EtatDuLien::Relie if !cp.entree.attend() => Synchro::Reliee,
                _ => Synchro::EnRoute,
            });
        let temoin = temoin.or_else(|| self.hors_de_sa_salle());
        // Ce qui n'est pas sur le disque passe devant : lui se perdrait avec Glucose (🐞 278).
        let (refuse, abri) = (self.disque.ecriture.as_ref()).map_or_else(
            || {
                let sans = &self.disque.sans_fichier;
                let essai = usize::from(sans.attente().is_some());
                (sans.combien().max(essai), false)
            },
            |e| (e.en_attente(), e.a_l_abri()),
        );
        let temoin = match temoin {
            _ if self.son_nom_est_pris() && temoin != Some(Synchro::Regarde) => {
                Some(Synchro::Remplace)
            }
            _ if refuse > 0 && temoin != Some(Synchro::Regarde) => {
                Some(Synchro::PasEcrit(refuse, abri))
            }
            autre => autre,
        };
        if temoin != self.ui.synchro {
            let refusait = matches!(self.ui.synchro, Some(Synchro::PasEcrit(..)));
            self.ui.synchro = temoin;
            // Le disque accepte de nouveau : la Time Machine ouverte retrouve son histoire (🐞 290).
            if refusait && refuse == 0 {
                self.suivre_le_document();
            }
            self.sonder();
        }
    }

    /// **Ce document devrait être dans sa salle, et n'y est pas** (🐞 365) : le témoin disparaissait avec le partage, et rien
    /// ne disait qu'on n'écrivait plus que pour soi. Quitté exprès, il se tait : « Quitter le partage » l'a dit. Son souvenir vit sur le disque ; il ne se relit que si le document change, ou si un
    /// souvenir s'écrit.
    fn hors_de_sa_salle(&mut self) -> Option<Synchro> {
        let document = self.disque.objets.document()?;
        let cle = (document, super::reprise::ecritures());
        if self.lancement.agents.dehors.as_ref().map(|(c, _)| c) != Some(&cle) {
            let dehors = (self.salle_du_document().filter(|s| s.dedans)).map(|_| Synchro::Dehors);
            self.lancement.agents.dehors = Some((cle, dehors));
        }
        self.lancement.agents.dehors.as_ref().and_then(|(_, d)| *d)
    }
}
