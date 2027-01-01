//! **Là où un geste a demandé de poser**, gardé jusqu'à ce que la chose arrive.
//!
//! Un collage, une image du web, un fichier choisi, une photo partagée au téléphone : tout cela arrive après
//! son geste, parfois de plusieurs secondes. Entre les deux, on change d'onglet, on déplace la membrane, on
//! ouvre un autre document : l'endroit, lui, est celui du geste.
//!
//! # Un seul type, et une seule façon de s'en servir
//!
//! [`Endroit`] retient tout : le document, le tableau, la membrane sous le point, et le point. Il se prend **au
//! geste** ([`GlucoseApp::endroit`]), et ne s'ouvre que par [`GlucoseApp::poser_a`], qui donne le tableau et le
//! point d'aujourd'hui — la membrane a pu bouger, le point la suit — ou dit pourquoi rien ne se pose. Il n'y a
//! pas de repli : ce qui a perdu sa place ne va pas ailleurs, il se redemande.
//!
//! Sur un tableau qu'on ne regarde plus, ce qui se pose ne se choisit pas : `Suppr` effacerait un nœud qu'on ne
//! voit pas, et ce qu'on avait choisi ici serait perdu.

use crate::app::GlucoseApp;
use glucose_core::fixed::Fx;
use glucose_core::store::noms_de_tableaux::est_d_ici;

/// Un point du monde, en virgule fixe : un endroit se compare, dans une question ou une demande.
type Point = (Fx, Fx);

/// **L'endroit d'un geste.** Ses champs ne se lisent pas : voir [`GlucoseApp::poser_a`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endroit {
    /// Deux documents peuvent donner le même nom à leurs tableaux.
    document: u64,
    board: String,
    /// La membrane qui recevait le point, et où était son coin.
    membrane: Option<(String, Point)>,
    point: Point,
}

/// **Pourquoi un endroit ne se rejoint plus** : ce que l'écran en dit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Perdu {
    Document,
    Tableau,
    Membrane,
    Lecteur,
    /// Le rideau s'est ouvert aux autres : ce qu'on y avait demandé seul ne part pas sans avoir été compté.
    Ouvert,
    /// Un rideau qui ne s'écrit pas d'ici : le noyau dit à qui il est.
    Rideau,
}

impl Perdu {
    pub(crate) fn dit(self) -> &'static str {
        match self {
            Perdu::Document => "Arrivé après le changement de document : rien n'est posé",
            Perdu::Tableau => "Le tableau où tu l'avais demandé n'existe plus : rien n'est posé",
            Perdu::Membrane => "La membrane où tu l'avais demandé n'existe plus : rien n'est posé",
            Perdu::Lecteur => "Ton code ne fait que regarder ce document : rien n'est posé",
            Perdu::Ouvert => "Ce rideau s'est ouvert aux autres entre-temps : rien n'est posé",
            Perdu::Rideau => "Ce rideau ne s'écrit pas d'ici en ce moment : rien n'est posé",
        }
    }
}

fn fixe((x, y): (f64, f64)) -> Point {
    (Fx::from_f64(x), Fx::from_f64(y))
}

impl GlucoseApp {
    /// **L'endroit de ce geste** : ce point du tableau qu'on regarde.
    pub(crate) fn endroit(&self, point: (f64, f64)) -> Endroit {
        self.endroit_sur(self.store.active_board_id(), point)
    }

    /// Ce point de ce tableau, tel qu'il est maintenant.
    pub(crate) fn endroit_sur(&self, board: &str, point: (f64, f64)) -> Endroit {
        let membrane = self.store.membrane_sous_le_point(board, point);
        Endroit {
            document: self.depot.document,
            board: board.to_string(),
            membrane: membrane.map(|(id, coin)| (id, fixe(coin))),
            point: fixe(point),
        }
    }

    /// **Pose à cet endroit** : `poser` reçoit le tableau et le point d'aujourd'hui. Rien, et l'écran dit pourquoi,
    /// s'il ne se rejoint plus.
    pub(crate) fn poser_a<T>(
        &mut self,
        endroit: &Endroit,
        poser: impl FnOnce(&mut Self, &str, (f64, f64)) -> T,
    ) -> Option<T> {
        let (board, point) = match self.rejoindre(endroit) {
            Ok(place) => place,
            Err(Perdu::Rideau)
                if self
                    .store
                    .refuse_un_geste_sur(&self.nom_du_tableau(endroit)) =>
            {
                self.sonder();
                return None;
            }
            Err(perdu) => {
                self.dire_ce_qui_manque(perdu.dit().to_string());
                return None;
            }
        };
        let choisis = (
            self.store.selected_image_ids.clone(),
            self.store.selected_annotation_ids.clone(),
        );
        let fait = poser(self, &board, point);
        if !self.est_ici(endroit) {
            self.store.selected_image_ids = choisis.0;
            self.store.selected_annotation_ids = choisis.1;
        }
        Some(fait)
    }

    /// **Le tableau et le point où poser maintenant** — ou pourquoi rien ne se pose.
    pub(crate) fn rejoindre(&self, endroit: &Endroit) -> Result<(String, (f64, f64)), Perdu> {
        if endroit.document != self.depot.document {
            return Err(Perdu::Document);
        }
        let board = self.nom_du_tableau(endroit);
        if board != endroit.board && !est_d_ici(&board) {
            return Err(Perdu::Ouvert);
        }
        if self.store.board(&board).is_none() {
            return Err(Perdu::Tableau);
        }
        let (mut x, mut y) = endroit.point;
        if let Some((id, (gauche, haut))) = &endroit.membrane {
            let coin = self.store.coin_de_la_membrane(&board, id);
            let (g, h) = fixe(coin.ok_or(Perdu::Membrane)?);
            (x, y) = (x + (g - *gauche), y + (h - *haut));
        }
        if self.store.lecteur() {
            return Err(Perdu::Lecteur);
        }
        if self.store.lecteur_de(&board) {
            return Err(Perdu::Rideau);
        }
        Ok((board, (x.to_f64(), y.to_f64())))
    }

    /// Le tableau d'un endroit, sous le nom qu'il porte aujourd'hui : un rideau en change quand il s'ouvre ou se reprend.
    fn nom_du_tableau(&self, endroit: &Endroit) -> String {
        (self.store.nom_d_aujourd_hui(&endroit.board)).unwrap_or_else(|| endroit.board.clone())
    }

    /// L'endroit est-il sur le tableau qu'on regarde ?
    pub(crate) fn est_ici(&self, endroit: &Endroit) -> bool {
        endroit.document == self.depot.document
            && self.nom_du_tableau(endroit) == self.store.active_board_id()
    }
}

#[cfg(test)]
#[path = "endroit_tests.rs"]
mod tests;
