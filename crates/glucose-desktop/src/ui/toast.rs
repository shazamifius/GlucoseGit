//! Le toast : le seul message que l'interface adresse à l'utilisateur.
//!
//! Il ne dit qu'une chose — **ce qui vient d'avoir lieu** — et le cliquet 2 en compte les
//! sites d'émission pour que cette règle ne se perde pas. Un bouton dont l'action n'existe
//! pas est absent ou grisé (fiche 05 § 5.4) ; il n'annonce jamais ce qu'il ne fait pas.

use super::outil::ActiveTool;
use super::question::Rangee;
use super::visible::Visible;
use crate::portee::Portee;
use crate::theme::Theme;
use crate::typography::{Face, TextStyle, Typography};
use glucose_core::store::mettre_en_ordre::Fait;
use glucose_core::store::Store;
use std::cell::Cell;
use std::time::{Duration, Instant};
use tiny_skia::{Color, Paint, PathBuilder, PixmapMut, Stroke, Transform};

pub struct Toast {
    pub message: String,
    /// **Son horloge part à sa première image, pas à sa naissance** (🐞 100) : un message né
    /// pendant que la fenêtre s'ouvre — un document de 105 Mo se lit avant qu'elle se montre —
    /// s'effaçait avant d'avoir été vu. Vide tant qu'aucune image ne l'a dessiné.
    pub montre_depuis: Cell<Option<Instant>>,
    pub vie: Vie,
    /// **Un message sur ses données** : bordé et écrit au jaune d'alerte,
    /// comme l'avertissement (`docs/style.md`, l'accent « alerte douce »).
    pub alerte: bool,
    /// **Un bouton dans le message.** « Revenir » (REVENIR-1, fiche 594) défait [`super::UiState::rangement`], jamais un autre
    /// geste venu depuis.
    pub bouton: Option<Bouton>,
}

/// **Ce qu'un message propose d'un appui.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bouton {
    /// Défaire le rangement qu'il raconte.
    Revenir,
    /// Remettre à sa place le document déplacé ou jeté (🐞 455).
    Remettre,
    /// Défaire la suppression qu'il raconte (🐞 591), et elle seule.
    Annuler,
}

impl Bouton {
    fn mot(self) -> &'static str {
        match self {
            Self::Revenir => "Revenir",
            Self::Remettre => "L'enregistrer ici de nouveau",
            Self::Annuler => "Annuler",
        }
    }
}

/// **Un rangement dont on peut revenir** : ce qu'il a fait, et son rang dans la pile d'annulation
/// ([`Store::rang_d_annulation`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ARevenir {
    pub rang: u64,
    pub fait: Fait,
    /// Ce qu'on regardait en rangeant : si on le voit encore, c'est autour de lui que tout revient.
    pub ancre: Option<String>,
}

/// Ce qu'un appui a trouvé sous lui quand un message à lire est tombé ([`super::UiState::un_geste`]).
#[derive(Debug, Clone, PartialEq)]
pub enum Trouve {
    /// Il était ailleurs : l'appui continue.
    Ailleurs,
    /// Sur le message : il le ferme, et ne va pas plus loin.
    Message,
    /// Sur son bouton.
    Bouton(Bouton),
}

/// **Combien de temps un message reste.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vie {
    /// Ce qui vient d'avoir lieu passe, le temps d'un coup d'œil (fiche 07 § 1).
    Passe(Duration),
    /// **Ce qui demande d'être lu reste jusqu'au geste suivant** : un clic, une touche, un doigt
    /// (« un message sur ses données ne part pas sur une minuterie »).
    /// Le temps de lire ses lettres (MOTEUR-1) était encore une durée devinée : il disparaît.
    JusquAuGeste,
    /// **Ce qui se dit pendant que l'écran va se figer** : entier dès sa première image, la seule, et là jusqu'à ce que le travail
    /// le retire.
    PendantUnTravail,
    /// **Le geste qu'un outil attend** (🐞 567) : là tant qu'il est en main, et, pour la flèche, tant
    /// qu'elle tient ou non son premier texte. La main passe à travers.
    TantQue(ActiveTool, bool),
}

