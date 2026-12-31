//! **Ce qui attend une décision** : la frise chronologique, la barre d'action, les options de
//! flèche, le toast, le menu et la question — ce qui ne paraît que sur décision de l'utilisateur
//! (DECISION-1, fiche 59).
//!
//! Extrait de [`super::render_ui`], qui le posait avec la chrome permanente : les panneaux se
//! peignaient donc **par-dessus**, et la question du journal technique paraissait sous Ordonner
//! et Pomodoro, ses réponses cachées (un téléphone, le 07/10). Le clic, lui, descendait déjà
//! dans l'ordre juste (`interactions::mouse::handle_left_down`) : on voyait un panneau et on
//! touchait une question qu'on ne voyait pas. Le moteur de rendu pose désormais ce groupe
//! **après** les panneaux ([`crate::renderer::Renderer::poser_ce_qui_attend_une_decision`]),
//! sur les deux voies.

use super::{action_bar, context_menu, options_de_fleche, question, toast, UiState};
use crate::params::Pointer;
use crate::theme::Theme;
use crate::typography::Typography;
use glucose_core::store::Store;
use tiny_skia::{Color, PixmapMut, Rect};

/// **La part du groupe qu'on dessine** (fiche 708) : tout, voile compris ; ou, quand la carte pose le voile, ce qu'il assombrit, puis
/// ce qui passe devant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Tout,
    Derriere,
    Devant,
}

/// Ce qui est devant le voile.
#[derive(Clone, Copy, PartialEq)]
enum Devant {
    Question,
    /// Une feuille de l'interface neuve, au téléphone ; à la souris, un panneau n'assombrit rien.
    Feuille,
}

impl UiState {
    fn devant(&self) -> Option<Devant> {
        if self.question.is_some() {
            return Some(Devant::Question);
        }
        let menu = self.onglets.menu.as_ref();
        let feuille = self.context_menu_at.is_some() && self.neuve_etroite();
        (feuille && super::neuve::panneau::est_un_panneau(menu)).then_some(Devant::Feuille)
    }

    /// **Combien l'écran s'assombrit** derrière ce qui attend, de 0 à 1 ; rien si rien ne l'assombrit.
    pub fn voile(&self) -> Option<f32> {
        self.devant().map(|d| match d {
            Devant::Question => question::VOILE,
            Devant::Feuille => super::neuve::panneau_dessin::VOILE,
        })
    }

    /// Quelque chose de ce groupe est-il derrière le voile ?
    pub fn attend_derriere_le_voile(&self, store: &Store) -> bool {
        store.compte_de_la_selection() > 0 || !self.rien_que_des_barres_derriere()
    }

    /// **Y a-t-il quelque chose qui attend une décision ?** — la réunion des conditions de
    /// chaque dessin de ce groupe : une sélection (la barre d'action, et les options de flèche
    /// qui se posent sur elle), l'éditeur d'ancres, un message, un menu, une question, la roue —
    /// qui s'ouvre aussi sans rien de choisi, sur une couleur de l'interface (THEME-2).
    ///
    /// Sur la voie graphique, ce groupe se peint dans un tampon à lui, au-dessus de la chrome
    /// (CHROME-1), qu'il faut relever ligne à ligne : sans rien à décider — le cas ordinaire,
    /// pendant qu'on navigue —, on ne le peint ni ne le relève. Un dessin ajouté au groupe
    /// sans sa condition ici ne laisserait aucune trace : il ne paraîtrait pas, et l'épreuve
    /// `rien_a_decider_ne_dessine_rien` le dit.
    pub fn attend_une_decision(&self, store: &Store) -> bool {
        store.compte_de_la_selection() > 0 || !self.rien_que_des_barres()
    }

    /// Rien de ce groupe ne se montre, hors les barres d'une sélection.
    fn rien_que_des_barres(&self) -> bool {
        self.devant().is_none() && self.rien_que_des_barres_derriere()
    }

    /// Rien d'autre qu'elles derrière le voile, s'il y en a un.
    fn rien_que_des_barres_derriere(&self) -> bool {
        let devant = self.devant();
        let autre = self.frise.is_some()
            || self.zen
            || self.ancrage.is_some()
            || self.current_toast.is_some()
            || self.context_menu_at.is_some() && devant != Some(Devant::Feuille)
            || self.coller.is_some() && devant.is_none()
            || self.roue.is_some()
            || self.arrets.as_ref().is_some_and(super::arret::Vus::avertit);
        !autre
    }

    /// **Tout ce dont dépend l'image du groupe**, quand il ne montre que les barres d'une sélection (fiche 636) : la même
    /// valeur redonnerait les mêmes points, et rien ne se repeint. `None` : autre chose s'y montre, il se peint.
    pub fn image_des_barres(
        &self,
        store: &Store,
        (typo, theme): (&Typography, &Theme),
        (ecran, part): ((f32, f32), Part),
    ) -> Option<ImageDesBarres> {
        let seules = match part {
            Part::Derriere => self.rien_que_des_barres_derriere(),
            _ => self.rien_que_des_barres(),
        };
        seules.then(|| (Barres::placer(store, self, typo, ecran), theme.clone()))
    }

