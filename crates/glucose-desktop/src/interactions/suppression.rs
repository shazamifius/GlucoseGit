//! **Supprimer ce qui est choisi**, et le dire quand il y en a plusieurs (🐞 591).
//!
//! Un seul nœud qui disparaît se voit, et se tait. Plusieurs d'un coup, sous un pouce qui visait à côté, c'est un tableau qu'on
//! ne reconnaît plus : une ligne dit combien, et « Annuler » est à côté. Ce bouton ne défait que cette suppression-là : qu'on
//! annule, qu'on écrive ou qu'on change de tableau, et il s'en va.

use crate::app::GlucoseApp;
use crate::ui::toast::Toast;
use glucose_core::store::Sorte;

/// **La suppression que le message raconte** : le tableau, et son rang dans la pile d'annulation.
#[derive(Debug, Clone, PartialEq)]
pub struct Suppression {
    pub tableau: String,
    pub rang: u64,
}

/// « 4 textes supprimés » ; rien pour un seul, qui se voit.
fn en_mots(partis: &[Sorte]) -> Option<String> {
    let (premiere, autres) = partis.split_first()?;
    let quoi = match premiere {
        _ if autres.iter().any(|s| s != premiere) => "blocs supprimés",
        Sorte::Photo => "photos supprimées",
        Sorte::Texte => "textes supprimés",
        Sorte::PostIt => "post-it supprimés",
        Sorte::Membrane => "membranes supprimées",
        Sorte::Fleche => "flèches supprimées",
        Sorte::Dossier => "dossiers supprimés",
    };
    (!autres.is_empty()).then(|| format!("{} {quoi}", partis.len()))
}

impl GlucoseApp {
    /// Supprime la sélection entière.
    ///
    /// Un geste, un endroit : la touche `Suppr`, la barre d'action, la rangée et le menu appellent la même fonction. Deux
    /// chemins vers un même geste finissent toujours par diverger.
    pub(crate) fn delete_selection(&mut self) {
        // Une zone ou une case choisie se retire, si aucun nœud ne l'est : choisie, elle avait lâché les nœuds ; un nœud choisi l'a donc
        // été après elle, et c'est lui qu'on vise (🐞 627).
        let un_noeud = self.store.compte_de_la_selection() > 0;
        if !un_noeud && (self.retirer_la_zone_choisie() || self.retirer_la_case_choisie()) {
            return;
        }
        self.finir_de_choisir();
        // Ce qu'on y tapait part avec lui, et `Ctrl+Z` le rend.
        self.commit_editing();
        let tableau = self.store.project.active_board_id.clone();
        if !self.demander_avant_d_emporter(&tableau) {
            self.supprimer_et_le_dire(tableau);
        }
        self.sonder();
    }

    fn supprimer_et_le_dire(&mut self, tableau: String) {
        // Dans un canevas partagé, un geste n'entre dans ma pile qu'en partant.
        self.store.partager_les_gestes();
        let avant = self.store.sortes_choisies();
        let rang = self.store.rang_d_annulation() + 1;
        self.store.delete_selected(&tableau);
        self.store.partager_les_gestes();
        // Ce qui est parti pour de bon : un refus, un verrou en ont peut-être gardé.
        let partis = self.store.sortes_parties(&tableau, &avant);
        let (Some(dit), true) = (en_mots(&partis), self.store.rang_d_annulation() == rang) else {
            return;
        };
        // Son geste s'écrit avant son message, qui part au premier geste écrit ensuite.
        self.consigner();
        self.ui.suppression = Some(Suppression { tableau, rang });
        self.ui.current_toast = Some(Toast::a_annuler(dit));
    }

    /// **« Annuler », sur le message** : cette suppression-là, ou rien.
    pub(crate) fn annuler_la_suppression(&mut self) {
        // Un texte qu'on écrivait est un geste de plus : il s'écrit d'abord.
        self.commit_editing();
        if self.la_suppression_est_au_sommet() {
            self.annuler_un_geste();
        }
        self.ui.suppression = None;
    }

    /// Est-ce elle qu'un `Ctrl+Z` déferait, sur le tableau qu'on regarde ?
    fn la_suppression_est_au_sommet(&self) -> bool {
        (self.ui.suppression.as_ref()).is_some_and(|s| {
            s.tableau == self.store.active_board_id() && s.rang == self.store.rang_d_annulation()
        })
    }

    /// **Avant chaque image** : le message s'en va dès que son bouton ne tiendrait plus parole.
    pub(crate) fn tenir_la_suppression(&mut self) {
        if self.ui.suppression.is_some() && !self.la_suppression_est_au_sommet() {
            self.ui.oublier_la_suppression();
        }
    }
}

#[cfg(test)]
mod tests;
