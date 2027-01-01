//! **Ce qui part sans se garder** : ce qui passe, et l'ordre d'effacer la salle.

use super::*;

impl Fil {
    /// **Ce qui passe, un par tour** — perdu si la salle n'est pas à jour.
    pub(super) fn faire_passer(
        &mut self,
        canal: &mut dyn Canal,
        a_jour: bool,
    ) -> Result<(), String> {
        let Ok(Passe {
            id,
            clair,
            photo,
            a,
        }) = self.a_passer.try_recv()
        else {
            return Ok(());
        };
        if !a_jour {
            return Ok(());
        }
        let sorte = if photo { "photo" } else { "demande" };
        for (l, o) in self.sceller(&id, &clair)? {
            let mut champs = vec![
                ("t", Json::texte(sorte)),
                ("l", Json::texte(l)),
                ("o", Json::texte(o)),
            ];
            if let Some(a) = &a {
                champs.push(("a", Json::texte(a.clone())));
            }
            canal.envoyer(&message(champs))?;
        }
        Ok(())
    }

    /// **Effacer, tout de suite ou jamais** : l'ordre n'a de sens que si tout ce que la salle garde est déjà ici. Resté dans la file
    /// pendant une coupure, il partirait au retour du réseau, par-dessus ce qu'un autre vient d'y écrire.
    pub(super) fn demander_d_effacer(&mut self, a_jour: bool) -> Option<Vec<String>> {
        self.arret_demande = true;
        if !a_jour {
            self.dire_l_arret_sans_reponse();
            return None;
        }
        Some(vec![message(vec![("t", Json::texte("effacer"))])])
    }

    /// L'ordre n'est pas parti, ou la connexion d'après n'a pas dit la salle effacée : nul ne sait.
    pub(super) fn dire_l_arret_sans_reponse(&mut self) {
        if std::mem::take(&mut self.arret_demande) {
            self.dire(Nouvelle::SansReponse);
        }
    }
}
