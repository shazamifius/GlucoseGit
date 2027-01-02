//! **Le témoin de la rangée des onglets** : où en est le canevas partagé (SYNCHRO-1), et ce que le disque refuse (🐞 278).

use crate::agents::publique::lien::EtatDuLien;
use crate::app::GlucoseApp;
use crate::ui::toast::{Bouton, Toast};
use crate::ui::Synchro;

impl GlucoseApp {
    /// **Le témoin du partage** (SYNCHRO-1) : ce que le fil et la salle disent, posé dans la
    /// rangée des onglets ; elle se redessine quand il change. Le fil réveille la boucle à chaque
    /// changement d'état : le témoin ne retarde jamais.
    pub(super) fn tenir_le_temoin(&mut self) {
        self.suivre_sa_place();
        self.suivre_le_reseau();
        let attente = self.store.partage.as_ref().map_or(0, |p| p.en_attente());
        let temoin = self
            .lancement
            .agents
            .partage
            .as_ref()
            .map(|cp| match cp.lien.etat() {
                _ if !cp.code.peut_ecrire() => Synchro::Regarde,
                // Refusé, rien ne partira plus par ce code : « au retour du lien » serait faux (fiche 759).
                EtatDuLien::Hors(raison) if crate::salle::lien::dit_refuse(&raison) => {
                    Synchro::Dehors
                }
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
            _ if self.il_est_parti() && temoin != Some(Synchro::Regarde) => Some(Synchro::Parti),
            autre => autre,
        };
        if temoin != self.ui.synchro {
            let refusait = matches!(self.ui.synchro, Some(Synchro::PasEcrit(..)));
            self.dire_s_il_est_parti(temoin);
            self.ui.synchro = temoin;
            // Le disque accepte de nouveau : la Time Machine ouverte retrouve son histoire (🐞 290).
            if refusait && refuse == 0 {
                self.suivre_le_document();
            }
            self.sonder();
        }
    }

    /// Un travail sans nom n'a pas de place où le remettre : son fichier est à Glucose.
    pub(crate) fn il_est_parti(&self) -> bool {
        (self.disque.ecriture.as_ref()).is_some_and(|e| !e.brouillon && e.il_est_parti())
    }

    /// **Déplacé, ou à la corbeille : dit une fois**, avec de quoi le remettre (🐞 455). Revenu à sa place, ou enregistré
    /// ailleurs, le bouton n'a plus rien à remettre : son message part.
    fn dire_s_il_est_parti(&mut self, temoin: Option<Synchro>) {
        if temoin == Some(Synchro::Parti) {
            self.ui.current_toast = Some(Toast::a_remettre(format!(
                "« {} » n'est plus à sa place : déplacé, ou à la corbeille. Glucose l'écrit là où il est ; si la \
                 corbeille se vide, tout est perdu.",
                self.document_label()
            )));
        } else if self.ui.synchro == Some(Synchro::Parti) {
            let remettre = Some(Bouton::Remettre);
            self.ui.current_toast.take_if(|t| t.bouton == remettre);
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
