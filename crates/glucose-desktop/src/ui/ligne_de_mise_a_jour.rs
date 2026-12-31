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
        let [long, ..] = self.formes();
        long
    }

    /// **Ses formes, de la plus longue à la plus courte** : la courte, celle d'un téléphone debout, où le témoin
    /// d'une synchro coupée prend déjà la moitié de la rangée ; puis un signe, pour ce qu'il doit toujours pouvoir toucher ou
    /// suivre — une version à installer, celle qui arrive. Le reste n'en a pas : vide, il se tait (🐞 490).
    fn formes(&self) -> [String; 3] {
        match self {
            Self::Proposee(p) => [
                format!("Glucose {} disponible · installer", p.version),
                format!("installer Glucose {}", p.version),
                "↑".into(),
            ],
            Self::EnCours(p) => [
                format!("Glucose {} : téléchargement…", p.version),
                "téléchargement…".into(),
                "↓".into(),
            ],
            Self::Verifie => [
                "mise à jour : vérification…".into(),
                "vérification…".into(),
                String::new(),
            ],
            Self::Injoignable(cause) => {
                let [long, court] = mots(*cause);
                [
                    format!("mise à jour : {long} · réessayer"),
                    format!("{court} · réessayer"),
                    String::new(),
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

/// **Elle, telle qu'elle se pose** : ses mots, où ils commencent, et sa boîte — `[x, y, largeur, hauteur]`, celle du dessin
/// et celle du toucher (loi L4).
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub texte: String,
    x: f32,
    pub boite: [f32; 4],
}

impl Place {
    /// Ce texte, à droite contre `fin` — le bord du témoin du partage, ou celui de la fenêtre.
    fn de(texte: String, ui: &UiState, typo: &Typography, fin: f32) -> Self {
        let (s, y, h) = (ui.scale(), ui.topbar_height(), ui.tabs_height());
        let mot = typo.measure_text(&texte, super::onglets::CORPS * s, Face::Regular);
        let x = fin - 12.0 * s - mot.0;
        // Un signe seul se contente de moins : quatre points de marge en trop cachaient un onglet au téléphone (🐞 490).
        let marge = if un_signe(&texte) { 6.0 } else { 10.0 };
        let gauche = (x - marge * s).max(0.0);
        let boite = [gauche, y, fin - gauche, h - 1.0];
        Self { texte, x, boite }
    }

    /// **Le toucher tombe-t-il sur elle ?**
    pub fn sous(&self, (x, y): (f32, f32)) -> bool {
        let [bx, by, bw, bh] = self.boite;
        x >= bx && x < bx + bw && y >= by && y < by + bh
    }
}

/// Est-ce la forme la plus courte, celle qui reste toujours ?
fn un_signe(texte: &str) -> bool {
    texte.chars().nth(1).is_none()
}

/// **La plus longue de ses formes qui ne coûte aucun onglet** — `coute` dit si la rangée, arrêtée là, en cache ou en coupe
/// un. Aucune ne tient : son signe, si elle en a un, sinon rien (🐞 490).
pub fn placer(
    ui: &UiState,
    typo: &Typography,
    fin: f32,
    coute: impl Fn(f32) -> bool,
) -> Option<Place> {
    // La bande étroite de l'interface neuve n'en a pas la place : un point près du nom, et la ligne dans son menu.
    let ligne = ui.mise_a_jour.as_ref().filter(|_| !ui.neuve_etroite());
    let formes = ligne?.formes();
    let mut places = formes
        .into_iter()
        .filter(|f| !f.is_empty())
        .map(|f| Place::de(f, ui, typo, fin));
    places.find(|p| un_signe(&p.texte) || (p.x >= 10.0 * ui.scale() && !coute(p.boite[0])))
}

/// **La dessine** : son fond couvre un onglet qui irait jusque-là, elle se lit toujours ; un
/// bouton est souligné.
pub fn dessiner(
    pixmap: &mut PixmapMut,
    (ui, typo, theme): (&UiState, &Typography, &Theme),
    place: Option<&Place>,
) {
    let (Some(Place { texte, x, boite }), Some(ligne)) = (place, ui.mise_a_jour.as_ref()) else {
        return;
    };
    let (x, [gx, gy, gw, gh]) = (*x, *boite);
    if let Some(fond) = Rect::from_xywh(gx, gy, gw, gh).filter(|_| ui.neuve.is_none()) {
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
    typo.draw_text(pixmap, texte, x, gy + 10.0 * s, style);
    if ligne.touchable() {
        let largeur_du_mot = typo.measure_text(texte, corps, Face::Regular).0;
        let sous_le_mot = gy + 10.0 * s + corps + 2.0 * s;
        if let Some(trait_) = Rect::from_xywh(x, sous_le_mot, largeur_du_mot, s.max(1.0)) {
            fill_crisp(pixmap, trait_, couleur);
        }
    }
}

#[cfg(test)]
#[path = "ligne_de_mise_a_jour/tests.rs"]
pub(crate) mod tests;