    /// **Le document dont la sélection porte des barres** ; aucun devant le passé, où elles ne se montrent pas.
    pub fn sous_les_barres<'a>(&self, store: &'a Store) -> Option<&'a Store> {
        (!self.au_passe).then_some(store)
    }
}

/// Ce que montrent les barres, et le thème qui les peint.
pub type ImageDesBarres = (Option<Barres>, Theme);

/// **Les barres d'une sélection, placées** : la barre d'action, les options de flèche, la couleur, le choix d'une page. Leur
/// dessin ne lit que cela et le thème : ce qui n'est pas ici ne peut pas s'y voir.
#[derive(Clone, Debug, PartialEq)]
pub struct Barres {
    action: Option<action_bar::ActionBar>,
    fleches: Option<options_de_fleche::OptionsDeFleche>,
    couleurs: Option<super::couleurs::BarreDeCouleur>,
    page: Option<super::choix_de_page::Barre>,
    scale: f32,
}

impl Barres {
    fn placer(store: &Store, ui: &UiState, typo: &Typography, ecran: (f32, f32)) -> Option<Self> {
        // Tout ce qu'elles offrent change le document : devant le passé, rien n'y marcherait.
        if ui.sans_interface() || ui.au_passe {
            return None;
        }
        let (visible, scale) = (ui.ecran_visible(ecran), ui.scale_factor);
        let mut action =
            action_bar::layout_action_bar(store, typo, (visible, scale), ui.origine_du_groupe);
        if let Some(barre) = &mut action {
            barre.dire_l_arme(crate::interactions::geste_de_photo::arme(store, ui));
        }
        let mut barres = Self {
            action,
            fleches: None,
            couleurs: None,
            page: None,
            scale,
        };
        // Pendant l'édition des ancres, sa fenêtre couvre tout : le moteur de rendu la pose
        // juste après (`poser_la_fenetre_d_ancrage`).
        if ui.ancrage.is_none() {
            barres.fleches =
                options_de_fleche::layout_options_de_fleche(store, typo, visible, scale);
            barres.couleurs = super::couleurs::layout_barre_de_couleur(store, typo, visible, scale);
            barres.page = super::choix_de_page::placer(store, ui, typo, ecran);
        }
        Some(barres)
    }

    fn dessiner(&self, pixmap: &mut PixmapMut, kit: (&Typography, &Theme)) {
        if let Some(b) = &self.action {
            action_bar::draw_action_bar(pixmap, b, kit, self.scale);
        }
        if let Some(b) = &self.fleches {
            options_de_fleche::draw_options_de_fleche(pixmap, b, kit, self.scale);
        }
        if let Some(b) = &self.couleurs {
            super::couleurs::draw_barre_de_couleur(pixmap, b, kit, self.scale);
        }
        if let Some(b) = &self.page {
            super::choix_de_page::dessiner(pixmap, b, kit, self.scale);
        }
    }
}

/// La barre d'action, les options de flèche et la barre de couleur — ce que la fenêtre des
/// ancres recouvre.
pub fn poser_les_barres(
    pixmap: &mut PixmapMut,
    store: &Store,
    ui: &UiState,
    (typo, theme): (&Typography, &Theme),
) {
    if ui.sans_interface() {
        return;
    }
    let (w, h) = (pixmap.width() as f32, pixmap.height() as f32);
    // La frise chronologique tient le bas ; les barres d'une sélection se posent au-dessus d'elle
    // (FRISE-1).
    if let Some(r) = &ui.frise {
        let placee = super::frise::placer(ui.ecran_du_systeme((w, h)), ui.scale());
        let fenetre = store.temporal_filter.unwrap_or(r.vue);
        super::frise::dessiner(pixmap, store, (r, fenetre), (typo, theme), &placee);
    }
    if let Some(barres) = Barres::placer(store, ui, typo, (w, h)) {
        barres.dessiner(pixmap, (typo, theme));
    }
    // La roue, au-dessus de la barre de couleur qu'elle prolonge (ROUE-1).
    if ui.au_passe || ui.ancrage.is_some() {
        return;
    }
    if let Some(roue) = &ui.roue {
        let visible = ui.ecran_visible((w, h));
        let lieu = (visible, ui.scale_factor);
        if let Some(sous) = super::roue::sous_la_roue(roue, store, typo, lieu) {
            let lieu = (visible.cotes(), ui.scale_factor);
            super::roue::draw_roue(pixmap, roue, sous, (typo, theme), lieu);
        }
    }
}

/// Le toast, le menu et la question — ce qui passe par-dessus tout, la fenêtre des ancres
/// comprise.
///
/// L'ordre entre les trois n'est pas libre : le toast doit rester lisible par-dessus la barre
/// d'action, le menu par-dessus tout puisqu'il attend qu'on choisisse, et la question
/// par-dessus le menu : ce qui est derrière attend sa réponse (QUESTION-1).
pub fn poser_les_reponses_attendues(
    pixmap: &mut PixmapMut,
    store: &Store,
    ui: &UiState,
    (typo, theme): (&Typography, &Theme),
    pointer: Pointer,
) {
    poser_une_part(pixmap, (store, ui), (typo, theme), pointer, Part::Tout);
}

