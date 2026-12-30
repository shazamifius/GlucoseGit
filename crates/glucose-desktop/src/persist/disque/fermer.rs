//! **Fermer un document** : ce qui reste s'écrit, puis son fichier se lâche — ou il ne se ferme pas, et le dit (SAVE-3).

use crate::app::GlucoseApp;

impl GlucoseApp {
    /// Écrit une dernière fois — ce qui reste, et la vue — puis ferme le fichier.
    ///
    /// Un brouillon qui a quelque chose reste sur le disque : c'est du travail sans nom, que
    /// le prochain lancement rouvrira. Rend `false` si le disque a refusé : l'appelant qui
    /// fermait la fenêtre la garde ouverte (SAVE-3).
    pub fn fermer_le_document(&mut self) -> bool {
        self.terminer_les_gestes_en_cours();
        self.retrouver_sa_place();
        self.consigner();
        // Le geste que ce tour vient de finir part aussi : la boucle n'en fera pas d'autre (🐞 494).
        self.faire_partir_le_reste();
        // Le dernier numéro que le fichier contient, lu avant que rien d'autre ne s'applique : une
        // borne, jamais plus haut (REVENIR-2). Mes gestes en attente sont dans le fichier, et le
        // retour dans la salle les rejoint : rien ne les attend plus ici.
        let partage = self.souvenir_du_canevas();
        let Some(mut e) = self.disque.ecriture.take() else {
            return true;
        };
        let tout = e.synchroniser();
        // Un allègement demandé juste avant vient de finir : personne ne le verra après.
        self.les_acces_suivent(e.son_fichier_a_change());
        if tout.is_ok() {
            // Où l'on regardait vient après : un disque plein qui ne refuse que cela ne retient personne, et rien n'en reste
            // à l'abri. Rouvert, le document croirait qu'un travail l'attend.
            e.vue(&self.store.project);
            if e.synchroniser().is_err() {
                e.oublier_les_textes();
            }
        }
        match tout {
            Ok(()) => {
                self.retenir_le_canevas(partage);
                // Le partage suit son document : fermé, plus rien de la salle ne s'y applique —
                // sinon un geste arrivé entre la croix et la fin du programme ferait naître un
                // brouillon, que le lancement suivant rouvrirait avant le document (BROUILLON-1).
                self.le_partage_s_arrete_avec_son_document();
                true
            }
            Err(err) => {
                self.dire_l_echec(&err);
                self.disque.ecriture = Some(e);
                false
            }
        }
    }

    /// **Ce qui est en cours se termine avant qu'on quitte un document** : l'aperçu du passé
    /// revient au présent, la carte en édition se valide — comme un clic ailleurs. Sans cela,
    /// fermer la fenêtre pendant une frappe perdait le texte (le document passait pour
    /// propre), et ouvrir un document pendant un aperçu laissait l'écriture suspendue.
    pub(crate) fn terminer_les_gestes_en_cours(&mut self) {
        self.revenir_au_present();
        self.commit_editing();
    }

    /// Oublie le document sans nom qu'on ferme sans l'enregistrer : son brouillon s'efface — sauf un canevas partagé où
    /// l'on n'a rien écrit : lui seul sait comment revenir dans sa salle.
    pub fn abandonner_le_brouillon(&mut self) {
        self.disque.sans_fichier.oublier();
        let a_soi = self.is_dirty();
        if let Some(e) = self.disque.ecriture.take() {
            // Le lâcher attend son fil : d'un disque muet, il ne reviendrait pas (🐞 492).
            if e.repond_a_temps().is_none() {
                e.laisser();
            } else if e.brouillon && a_soi {
                e.abandonner();
            }
        }
    }
}
