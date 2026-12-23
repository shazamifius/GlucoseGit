//! **« Garder ses photos dans le document »** (fiche 504) : le noyau fait du miroir un dossier du
//! document ([`glucose_core::store::Garde`]) ; ici, ses photos deviennent siennes, et s'écrivent.

use crate::app::GlucoseApp;
use crate::persist::objets::Objets;
use glucose_core::store::Store;

/// **S'offre-t-il ?** On sait où lire au moins une photo de ce miroir : un dossier posé par un autre
/// appareil n'a pas ses octets ici, et le geste le délierait sans rien garder. Scellée, elle compte
/// aussi : après un `Ctrl+Z`, le geste s'offre encore (fiche 507).
pub(crate) fn peut_garder(store: &Store, objets: &Objets) -> bool {
    let photos = store.photos_a_garder();
    photos.iter().any(|src| objets.source(src).is_some())
}

impl GlucoseApp {
    /// Le geste s'écrit d'abord, les octets ensuite : coupé entre les deux, l'ouverture scelle ce qui
    /// attend encore.
    pub(crate) fn garder_les_photos(&mut self) {
        let Some(garde) = self.store.garder_les_photos() else {
            return;
        };
        for src in &garde.photos {
            self.disque.objets.faire_entrer(src);
        }
        self.consigner();
        self.sceller_ce_qui_attend();
        let mut m = format!(
            "« {} » : {} photo(s) dans le document",
            garde.nom,
            garde.photos.len()
        );
        if garde.sous_dossiers > 0 {
            m.push_str(&format!(
                " ; {} sous-dossier(s) restent sur le disque",
                garde.sous_dossiers
            ));
        }
        self.dire_le_depot(m + " — Ctrl+Z pour le relier au disque");
        self.sonder();
    }
}
