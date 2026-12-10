//! **RIDEAU-2 — passer de la membrane à ses rideaux** (fiche 277, Mary) : un clic sur une languette
//! fait glisser l'écran vers le rideau ; celle du rideau ramène au focus de sa membrane, comme
//! `Échap`. Le rideau est un tableau (tranche 1) : y aller, c'est changer de tableau ; le
//! glissement part d'une vue décalée d'un écran vers la droite et vole jusqu'à la sienne.

use crate::app::collaborer::identite::{Identite, COULEURS};
use crate::app::GlucoseApp;
use glucose_core::curtain_model::CurtainOwner;
use glucose_core::types::Viewport;

impl GlucoseApp {
    /// **Ouvre ce rideau** : son tableau devient l'actif, l'écran glisse depuis la droite. Dans
    /// un rideau, on n'est en focus sur rien : la membrane est sur l'autre tableau — sans ce
    /// geste, le focus ne la perdrait qu'au bout de son délai, et le retour le retrouve.
    pub(crate) fn ouvrir_le_rideau(&mut self, tableau: &str) {
        self.sortir_de_la_membrane();
        self.store.set_active_board_id(tableau);
        let largeur = f64::from(self.taille_de_la_fenetre().0);
        self.glisser(largeur);
    }

    /// **Crée un rideau à la membrane du focus**, à soi (son nom et sa couleur sur cet
    /// appareil), et l'ouvre.
    pub(crate) fn creer_un_rideau(&mut self) {
        let Some(membrane) = self.focus.membrane().map(str::to_string) else {
            return;
        };
        let moi = Identite::la_sienne(&self.disque.identite);
        let [r, g, b] = COULEURS[moi.couleur % COULEURS.len()];
        let proprietaire = CurtainOwner {
            id: moi.nom.clone(),
            name: moi.nom,
            color: format!("#{r:02x}{g:02x}{b:02x}"),
        };
        let instant = crate::persist::now_millis();
        // La membrane du focus existe : le noyau ne refuse qu'une membrane absente.
        if let Ok(tableau) = self.store.creer_un_rideau(&membrane, proprietaire, instant) {
            self.ouvrir_le_rideau(&tableau);
        }
    }

    /// **Change le mode de la membrane du focus** (fiche 278, Mary) : minimisée ou étirée, en un
    /// geste annulable ; le noyau refuse de redevenir classique.
    pub(crate) fn changer_le_mode_du_focus(&mut self, vers: glucose_core::types::MembraneMode) {
        let Some(membrane) = self.focus.membrane().map(str::to_string) else {
            return;
        };
        // Le mode et la croissance d'une étirée : un seul geste, un seul `Ctrl+Z`.
        self.store.begin_live_edit();
        if self.store.changer_le_mode(&membrane, vers).is_ok() {
            let board = self.store.project.active_board_id.clone();
            self.etirer_la_membrane(&board, &membrane);
            self.sonder();
        }
        self.store.end_live_edit();
    }

    /// **Revient du rideau à sa membrane**, en focus — la languette, ou `Échap`. Rend vrai si
    /// l'on était dans un rideau.
    pub(crate) fn revenir_a_la_membrane(&mut self) -> bool {
        let actif = self.store.active_board().map(|b| b.id.clone());
        let Some((porteur, membrane)) = actif
            .and_then(|t| self.store.membrane_du_rideau(&t))
            .map(|(p, m)| (p.to_string(), m.to_string()))
        else {
            return false;
        };
        self.store.set_active_board_id(&porteur);
        // Le rideau part vers la droite : la membrane revient depuis la gauche.
        let largeur = f64::from(self.taille_de_la_fenetre().0);
        self.decaler_la_vue(-largeur);
        self.entrer_dans(&membrane);
        true
    }

    /// **Tire le bord de la bande** : la part suit la main, à l'écran seulement — le noyau ne la
    /// reçoit qu'au relâchement, que le geste soit un seul `Ctrl+Z`.
    pub(crate) fn suivre_la_bande(&mut self, x: f32) {
        let largeur = self.taille_de_la_fenetre().0;
        if let Some(r) = self.ui.rideaux.as_mut() {
            r.part = crate::ui::rideaux::part_au_curseur(x, largeur);
        }
    }

    /// **Lâche la bande** : la part tenue entre au noyau, en un geste. `true` si elle était tenue.
    pub(crate) fn relacher_la_bande(&mut self) -> bool {
        if !std::mem::take(&mut self.ui.bande_tenue) {
            return false;
        }
        if let Some((membrane, part)) =
            (self.ui.rideaux.as_ref()).and_then(|r| Some((r.membrane.clone()?, r.part)))
        {
            self.store
                .regler_la_part_des_rideaux(&membrane, f64::from(part));
        }
        true
    }

    /// Le glissement : la vue part décalée de `decalage` pixels et vole jusqu'à la sienne.
    fn glisser(&mut self, decalage: f64) {
        if let Some(cible) = self.decaler_la_vue(decalage) {
            self.vol.voler_vers(cible);
        }
    }

    /// Décale la vue du tableau actif de `decalage` pixels, et rend celle d'où elle partait — le
    /// vol y revient ; rien quand le système demande de réduire les animations.
    fn decaler_la_vue(&mut self, decalage: f64) -> Option<Viewport> {
        self.sonder();
        if crate::plateforme::mouvement::reduit() {
            return None;
        }
        let b = self.store.active_board()?;
        let (id, cible) = (b.id.clone(), b.viewport);
        let depart = Viewport {
            x: cible.x + decalage,
            ..cible
        };
        self.store.set_viewport(&id, depart);
        Some(cible)
    }

    /// **La languette sous la main a changé** (🐞 85) : sa bulle paraît, ou s'en va. Rien d'autre
    /// ne demande d'image quand la souris bouge seule ; la sonde ne repeint que la bulle.
    pub(crate) fn survoler_les_languettes(&self, avant: (f64, f64)) {
        let ecran = self.taille_de_la_fenetre();
        let sous = |(x, y): (f64, f64)| {
            let p = crate::params::Pointer {
                x: x as f32,
                y: y as f32,
            };
            crate::ui::rideaux::infobulle::survolee(&self.ui, ecran, p)
        };
        if sous(avant) != sous(self.mouse_pos) {
            self.sonder();
        }
    }
}

#[cfg(test)]
mod tests;
