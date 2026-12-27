//! **Le tableau d'un rendu** (fiche 277, chantier B) : la bande des rideaux a son propre rendu,
//! sur le tableau de l'autre espace ; le rendu de la scène dessine l'actif.

use super::Renderer;
use glucose_core::{store::Store, types::Board};

impl Renderer {
    /// Celui qu'on lui a désigné, sinon l'actif du document.
    pub fn cible<'a>(&self, store: &'a Store) -> Option<&'a Board> {
        match &self.tableau_cible {
            Some(id) => store.board(id),
            None => store.active_board(),
        }
    }

    /// **Remet les caches du rendu d'accord avec le document** : la part de `synchroniser_les_
    /// caches` qui ne regarde pas l'interface (la bande des rideaux, second rendu, s'en sert
    /// sans le rail).
    pub(super) fn remettre_d_accord(&mut self, store: &Store, ecran: (u32, u32)) {
        // Ce que les fils de fond ont fini entre deux images entre dans les caches ici, et
        // nulle part ailleurs : le rendu voit ensuite un cache qui ne bouge pas sous ses
        // pieds. Une récolte est une remise d'accord comme les trois autres, et c'est bien
        // ici qu'elle appartient.
        self.magasin.recolter();
        self.magasin
            .regler_la_vue_d_ensemble((store, self.cible(store)), ecran);
        // Ce que l'image d'avant n'a pas mis en page, ni écrit, s'oublie (P8 bis, fiche 104).
        self.mises_en_page.nouvelle_image();
        self.typography.nouvelle_image();
        self.sens_des_textes.nouvelle_image();
        crate::perf::stage("recolte");
        self.domain_tints.refresh(store, &self.theme);
        crate::perf::stage("teintes");
        self.itineraires.ouvrir_la_tranche();
        self.sync_spatial_index(store);
        crate::perf::stage("index");
    }

    /// **L'index range-t-il ce tableau tel qu'il est ?** La version ne le dit pas seule : un geste qui retire un nœud fait
    /// ranger l'index avant sa fin, et abandonné, il rend le document sans avancer la version (🐞 419). Rangé pendant un geste,
    /// l'index ne vaut que pendant lui.
    pub(super) fn l_index_est_d_accord(&self, store: &Store, board: &Board) -> bool {
        self.spatial_version == store.version
            && self.active_board_id == board.id
            && self
                .index_en_geste
                .is_none_or(|n| geste_ouvert(store) == Some(n))
    }
}

/// Le numéro du geste ouvert, s'il y en a un.
pub(super) fn geste_ouvert(store: &Store) -> Option<u64> {
    store.journal.en_cours().map(|g| g.0)
}