/// Deux messages en un : une phrase finie est suivie de la suivante, un simple membre de phrase d'un point-virgule.
pub(super) fn a_la_suite(la: &str, msg: &str) -> String {
    let lien = match la.ends_with(['.', '!', '?', '…']) {
        true => "",
        false => " ;",
    };
    format!("{la}{lien} {msg}")
}

impl Toast {
    /// Temps de vie à l'écran (fiche 07 § 1, `TOAST_DURATION`).
    pub const DURATION_MS: u64 = 2400;
    /// Apparition (fiche 07 § 1, `TOAST_ANIM_IN`).
    pub const FADE_IN_MS: f32 = 180.0;
    /// Disparition. La référence retire son toast d'un coup ; un fondu est une extension.
    pub const FADE_OUT_MS: f32 = 400.0;

    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            montre_depuis: Cell::new(None),
            vie: Vie::Passe(Duration::from_millis(Self::DURATION_MS)),
            alerte: false,
            bouton: None,
        }
    }

    /// **Un message qui demande d'être lu** (MOTEUR-1) : il reste jusqu'au geste suivant.
    pub fn a_lire(message: impl Into<String>) -> Self {
        Self {
            vie: Vie::JusquAuGeste,
            ..Self::new(message)
        }
    }

    /// **Un rangement raconté, et le bouton qui le défait** : il reste tant que la main n'écrit rien, qu'elle ait le temps
    /// d'aller voir (fiche 602).
    pub fn a_revenir(message: impl Into<String>) -> Self {
        Self {
            bouton: Some(Bouton::Revenir),
            ..Self::a_lire(message)
        }
    }

    /// **Le document n'est plus à sa place** (🐞 455), et le bouton qui l'y remet : il reste jusqu'à ce qu'on y touche.
    pub fn a_remettre(message: impl Into<String>) -> Self {
        Self {
            bouton: Some(Bouton::Remettre),
            ..Self::alerte(message)
        }
    }

    /// **Plusieurs nœuds supprimés**, et le bouton qui les rend (🐞 591) : il reste tant que la main n'écrit rien.
    pub fn a_annuler(message: impl Into<String>) -> Self {
        Self {
            bouton: Some(Bouton::Annuler),
            ..Self::a_lire(message)
        }
    }

    /// **Un travail qui va figer l'écran** se dit d'abord : aucun geste ne le ferme, celui qui l'a posé le retire.
    pub fn pendant_un_travail(message: impl Into<String>) -> Self {
        Self {
            vie: Vie::PendantUnTravail,
            ..Self::new(message)
        }
    }

    /// **Un message sur ses données** : à lire, et au jaune d'alerte.
    pub fn alerte(message: impl Into<String>) -> Self {
        Self {
            alerte: true,
            ..Self::a_lire(message)
        }
    }

    /// Une image le dessine : son horloge part, si elle n'est pas déjà partie.
    pub fn montrer(&self) {
        if self.montre_depuis.get().is_none() {
            self.montre_depuis.set(Some(Instant::now()));
        }
    }

    /// Le temps passé à l'écran : rien tant qu'aucune image ne l'a dessiné.
    fn vu_depuis(&self) -> Option<Duration> {
        self.montre_depuis.get().map(|t| t.elapsed())
    }

    pub fn is_expired(&self) -> bool {
        match self.vie {
            Vie::Passe(duree) => self.vu_depuis().is_some_and(|d| d >= duree),
            Vie::JusquAuGeste | Vie::PendantUnTravail | Vie::TantQue(..) => false,
        }
    }

    /// **Un geste de la main l'a-t-il lu ?** Un message qui reste jusqu'au geste, et qu'une
    /// image a déjà montré : jamais celui qu'aucun œil n'a pu voir.
    pub fn tombe_au_geste(&self) -> bool {
        self.vie == Vie::JusquAuGeste && self.bouton.is_none() && self.montre_depuis.get().is_some()
    }

    /// Une image l'a montré, et il n'a pas fini.
    pub(crate) fn se_voit(&self) -> bool {
        self.montre_depuis.get().is_some() && !self.is_expired()
    }

    pub fn alpha(&self) -> f32 {
        let Some(vu) = self.vu_depuis() else {
            return 0.0; // aucune image ne l'a encore dessiné
        };
        if self.vie == Vie::PendantUnTravail {
            return 1.0;
        }
        let elapsed = vu.as_millis() as f32;
        let Vie::Passe(duree) = self.vie else {
            return (elapsed / Self::FADE_IN_MS).clamp(0.0, 1.0);
        };
        let total = duree.as_millis() as f32;
        if elapsed > total - Self::FADE_OUT_MS {
            ((total - elapsed) / Self::FADE_OUT_MS).clamp(0.0, 1.0)
        } else {
            (elapsed / Self::FADE_IN_MS).clamp(0.0, 1.0)
        }
    }

    /// Ce que le toast demande à la boucle : `Redraw` pendant un fondu, `Sleep(ms)` sur le
    /// plateau jusqu'au début du fondu sortant, `Gone` une fois expiré. La boucle n'a ainsi
    /// aucun chiffre à connaître — les siens, dupliqués, avaient déjà divergé une fois.
    pub fn repaint_need(&self) -> ToastRepaint {
        if self.is_expired() {
            return ToastRepaint::Gone;
        }
        let Some(vu) = self.vu_depuis() else {
            return ToastRepaint::Attend;
        };
        let elapsed = vu.as_millis() as f32;
        let Vie::Passe(duree) = self.vie else {
            return match elapsed < Self::FADE_IN_MS {
                true => ToastRepaint::Redraw,
                false => ToastRepaint::Tient,
            };
        };
        let total = duree.as_millis() as f32;
        let fade_out_at = total - Self::FADE_OUT_MS;
        if elapsed < Self::FADE_IN_MS || elapsed >= fade_out_at {
            ToastRepaint::Redraw
        } else {
            ToastRepaint::Sleep((fade_out_at - elapsed).ceil().max(1.0) as u64)
        }
    }
}

