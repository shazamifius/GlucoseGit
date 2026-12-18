//! **La ligne de la mise à jour** (🐞 189, fiche 423 § 6) : au bout de la rangée des onglets, à
//! gauche du témoin du partage, ce qu'il doit savoir de sa version — une plus récente existe et
//! n'est pas installée, ou la vérification a échoué, et pourquoi.
//!
//! La question « Installer / Plus tard » ne passe qu'une fois ; la ligne, elle, reste : « Plus
//! tard » ne la retire pas, seule l'installation la retire — ou, pour un échec, la première
//! vérification réussie. Au toucher, elle fait ce qu'elle dit : rouvrir la question, ou réessayer.
//! Une seule ligne, dans le code commun : l'ordinateur et le téléphone la voient pareille.

use super::UiState;
use crate::mise_a_jour::cycle::Cause;
use crate::mise_a_jour::Proposition;
use crate::renderer::scale::fill_crisp;
use crate::theme::Theme;
use crate::typography::{Face, TextStyle, Typography};
use tiny_skia::{PixmapMut, Rect};

/// Ce que la ligne dit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ligne {
    /// Une version plus récente existe et n'est pas installée : la toucher rouvre la question.
    Proposee(Proposition),
    /// Il a dit oui : elle se télécharge. La toucher ne ferait rien : elle n'est pas un bouton.
    EnCours(Proposition),
    /// La vérification a échoué, pour cette cause : la toucher réessaie.
    Injoignable(Cause),
    /// Il a touché « réessayer » : la vérification court.
    Verifie,
}

impl Ligne {
    /// **Ses mots** — la cause en mots, jamais « impossible » seul : hors réseau, un téléphone
    /// l'est souvent, et la ligne le dit sans alarme.
    pub fn texte(&self) -> String {
        let [long, _] = self.formes();
        long
    }

    /// **Sa forme longue, puis sa forme courte** — celle d'un téléphone debout, où le témoin
    /// d'une synchro coupée prend déjà la moitié de la rangée.
    fn formes(&self) -> [String; 2] {
        match self {
            Self::Proposee(p) => [
                format!("Glucose {} disponible · installer", p.version),
                format!("installer Glucose {}", p.version),
            ],
            Self::EnCours(p) => [
                format!("Glucose {} : téléchargement…", p.version),
                "téléchargement…".into(),
            ],
            Self::Verifie => ["mise à jour : vérification…".into(), "vérification…".into()],
            Self::Injoignable(cause) => {
                let [long, court] = mots(*cause);
                [
                    format!("mise à jour : {long} · réessayer"),
                    format!("{court} · réessayer"),
                ]
            }
        }
    }

    /// Un bouton n'apparaît que s'il fait quelque chose.
    pub fn touchable(&self) -> bool {
        !matches!(self, Self::EnCours(_) | Self::Verifie)
    }

    /// La proposition qu'elle porte, s'il y en a une.
    pub fn proposition(&self) -> Option<&Proposition> {
        match self {
            Self::Proposee(p) | Self::EnCours(p) => Some(p),
            Self::Injoignable(_) | Self::Verifie => None,
        }
    }
}

/// **Une cause en mots**, longs puis courts — une seule fonction les dit toutes.
fn mots(cause: Cause) -> [String; 2] {
    let pareils = |m: &str| [m.to_string(), m.to_string()];
    match cause {
        Cause::Reseau => pareils("pas de réseau"),
        Cause::Serveur(code) => [
            format!("le serveur répond {code}"),
            format!("serveur {code}"),
        ],
        Cause::Contenu => pareils("réponse illisible"),
        Cause::Signature => pareils("signature refusée"),
        Cause::Disque => pareils("écriture refusée"),
        Cause::Android => pareils("refusée par Android"),
    }
}

/// **Où elle se pose** : son texte, à droite contre le témoin du partage (ou le bord), et sa
/// boîte — `[x, y, largeur, hauteur]`, celle du dessin et celle du toucher (loi L4).
fn place(ui: &UiState, typo: &Typography, largeur: f32) -> Option<(String, f32, [f32; 4])> {
    let [long, court] = ui.mise_a_jour.as_ref()?.formes();
    let (s, y, h) = (ui.scale(), ui.topbar_height(), ui.tabs_height());
    let fin = super::bande::bord_du_temoin(ui, typo, largeur);
    let x_de = |texte: &str| {
        let mot = typo.measure_text(texte, super::onglets::CORPS * s, Face::Regular);
        fin - 12.0 * s - mot.0
    };
    let x_long = x_de(&long);
    let (texte, x) = if x_long >= 10.0 * s {
        (long, x_long)
    } else {
        let x = x_de(&court);
        (court, x)
    };
    let gauche = (x - 10.0 * s).max(0.0);
    Some((texte, x, [gauche, y, fin - gauche, h - 1.0]))
}

/// **Sa boîte**, pour le toucher et pour Windows qui doit la laisser au clic.
pub fn boite(ui: &UiState, typo: &Typography, largeur: f32) -> Option<[f32; 4]> {
    place(ui, typo, largeur).map(|(_, _, b)| b)
}

/// **Le toucher tombe-t-il sur elle, et fait-elle quelque chose ?**
pub fn sous(ui: &UiState, typo: &Typography, largeur: f32, (x, y): (f32, f32)) -> bool {
    let touchable = ui.mise_a_jour.as_ref().is_some_and(Ligne::touchable);
    let dedans = boite(ui, typo, largeur)
        .is_some_and(|[bx, by, bw, bh]| x >= bx && x < bx + bw && y >= by && y < by + bh);
    touchable && dedans
}

/// **La dessine** : son fond couvre un onglet qui irait jusque-là, elle se lit toujours ; un
/// bouton est souligné.
pub fn dessiner(
    pixmap: &mut PixmapMut,
    ui: &UiState,
    typo: &Typography,
    theme: &Theme,
    largeur: f32,
) {
    let (Some((texte, x, [gx, gy, gw, gh])), Some(ligne)) =
        (place(ui, typo, largeur), ui.mise_a_jour.as_ref())
    else {
        return;
    };
    if let Some(fond) = Rect::from_xywh(gx, gy, gw, gh) {
        fill_crisp(pixmap, fond, theme.bg_canvas);
    }
    let couleur = match ligne {
        Ligne::Proposee(_) => theme.text_primary,
        Ligne::EnCours(_) | Ligne::Injoignable(_) | Ligne::Verifie => theme.text_muted,
    };
    let s = ui.scale();
    let corps = super::onglets::CORPS * s;
    let style = TextStyle {
        size: corps,
        color: couleur,
        face: Face::Regular,
    };
    typo.draw_text(pixmap, &texte, x, gy + 10.0 * s, style);
    if ligne.touchable() {
        let largeur_du_mot = typo.measure_text(&texte, corps, Face::Regular).0;
        let sous_le_mot = gy + 10.0 * s + corps + 2.0 * s;
        if let Some(trait_) = Rect::from_xywh(x, sous_le_mot, largeur_du_mot, s.max(1.0)) {
            fill_crisp(pixmap, trait_, couleur);
        }
    }
}

#[cfg(test)]
#[path = "ligne_de_mise_a_jour/tests.rs"]
pub(crate) mod tests;
