//! **La salle refuse que j'écrive** : ce que mes lettres en route deviennent.

use crate::store::Store;

impl Store {
    /// **La salle refuse que j'écrive** : « ce code ne fait que lire ». Elle ne nomme pas la lettre, mais ce refus vaut pour toutes :
    /// aucune de celles qui attendent ne sera numérotée. Ce Glucose devient lecteur, et rien ne part plus.
    ///
    /// Ce qui attendait ne se défait pas geste par geste : elle seule sait ce qu'elle a reçu. On y revient en lecteur, et elle
    /// l'emporte partout ([`Store::revenir_dans_la_salle`], 🐞 398).
    pub fn la_salle_refuse_d_ecrire(&mut self) {
        // Ce qu'elle a numéroté avant de refuser est arrivé avant.
        self.appliquer_les_arrivees();
        if let Some(p) = self.partage.as_mut() {
            p.ecrivain = false;
            p.sortants.clear();
        }
    }
}