impl super::UiState {
    pub fn show_toast(&mut self, msg: impl Into<String>) {
        self.current_toast = Some(Toast::new(msg));
    }

    /// **Un message de plus, sans effacer celui qui est là** : au lancement, ses raccourcis et
    /// son thème peuvent avoir chacun une faute à dire, et un seul message s'affiche à la fois.
    pub fn ajouter_au_toast(&mut self, msg: impl Into<String>) {
        let msg = msg.into();
        match self.current_toast.take() {
            Some(la) => {
                self.current_toast = Some(Toast {
                    alerte: la.alerte,
                    ..Toast::a_lire(a_la_suite(&la.message, &msg))
                })
            }
            None => self.show_toast(msg),
        }
    }

    /// **Un message qui demande d'être lu**, plus long à l'écran (MOTEUR-1).
    pub fn show_toast_a_lire(&mut self, msg: impl Into<String>) {
        self.current_toast = Some(Toast::a_lire(msg));
    }

    /// Le message du toast affiché, s'il y en a un — ce que les tests lisent.
    #[cfg(test)]
    pub fn toast_message(&self) -> Option<&str> {
        self.current_toast.as_ref().map(|t| t.message.as_str())
    }

    /// **Un message sur ses données** : il reste jusqu'au geste, au
    /// jaune d'alerte.
    pub fn show_alerte(&mut self, msg: impl Into<String>) {
        self.current_toast = Some(Toast::alerte(msg));
    }

    /// Où se pose le message, tel qu'il se dessine.
    pub(crate) fn pose_du_message(
        &self,
        ecran: (f32, f32),
        store: &Store,
        typo: &Typography,
    ) -> Option<Pose> {
        let visible = self.ecran_visible(ecran);
        let sous = self.sous_les_barres(store);
        let bas = bas_du_toast(sous, typo, (visible, self.scale_factor));
        (self.current_toast.as_ref()).map(|t| t.placer(typo, (visible, bas), self.scale_factor))
    }

