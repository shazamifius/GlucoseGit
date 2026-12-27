//! **Le nom d'un bouton muet, et sa touche** (fiche 523) : quand la souris s'arrête sur une icône sans mot, une bulle
//! le dit dessous. Un outil ne se devine pas à son dessin, et sa touche ne se découvrait nulle part.
//!
//! La souris qui traverse la barre pour aller ailleurs ne fait rien paraître. Un clic fait taire la bulle : on sait
//! déjà ce qu'on vient de choisir. Au doigt, il n'y a pas de survol : tenir l'icône le dit (`interactions/toucher/bouton.rs`), et
//! le rail écrit déjà les noms.
//!
//! **Deux mots presque pareils disent ce qui les sépare** (fiche 587) : « Ranger » et « Trier », même écrits dans la barre.

use super::boutons::TopbarButtonDef;
use super::rideaux::infobulle::peindre;
use super::{UiAction, UiState};
use crate::commandes::dire::raccourci_a_montrer;
use crate::commandes::Commande;
use crate::params::Pointer;
use crate::theme::Theme;
use crate::typography::Typography;
use glucose_core::report::Melange;
use std::time::{Duration, Instant};
use tiny_skia::Pixmap;

/// Le temps qu'une souris reste posée avant qu'on lui réponde. Nombre de ressenti (essayé : 400 ms).
pub const ATTENTE: Duration = Duration::from_millis(400);

/// L'air entre le bouton et sa bulle, en points.
const ECART: f32 = 6.0;

/// Le bouton muet sous la souris, et ce qu'on en a dit.
#[derive(Default)]
pub struct NomDuBouton {
    sous: Option<Bouton>,
    dit: bool,
    tu: bool,
    cache: Option<Bulle>,
}

struct Bouton {
    action: UiAction,
    nom: &'static str,
    /// Sa boîte à l'écran.
    boite: (f32, f32, f32, f32),
    /// Le dernier mouvement de la souris sur lui.
    depuis: Instant,
}

struct Bulle {
    cle: (String, u32, u64),
    pixmap: std::rc::Rc<Pixmap>,
    origine: (f32, f32),
    dessins: u64,
}

impl NomDuBouton {
    /// **La souris a bougé** : `sous`, le bouton muet qu'elle survole. Rend si l'image change.
    pub fn suivre(&mut self, sous: Option<&TopbarButtonDef>, maintenant: Instant) -> bool {
        let avant = self.montre().map(|b| b.nom);
        match (sous, &mut self.sous) {
            (Some(b), Some(ici)) if b.action == ici.action => ici.depuis = maintenant,
            (Some(b), _) => {
                self.sous = Some(Bouton {
                    action: b.action.clone(),
                    nom: precision(&b.action).unwrap_or(b.nom),
                    boite: (b.x, b.y, b.w, b.h),
                    depuis: maintenant,
                });
                self.tu = false;
            }
            (None, _) => (self.sous, self.dit) = (None, false),
        }
        self.montre().map(|b| b.nom) != avant
    }

    /// Le bouton dont la bulle est à l'écran.
    fn montre(&self) -> Option<&Bouton> {
        self.sous.as_ref().filter(|_| self.dit && !self.tu)
    }

    /// **Combien de temps encore avant de parler** : rien s'il n'y a rien à dire ; zéro, c'est maintenant.
    pub fn attente(&self, maintenant: Instant) -> Option<Duration> {
        let b = self.sous.as_ref().filter(|_| !self.dit && !self.tu)?;
        Some(ATTENTE.saturating_sub(maintenant.saturating_duration_since(b.depuis)))
    }

    /// La souris s'est arrêtée assez longtemps.
    pub fn parler(&mut self) {
        self.dit = true;
    }

    /// Un doigt tient ce bouton : son nom, tout de suite.
    pub fn dire(&mut self, b: &TopbarButtonDef) {
        self.suivre(None, Instant::now());
        self.suivre(Some(b), Instant::now());
        self.parler();
    }

