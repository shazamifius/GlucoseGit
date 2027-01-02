//! **Ce qui part sans se garder** : ce qui passe, et l'ordre d'effacer la salle.

use super::*;

/// **L'arrêt demandé** : effacée, la salle ferme la connexion, et la suivante le dit.
#[derive(Default)]
pub(super) struct Arret {
    pub(super) demande: bool,
    /// La salle l'a déjà refusé une fois.
    refuse: bool,
}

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
        self.arret = Arret {
            demande: true,
            refuse: false,
        };
        if !a_jour {
            self.dire_l_arret_sans_reponse();
            return None;
        }
        Some(vec![self.ordre_d_effacer(Some(self.dernier))])
    }

    /// **Avec ce qu'on a lu** (🐞 598) : après une coupure, le système peut livrer cet ordre par l'ancienne connexion, une fois un autre
    /// au travail. La salle le refuse si elle a reçu quoi que ce soit depuis ; un serveur d'avant ne lit pas ce nombre.
    fn ordre_d_effacer(&self, lu: Option<u64>) -> String {
        let mut champs = vec![("t", Json::texte("effacer"))];
        champs.extend(lu.map(|n| ("lu", Json::from(n as f64))));
        message(champs)
    }

    /// **La salle a reçu quelque chose depuis, et le dit : l'ordre repart.** Sa réponse est venue par cette connexion, donc les mots
    /// d'avant elle aussi : ils sont ici, et arrêter ne les perd pas. Quelqu'un qui écrit sans s'arrêter ne retient pas un partage :
    /// refusé deux fois, l'ordre part sans condition.
    pub(super) fn insister(&mut self, m: &Json, canal: &mut dyn Canal) -> Result<(), String> {
        if !self.arret.demande {
            return Ok(());
        }
        let n = m.get("n").and_then(Json::as_f64).unwrap_or_default();
        if n > self.dernier as f64 {
            // Il nous en manque : d'abord les recevoir.
            canal.envoyer(&depuis(self.dernier))?;
            return canal.envoyer(&self.ordre_d_effacer(Some(self.dernier)));
        }
        let encore = std::mem::replace(&mut self.arret.refuse, true);
        canal.envoyer(&self.ordre_d_effacer((!encore).then_some(self.dernier)))
    }

    /// L'ordre n'est pas parti, ou la connexion d'après n'a pas dit la salle effacée : nul ne sait.
    pub(super) fn dire_l_arret_sans_reponse(&mut self) {
        if std::mem::take(&mut self.arret.demande) {
            self.dire(Nouvelle::SansReponse);
        }
    }
}