    /// **Un geste de la main** — un appui, une touche, un doigt : le message qui l'attendait,
    /// déjà vu, tombe. `appui` dit où la main appuie, et la taille de l'écran. Rend ce qu'elle a
    /// trouvé sous elle ; `None` s'il n'y avait rien à lire. Un message qui passe s'en va de lui-même : seul un appui
    /// sur lui le ferme avant (🐞 364, jamais jusqu'au canevas).
    pub fn un_geste(
        &mut self,
        appui: Option<((f32, f32), (f32, f32))>,
        store: &Store,
        typo: &Typography,
    ) -> Option<Trouve> {
        let t = self.current_toast.as_ref().filter(|t| t.se_voit())?;
        if matches!(t.vie, Vie::TantQue(..)) {
            return None;
        }
        let (sur_lui, sur_bouton) = appui.map_or((false, false), |((x, y), ecran)| {
            let Some(pose) = self.pose_du_message(ecran, store, typo) else {
                return (false, false);
            };
            // Un doigt vise un peu à côté d'une pilule de 36 points : autant de marge que le message en laisse au bord.
            let marge = 4.0 * crate::theme::clamp_ui_scale(self.scale_factor);
            let dans = |(gauche, haut, l, h): Rangee, m: f32| {
                (gauche..=gauche + l + m).contains(&x) && (haut - m..=haut + h + m).contains(&y)
            };
            let bouton = pose.bouton.is_some_and(|b| dans(b, marge));
            (dans(pose.pilule, 0.0), bouton)
        });
        // Un message qui passe ne tombe que si on le touche ; ce toucher s'arrête à lui.
        if !sur_lui && !sur_bouton && !t.tombe_au_geste() {
            return None;
        }
        let bouton = t.bouton.filter(|_| sur_bouton);
        self.current_toast = None;
        Some(match (bouton, sur_lui) {
            (Some(b), _) => Trouve::Bouton(b),
            (_, true) => Trouve::Message,
            _ => Trouve::Ailleurs,
        })
    }

    /// **Avant chaque image** : un message fini s'en va, et la place libre dit le geste qu'attend l'outil en main (🐞 567).
    pub fn tenir_le_message(&mut self) {
        let ici = (self.active_tool, self.depart.is_some());
        self.current_toast.take_if(|t| match t.vie {
            Vie::TantQue(outil, touche) => (outil, touche) != ici,
            _ => t.is_expired(),
        });
        if let (None, Some(consigne)) = (&self.current_toast, ici.0.consigne(ici.1)) {
            self.current_toast = Some(Toast {
                vie: Vie::TantQue(ici.0, ici.1),
                ..Toast::new(consigne)
            });
        }
    }

    /// **La main vient d'écrire** : elle a vu le rangement, ou la suppression, et l'accepte. Son message part ; « Défaire le
    /// rangement » reste.
    pub fn la_main_a_ecrit(&mut self) {
        self.current_toast
            .take_if(|t| t.bouton == Some(Bouton::Revenir));
        self.oublier_la_suppression();
    }

    /// La suppression ne se défait plus d'un appui : son message part.
    pub fn oublier_la_suppression(&mut self) {
        self.suppression = None;
        self.current_toast
            .take_if(|t| t.bouton == Some(Bouton::Annuler));
    }

    /// Le bouton d'un message ne vaut que sur le tableau qu'on regarde : ailleurs, il déferait ce qu'on ne voit pas.
    pub fn quitter_le_rangement(&mut self, tableau: &str) {
        let la = (self.rangement.as_ref()).is_some_and(|r| r.fait.tableau() == tableau);
        self.current_toast
            .take_if(|t| t.bouton == Some(Bouton::Revenir) && !la);
    }

    /// Plus rien dont revenir : ni l'entrée du menu, ni le bouton.
    pub fn oublier_le_rangement(&mut self) {
        self.rangement = None;
        self.current_toast
            .take_if(|t| t.bouton == Some(Bouton::Revenir));
    }
}