/// Le même groupe, ou une part de lui ([`Part`]).
pub fn poser_une_part(
    pixmap: &mut PixmapMut,
    (store, ui): (&Store, &UiState),
    kit: (&Typography, &Theme),
    pointer: Pointer,
    part: Part,
) {
    if part != Part::Devant {
        poser_derriere(pixmap, (store, ui), kit, pointer);
    }
    if part == Part::Derriere {
        return;
    }
    if let Some(voile) = ui.voile().filter(|_| part == Part::Tout) {
        voiler(pixmap, voile);
    }
    let devant = ui.devant();
    if devant == Some(Devant::Feuille) {
        poser_le_menu(pixmap, (store, ui), kit, pointer);
    }
    if let Some((q, _)) = &ui.question {
        let ecran = (pixmap.width() as f32, pixmap.height() as f32);
        let ecran = ui.ecran_visible(ecran).cotes();
        let placee = question::placer(q, kit.0, ecran, ui.scale_factor);
        let ou = (pointer.x, pointer.y);
        question::dessiner(pixmap, &placee, kit, ou, ui.scale_factor);
    }
    // « Coller » vise un champ, celui d'une question compris : il passe devant elle.
    if devant.is_some() {
        poser_coller(pixmap, (store, ui), kit, pointer);
    }
}

/// Ce qui est derrière attend la réponse.
fn voiler(pixmap: &mut PixmapMut, voile: f32) {
    let (w, h) = (pixmap.width() as f32, pixmap.height() as f32);
    let noir = Color::from_rgba(0.0, 0.0, 0.0, voile).unwrap_or(Color::BLACK);
    if let Some(tout) = Rect::from_xywh(0.0, 0.0, w, h) {
        crate::renderer::scale::fill_crisp(pixmap, tout, noir);
    }
}

/// « Coller », au point où le doigt a tenu.
fn poser_coller(
    pixmap: &mut PixmapMut,
    (store, ui): (&Store, &UiState),
    kit: (&Typography, &Theme),
    pointer: Pointer,
) {
    if let Some((at, _)) = &ui.coller {
        let ouvert = (*at, Some(&super::onglets::MenuDesOnglets::Champ), true);
        dessiner_le_menu(pixmap, (ui, store), kit, ouvert, pointer);
    }
}

/// Le menu ouvert.
fn poser_le_menu(
    pixmap: &mut PixmapMut,
    (store, ui): (&Store, &UiState),
    kit: (&Typography, &Theme),
    pointer: Pointer,
) {
    if let Some(at) = ui.context_menu_at {
        let ouvert = (at, ui.onglets.menu.as_ref(), ui.menu_au_doigt);
        dessiner_le_menu(pixmap, (ui, store), kit, ouvert, pointer);
    }
}

fn poser_derriere(
    pixmap: &mut PixmapMut,
    (store, ui): (&Store, &UiState),
    (typo, theme): (&Typography, &Theme),
    pointer: Pointer,
) {
    let (w, h) = (pixmap.width() as f32, pixmap.height() as f32);
    let visible = ui.ecran_visible((w, h));
    super::arret::dessiner(pixmap, store, ui, (typo, theme));
    if let Some(ref t) = ui.current_toast {
        let bas = toast::bas_du_toast(ui.sous_les_barres(store), typo, (visible, ui.scale_factor));
        toast::render_toast(pixmap, t, typo, theme, visible, bas, ui.scale_factor);
    }
    if ui.zen {
        let main = (pointer.x, pointer.y);
        super::zen::dessiner(pixmap, ui, (typo, theme), ((w, h), main));
    }
    if ui.devant() != Some(Devant::Feuille) {
        poser_le_menu(pixmap, (store, ui), (typo, theme), pointer);
    }
    if ui.devant().is_none() {
        poser_coller(pixmap, (store, ui), (typo, theme), pointer);
    }
}

/// Ce menu contextuel, ouvert à ce point ; `doigt` : à la taille d'un doigt.
fn dessiner_le_menu(
    pixmap: &mut PixmapMut,
    (ui, store): (&UiState, &Store),
    (typo, theme): (&Typography, &Theme),
    (at, lequel, doigt): ((f32, f32), Option<&super::onglets::MenuDesOnglets>, bool),
    pointer: Pointer,
) {
    let (w, h) = (pixmap.width() as f32, pixmap.height() as f32);
    if let Some(p) = super::neuve::panneau::placer(store, ui, lequel, (w, h)) {
        let main = ((pointer.x, pointer.y), ui.scale());
        return super::neuve::panneau_dessin::dessiner(pixmap, &p, (typo, theme), main);
    }
    let Some(menu) = context_menu::layout_context_menu(
        store,
        (typo, ui),
        (at, lequel),
        (w, h),
        ui.scale_factor,
        doigt,
    ) else {
        return;
    };
    context_menu::draw_context_menu(
        pixmap,
        &menu,
        typo,
        theme,
        (pointer.x, pointer.y),
        ui.scale_factor,
    );
}

#[cfg(test)]
mod tests;
