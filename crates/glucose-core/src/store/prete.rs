//! **Un tableau du passé, prêté au présent** (🐞 404) : la Time Machine montre un tableau que le document n'a plus, et la main le
//! parcourt comme les autres.
//!
//! Il vit **à côté du projet**, comme la fenêtre des liens (LIEN-3) : rien ne l'écrit, rien ne l'enregistre, et le tableau qu'on
//! regardait au présent attend sous lui, sa caméra intacte.

use super::Store;
use crate::types::Board;

impl Store {
    /// **Ce tableau se regarde à la place de celui du document** ; `None` rend celui du document.
    pub fn preter_un_tableau(&mut self, tableau: Option<Board>) {
        if self.prete.is_some() || tableau.is_some() {
            self.clear_selection();
            self.prete = tableau;
        }
    }

    /// Le tableau prêté, s'il y en a un.
    pub fn tableau_prete(&self) -> Option<&Board> {
        self.prete.as_ref()
    }

    /// Ce qu'on regarde sans que le document l'ait : la fenêtre des liens, ou un tableau prêté.
    pub(super) fn passager(&self) -> Option<&Board> {
        let fenetre = self.fenetre_des_liens.as_ref().map(|f| &f.tableau);
        fenetre.or(self.prete.as_ref())
    }

    pub(super) fn passager_mut(&mut self) -> Option<&mut Board> {
        let fenetre = self.fenetre_des_liens.as_mut().map(|f| &mut f.tableau);
        fenetre.or(self.prete.as_mut())
    }
}