/// **Un message placé** : sa pilule, chaque ligne avec le haut de son texte, et la place de son bouton.
pub(crate) struct Pose {
    pub pilule: Rangee,
    pub lignes: Vec<(String, f32)>,
    pub bouton: Option<Rangee>,
}

impl Toast {
    /// Sa place à l'écran. Le bouton tient le bout droit de la pilule, sur toute sa hauteur ; le message se coupe plus tôt.
    pub(crate) fn placer(
        &self,
        typo: &Typography,
        (visible, bas): (Visible, f32),
        scale: f32,
    ) -> Pose {
        let s = crate::theme::clamp_ui_scale(scale);
        let large = self.bouton.map_or(0.0, |b| {
            typo.measure_text(b.mot(), 13.0 * s, Face::Bold).0 + 2.0 * 16.0 * s
        });
        let (pilule, lignes) =
            poser_les_lignes(&self.message, typo, (visible, bas), (scale, large));
        let (x, y, l, h) = pilule;
        let bouton = (large > 0.0).then_some((x + l - large, y, large, h));
        Pose {
            pilule,
            lignes,
            bouton,
        }
    }
}

/// Voir [`Toast::repaint_need`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastRepaint {
    /// Aucune image ne l'a encore dessiné : une seule image à demander, sans réveil à compter.
    Attend,
    /// Il reste jusqu'au geste : rien à redessiner, rien à attendre.
    Tient,
    Redraw,
    Sleep(u64),
    Gone,
}

/// Une couleur du thème, fondue par l'opacité du toast.
///
/// Jamais tout à fait nulle tant que le toast est là : un octet d'alpha à zéro ne se
/// distingue pas d'un toast absent, et le fondu sauterait sur sa dernière image.
fn fondue(couleur: Color, alpha: f32) -> Color {
    Color::from_rgba8(
        (couleur.red() * 255.0) as u8,
        (couleur.green() * 255.0) as u8,
        (couleur.blue() * 255.0) as u8,
        ((couleur.alpha() * alpha * 255.0) as u8).max(1),
    )
}