    /// Un clic, une touche : plus un mot sur ce bouton. Rend si l'image change.
    pub fn taire(&mut self) -> bool {
        let montrait = self.montre().is_some();
        (self.tu, self.dit) = (true, false);
        montrait
    }

    /// Ce que dit la bulle à l'écran — pour les épreuves.
    #[cfg(test)]
    pub(crate) fn dite(&self) -> Option<&'static str> {
        self.montre().map(|b| b.nom)
    }
}

/// Ce que range un bouton dont le mot ressemble à celui d'un autre.
fn precision(action: &UiAction) -> Option<&'static str> {
    match action {
        UiAction::Ranger => Some("Ranger les discussions et les membranes"),
        UiAction::Organize => Some("Trier les images"),
        _ => None,
    }
}

/// **Le bouton qui a quelque chose à dire sous ce point**, dans la barre du haut : sans mot, ou dont le mot ne suffit pas.
pub fn muet_sous(
    ui: &UiState,
    typo: &Typography,
    (largeur, images): (f32, usize),
    p: Pointer,
) -> Option<TopbarButtonDef> {
    if ui.sans_interface() || ui.question.is_some() || ui.context_menu_at.is_some() {
        return None;
    }
    let barre = super::bande::la_barre(largeur, ui, typo, images);
    (barre.buttons.into_iter())
        .find(|b| p.x >= b.x && p.x < b.x + b.w && p.y >= b.y && p.y < b.y + b.h)
        .filter(|b| b.label.is_empty() || precision(&b.action).is_some())
}

/// La commande d'un bouton, s'il en a une que le clavier connaît.
fn commande(action: &UiAction) -> Option<Commande> {
    match action {
        UiAction::SelectTool(outil) => Some(Commande::Outil(*outil)),
        UiAction::AddImages => Some(Commande::ImporterDesImages),
        UiAction::ToggleTimeMachine => Some(Commande::TimeMachine),
        UiAction::ExportMenu => Some(Commande::Exporter),
        _ => None,
    }
}

/// **Tient la bulle à jour** : dessinée quand le bouton change, posée sous lui, dans l'écran.
pub(in crate::ui) fn tenir(ui: &mut UiState, typo: &Typography, theme: &Theme, ecran: (f32, f32)) {
    let s = ui.scale();
    let Some(b) = ui.nom_du_bouton.montre() else {
        ui.nom_du_bouton.cache = None;
        return;
    };
    let (nom, (bx, by, bw, bh)) = (b.nom, b.boite);
    let accord = commande(&b.action)
        .and_then(|c| raccourci_a_montrer(&ui.clavier, c))
        .map(|a| format!("touche {a}"));
    let touche = accord.unwrap_or_default();
    let cle = (format!("{nom}{touche}{bx}"), s.to_bits(), theme.empreinte());
    let cache = &mut ui.nom_du_bouton.cache;
    if cache.as_ref().is_some_and(|c| c.cle == cle) {
        return;
    }
    let Some(pixmap) = peindre((nom, &touche), s, (typo, theme)) else {
        return;
    };
    let x = bx + (bw - pixmap.width() as f32) / 2.0;
    let x = x.min(ecran.0 - pixmap.width() as f32).max(0.0).round();
    let dessins = cache.as_ref().map_or(0, |c| c.dessins) + 1;
    *cache = Some(Bulle {
        cle,
        pixmap: std::rc::Rc::new(pixmap),
        origine: (x, (by + bh + ECART * s).round()),
        dessins,
    });
}

/// Ce que la bulle donne à poser.
pub(in crate::ui) fn morceau(ui: &UiState) -> Option<super::chrome::Morceau<'_>> {
    let c = ui.nom_du_bouton.cache.as_ref()?;
    Some(super::chrome::Morceau::Tampon {
        nom: "nom-du-bouton",
        dessins: c.dessins,
        pixmap: &c.pixmap,
        origine: c.origine,
        melange: Melange::Composer,
        opacite: 1.0,
    })
}
