//! **RIDEAU-2 — passer de la membrane à ses rideaux** (fiche 277) : un clic sur une languette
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
        // Celui que le noyau reconnaît pour mes rideaux (🐞 145) : le rideau créé est le mien, et
        // se montre — même si le fichier de l'identité a changé depuis sous un autre Glucose.
        let nom = self.store.proprietaire.clone().unwrap_or(moi.nom);
        let proprietaire = CurtainOwner {
            id: nom.clone(),
            name: nom,
            color: format!("#{r:02x}{g:02x}{b:02x}"),
        };
        let instant = crate::persist::now_millis();
        // La membrane du focus existe : le noyau ne refuse qu'une membrane absente.
        if let Ok(tableau) = self.store.creer_un_rideau(&membrane, proprietaire, instant) {
            self.ouvrir_le_rideau(&tableau);
        }
    }

    /// Le rideau qu'on regarde, s'il en est un : `(tableau de sa membrane, sa membrane)`.
    pub(crate) fn rideau_regarde(&self) -> Option<(String, String)> {
        let actif = &self.store.project.active_board_id;
        (self.store.membrane_du_rideau(actif)).map(|(p, m)| (p.to_string(), m.to_string()))
    }

    /// **Un `Ctrl+Z` qui fait quitter le rideau rend le focus de sa membrane** — son « + » défait :
    /// on revient là où on l'avait créé, pas sur le tableau entier (fiche 277).
    pub(crate) fn rendre_le_focus_quitte(&mut self, avant: Option<(String, String)>) {
        let Some((porteur, membrane)) = avant else {
            return;
        };
        if self.store.project.active_board_id == porteur {
            self.entrer_dans(&membrane);
        }
    }

    /// Les tableaux des rideaux montrables de la membrane du focus (🐞 145).
    pub(crate) fn rideaux_du_focus(&self) -> Vec<String> {
        let Some(m) = self.focus.membrane() else {
            return Vec::new();
        };
        (self.store.rideaux_montrables(m).iter())
            .filter_map(|c| c.board_id.clone())
            .collect()
    }

    /// **Un `Ctrl+Y` qui rend un rideau de la membrane du focus l'ouvre**, comme son « + » l'avait
    /// ouvert : le miroir de [`Self::rendre_le_focus_quitte`], d'un coup, sans glisser.
    pub(crate) fn rouvrir_le_rideau_rendu(&mut self, avant: &[String]) {
        let la = self.rideaux_du_focus();
        // Autant qu'avant : l'un d'eux s'est ouvert aux autres ou refermé, sous un nom neuf ; aucun n'est rendu.
        if la.len() <= avant.len() {
            return;
        }
        let Some(rendu) = la.into_iter().find(|t| !avant.contains(t)) else {
            return;
        };
        self.sortir_de_la_membrane();
        self.store.set_active_board_id(&rendu);
    }

    /// **Change le mode de la membrane du focus** (fiche 278) : minimisée ou étirée, en un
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
    /// reçoit qu'au relâchement. Chaque pas demande son image
    /// (🐞 109) : sans elle, rien ne se repeignait avant le relâchement, et la bande sautait d'un
    /// coup à la place lâchée.
    pub(crate) fn suivre_la_bande(&mut self, x: f32) {
        let largeur = self.taille_de_la_fenetre().0;
        let part = crate::ui::rideaux::part_au_curseur(x, largeur);
        let Some(r) = self.ui.rideaux.as_mut() else {
            return;
        };
        if r.part != part {
            r.part = part;
            self.sonder();
        }
    }

    /// **Lâche la bande** : la part tenue est retenue ici, et s'écrit avec la vue. `true` si elle était tenue.
    pub(crate) fn relacher_la_bande(&mut self) -> bool {
        if !std::mem::take(&mut self.ui.bande_tenue) {
            return false;
        }
        if let Some((membrane, part)) =
            (self.ui.rideaux.as_ref()).and_then(|r| Some((r.membrane.clone()?, r.part)))
        {
            if (self.store).regler_la_part_des_rideaux(&membrane, f64::from(part)) {
                self.garder_la_vue();
            }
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
    /// vol y revient ; rien quand Glucose a adopté le mouvement réduit du système. Le sien, jamais
    /// le réglage du système lui-même : il est à tout le processus, et un focus le relit (🐞 134,
    /// fiche 368 : sur les machines Mac et Windows de la CI, il dit oui).
    fn decaler_la_vue(&mut self, decalage: f64) -> Option<Viewport> {
        self.sonder();
        if self.renderer.magasin.mouvement_reduit() {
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

mod partager;
pub(crate) mod reprendre;

#[cfg(test)]
pub(crate) mod partager_tests;
#[cfg(test)]
mod tests;