/// La pilule du toast : un rectangle dont les bouts sont des demi-cercles.
pub(crate) fn pilule(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.quad_to(x + w, y, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.quad_to(x + w, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.quad_to(x, y + h, x, y + h - r);
    pb.line_to(x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.finish()
}

/// **Où se pose le bas du toast** : à sa place, près du bord — ou au-dessus des barres d'une
/// sélection, qu'il recouvrait (🐞 36). Ce qui ne fait que passer ne déplace pas ce qui reste
/// ([`super::bas`]). `sous` : le document dont la sélection porte des barres ([`super::UiState::sous_les_barres`]).
pub(crate) fn bas_du_toast(
    sous: Option<&Store>,
    typo: &Typography,
    (visible, scale): (Visible, f32),
) -> f32 {
    let s = crate::theme::clamp_ui_scale(scale);
    match sous.and_then(|store| super::couleurs::sommet_des_barres(store, typo, (visible, scale))) {
        Some(sommet) => sommet - super::bas::AU_DESSUS * s,
        None => visible.h - visible.au_dessus - 28.0 * s,
    }
}

/// **Le toast, placé** : sa pilule, et chaque ligne avec le haut de son texte. Posé comme une
/// barre ([`super::bas::poser`]) : centré sur l'écran visible, son bas sur `bas` — et au-dessus de
/// la mini-carte quand il la rencontrerait (🐞 124 : au téléphone, le message la cachait ; un
/// message ne cache jamais un outil, et ce qui ne fait que passer ne déplace pas ce qui reste).
///
/// Une ligne tant qu'elle tient — au bureau, rien ne change. Plus large que l'écran moins ses
/// marges, le message se **coupe en lignes** (WRAP-1) au lieu de sortir de l'écran : sur un
/// téléphone de 360 points, « Glucose reçoit les images et les liens : ce partage n'en porte
/// aucun » en fait 450 (fiche 56).
///
/// `bouton` : la largeur gardée au bout droit, zéro sans bouton.
fn poser_les_lignes(
    message: &str,
    typo: &Typography,
    (visible, bas): (Visible, f32),
    (scale, bouton): (f32, f32),
) -> (Rangee, Vec<(String, f32)>) {
    let w = visible.w;
    let s = crate::theme::clamp_ui_scale(scale);
    let (corps, pad_x, une_ligne) = (13.0 * s, 20.0 * s, 36.0 * s);
    let largeur_max = (w - 2.0 * (16.0 * s + pad_x) - bouton).max(corps);
    let style = (corps, Face::Regular);
    let lignes = super::mise_en_lignes::lignes(typo, message, style, largeur_max);
    let pas = corps * 1.4;
    let large = lignes
        .iter()
        .map(|l| typo.measure_text(l, corps, Face::Regular).0)
        .fold(0.0f32, f32::max);
    let (toast_w, toast_h) = (
        large + 2.0 * pad_x + bouton,
        une_ligne + (lignes.len().max(1) - 1) as f32 * pas,
    );
    let (toast_x, toast_y) = super::bas::poser(visible, s, (toast_w, toast_h), bas);
    let haut = toast_y + (une_ligne - corps) / 2.0;
    let (lignes, _) = super::mise_en_lignes::superposer(lignes, haut, pas);
    ((toast_x, toast_y, toast_w, toast_h), lignes)
}

pub fn render_toast(
    pixmap: &mut PixmapMut,
    toast: &Toast,
    typo: &Typography,
    theme: &Theme,
    visible: Visible,
    bas: f32,
    scale: f32,
) {
    toast.montrer();
    let alpha = toast.alpha();
    if alpha <= 0.01 {
        return;
    }
    let s = crate::theme::clamp_ui_scale(scale);
    let pose = toast.placer(typo, (visible, bas), scale);
    let (toast_x, toast_y, toast_w, toast_h) = pose.pilule;

    // L'alerte : bordée et écrite au jaune, sur le fond de la chrome (l'avertissement).
    let (bord, encre) = match toast.alerte {
        true => (theme.accent_primary, theme.accent_primary),
        false => (theme.toast_border, theme.toast_text),
    };
    if let Some(path) = pilule(toast_x, toast_y, toast_w, toast_h, 18.0 * s) {
        let mut bg_paint = Paint::default();
        bg_paint.set_color(fondue(theme.toast_bg, alpha));
        pixmap.remplir(
            &path,
            &bg_paint,
            tiny_skia::FillRule::Winding,
            Transform::identity(),
        );
        let mut border_paint = Paint::default();
        border_paint.set_color(fondue(bord, alpha));
        let stroke = Stroke {
            width: 1.0 * s,
            ..Default::default()
        };
        pixmap.tracer(&path, &border_paint, &stroke, Transform::identity());
    }

    if let (Some(place), Some(bouton)) = (pose.bouton, toast.bouton) {
        dessiner_le_bouton(
            pixmap,
            (place, bouton.mot()),
            typo,
            (fondue(bord, alpha), fondue(encre, alpha)),
            s,
        );
    }
    for (ligne, haut) in &pose.lignes {
        typo.draw_text(
            pixmap,
            ligne,
            toast_x + 20.0 * s,
            *haut,
            TextStyle {
                size: 13.0 * s,
                color: fondue(encre, alpha),
                face: Face::Regular,
            },
        );
    }
}

/// Son mot, en gras, un trait entre le message et lui.
fn dessiner_le_bouton(
    pixmap: &mut PixmapMut,
    ((x, y, _, h), mot): (Rangee, &str),
    typo: &Typography,
    (bord, encre): (Color, Color),
    s: f32,
) {
    let mut trait_fin = PathBuilder::new();
    trait_fin.move_to(x, y);
    trait_fin.line_to(x, y + h);
    if let Some(chemin) = trait_fin.finish() {
        let mut encre_du_trait = Paint::default();
        encre_du_trait.set_color(bord);
        let stroke = Stroke {
            width: 1.0 * s,
            ..Default::default()
        };
        pixmap.tracer(&chemin, &encre_du_trait, &stroke, Transform::identity());
    }
    let style = TextStyle {
        size: 13.0 * s,
        color: encre,
        face: Face::Bold,
    };
    typo.draw_text(pixmap, mot, x + 16.0 * s, y + (h - 13.0 * s) / 2.0, style);
}

#[cfg(test)]
pub(crate) fn placer_le_toast(
    message: &str,
    typo: &Typography,
    ou: (Visible, f32),
    scale: f32,
) -> (Rangee, Vec<(String, f32)>) {
    poser_les_lignes(message, typo, ou, (scale, 0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **Au bureau, une ligne, comme toujours** ; **au téléphone, le message se coupe** et
    /// chaque ligne tient dans l'écran, marges comprises (fiche 56).
    #[test]
    fn test_moteur_1_un_message_a_lire_reste_jusqu_au_geste() {
        let t = Toast::a_lire("x".repeat(400));
        t.montre_depuis
            .set(Some(Instant::now() - Duration::from_secs(3600)));
        assert!(
            !t.is_expired(),
            "une heure à l'écran, et toujours là : aucune minuterie"
        );
        assert_eq!(t.repaint_need(), ToastRepaint::Tient, "rien à redessiner");
        assert!(t.tombe_au_geste(), "vu : le geste suivant le lit");
        assert!(
            !Toast::a_lire("x").tombe_au_geste(),
            "aucune image ne l'a montré"
        );
        assert!(
            !Toast::new("x").tombe_au_geste(),
            "ce qui passe ne tombe pas au geste"
        );
        assert!(Toast::alerte("x").alerte && !Toast::a_lire("x").alerte);
    }

    #[test]
    fn test_le_toast_se_coupe_plutot_que_de_sortir_de_l_ecran() {
        let typo = Typography::new();
        let message = "Glucose reçoit les images et les liens : ce partage n'en porte aucun";
        let (pilule, lignes) = placer_le_toast(
            message,
            &typo,
            (Visible::nu((1440.0, 900.0)), 900.0 - 28.0),
            1.0,
        );
        assert_eq!(lignes.len(), 1, "au bureau, une ligne");
        assert_eq!(
            (pilule.1, pilule.3),
            (900.0 - 64.0, 36.0),
            "à sa place de toujours"
        );

        let ecran = (720.0, 1600.0);
        let ((x, _, w, _), lignes) =
            placer_le_toast(message, &typo, (Visible::nu(ecran), ecran.1), 2.0);
        assert!(lignes.len() >= 2, "au téléphone, le message se coupe");
        assert!(
            x >= 32.0 && x + w <= ecran.0 - 32.0,
            "la pilule tient dans l'écran"
        );
        for (ligne, _) in &lignes {
            let (lw, _) = typo.measure_text(ligne, 26.0, Face::Regular);
            assert!(
                x + 40.0 + lw <= x + w + 0.5,
                "« {ligne} » déborde de la pilule"
            );
        }
    }

    /// **Un message ne laisse pas un guillemet seul au bout d'une ligne** (WRAP-1), à aucune largeur d'écran, et rien ne se perd :
    /// la même coupe que les questions. Un nombre dont les tranches sont déjà liées reste entier.
    #[test]
    fn test_wrap_1_le_message_garde_ses_guillemets_avec_leurs_mots() {
        let typo = Typography::new();
        let message =
            "Retour à l'état de « Projet », de 12\u{a0}000 blocs : tout est dans « Time Machine ».";
        let mut coupes = std::collections::HashSet::new();
        for largeur in 200..900 {
            let ecran = Visible::nu((largeur as f32, 900.0));
            let (_, lignes) = placer_le_toast(message, &typo, (ecran, 872.0), 1.0);
            let lignes: Vec<String> = lignes.into_iter().map(|(l, _)| l).collect();
            for l in &lignes {
                assert!(!l.ends_with('«'), "{largeur} : {l}");
                assert!(!l.starts_with(['»', ':']), "{largeur} : {l}");
                assert!(
                    !l.ends_with("12") && !l.starts_with("000"),
                    "{largeur} : {l}"
                );
            }
            assert_eq!(
                lignes.join(" "),
                message.replace('\u{a0}', " "),
                "{largeur}"
            );
            coupes.insert(lignes.len());
        }
        assert!(coupes.len() > 2, "le message se coupe de plusieurs façons");
    }

    /// **REVENIR-1 — le bouton tient dans la pilule, et la pilule dans l'écran**, au bureau comme au téléphone ; le message ne
    /// passe jamais sous lui.
    #[test]
    fn toast_594_le_bouton_tient_dans_l_ecran() {
        let typo = Typography::new();
        let toasts = [
            Toast::a_revenir("35 fils rangés, 349 nœuds déplacés sur ce tableau"),
            Toast::a_remettre("« Carnet » n'est plus à sa place : il a été déplacé, ou jeté"),
        ];
        let ecrans = [((1440.0, 900.0), 1.0), ((720.0, 1600.0), 2.0)];
        for (toast, (ecran, echelle)) in (toasts.iter()).flat_map(|t| ecrans.map(|e| (t, e))) {
            let pose = toast.placer(&typo, (Visible::nu(ecran), ecran.1), echelle);
            let (x, y, l, h) = pose.pilule;
            let (bx, by, bl, bh) = pose.bouton.expect("un bouton");
            assert!(
                x >= 16.0 * echelle && x + l <= ecran.0 - 16.0 * echelle,
                "{ecran:?}"
            );
            assert!(
                (bx + bl - x - l).abs() < 0.01 && by == y && bh == h,
                "{ecran:?}"
            );
            for (ligne, _) in &pose.lignes {
                let large = typo.measure_text(ligne, 13.0 * echelle, Face::Regular).0;
                assert!(
                    x + 20.0 * echelle + large <= bx,
                    "« {ligne} » passe sous le bouton"
                );
            }
        }
        assert!(Toast::a_lire("x")
            .placer(&typo, (Visible::nu((1440.0, 900.0)), 900.0), 1.0)
            .bouton
            .is_none());
    }

    /// Vu au téléphone : « … tes documents. ; « Carnet 2 » est rangé ».
    #[test]
    fn test_un_message_de_plus_suit_une_phrase_finie_sans_point_virgule() {
        assert_eq!(a_la_suite("Rangé.", "Rangé aussi."), "Rangé. Rangé aussi.");
        assert_eq!(a_la_suite("Bienvenue !", "Rangé."), "Bienvenue ! Rangé.");
        assert_eq!(a_la_suite("un thème", "un preset"), "un thème ; un preset");
    }

    /// **🐞 124 — au téléphone, le message ne cache plus la mini-carte** : sur l'écran du sien
    /// (1080 × 2400 à 2,75), un message de deux lignes la croisait ; il monte au-dessus d'elle.
    /// Au bureau, la place de toujours (l'épreuve d'au-dessus).
    #[test]
    fn bug_124_au_telephone_le_message_ne_cache_pas_la_mini_carte() {
        let typo = Typography::new();
        let (ecran, echelle) = ((1080.0, 2400.0), 2.75);
        let s = crate::theme::clamp_ui_scale(echelle);
        let message = "Ton travail non enregistré est revenu. « Enregistrer » (menu) pour lui \
                       donner un nom.";
        let bas = ecran.1 - 28.0 * s;
        let ((x, y, w, h), lignes) =
            placer_le_toast(message, &typo, (Visible::nu(ecran), bas), echelle);
        assert!(
            lignes.len() >= 2,
            "il se coupe, et s'élargit vers les bords"
        );
        let (mx, my, mw, mh) =
            crate::ui::minimap::emprise(Visible::nu(ecran), s).expect("la carte");
        let croise = x < mx + mw && x + w > mx && y < my + mh && y + h > my;
        assert!(
            !croise,
            "le message ({x}, {y}, {w}, {h}) cache la mini-carte"
        );
        assert!(y + h <= my, "il est au-dessus d'elle");
    }
}

#[cfg(test)]
mod horloge_tests;
