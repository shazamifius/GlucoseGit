//! **Les cases du storyboard** (STORYBOARD-1, fiche 64), au premier rang du monde, juste
//! après les zones : sous les membranes et sous les images qu'on y pose.
//!
//! Le dessin de Glucose Tauri (`StoryboardLayer.ts`), à la mesure près : un cadre, son bord, une
//! bande de description de quarante unités, le numéro en gras dans un badge, la description
//! coupée à la largeur — leurs couleurs dans le thème ([`CouleursDuStoryboard`]), qui en a aussi
//! le négatif pour une planche claire (fiche 205).
//!
//! **Une différence, voulue** : Tauri posait le badge dans le coin du cadre. Une case y était
//! toujours vide — son image n'était jamais écrite —, et le badge ne cachait rien. Ici, une
//! image posée dans une case s'y ajuste et couvre son cadre : le numéro passe dans la bande,
//! devant la description — là où Boords et Storyboarder écrivent le numéro d'un plan.
//!
//! Comme les zones : le corps — des rectangles unis — en **une seule liste** sur la grille de
//! pixels, que le processeur remplit et que la carte pose au même rang ; les textes dans la
//! couche du dessous, sur les deux voies ; la case choisie, son contour et sa croix, dans la
//! couche du dessus — ce sont des prises, pas du contenu.

use super::zone::{rgba, Boite, Rectangle};
use crate::params::ViewPass;
use crate::renderer::pass::Clip;
use crate::renderer::scale::{on_pixel_grid, WorldScale};
use crate::renderer::suite;
use crate::renderer::surface::{Pixels, Surface};
use crate::renderer::wrap::wrap_paragraph;
use crate::renderer::PaintKit;
use crate::theme::CouleursDuStoryboard;
use crate::typography::{Face, TextStyle, Typography};
use glucose_core::store::storyboard::DESCRIPTION;
use glucose_core::store::Store;
use glucose_core::types::{PlaceDuNumero, StoryboardPanel, Texte};
use tiny_skia::{Color, PixmapMut, Rect};

/// Le badge du numéro et la marge, en unités du monde (Tauri : 24 × 18, à 4 du bord).
const BADGE_TAILLE: (f32, f32) = (24.0, 18.0);
const MARGE: f32 = 4.0;
/// Le corps du numéro et de la description.
const CORPS: f32 = 10.0;
/// Le côté de la croix d'une case choisie et sa marge, en pixels d'écran — ceux des zones.
const CROIX: (f32, f32) = (18.0, 6.0);

/// La hauteur d'une rangée de la bande, en unités du monde.
const RANGEE: f32 = DESCRIPTION as f32;

/// **Une case visible** : la case, la boîte de son cadre à l'écran, son numéro et où il s'écrit
/// — par la loi de son storyboard (fiche 206) —, les champs montrés sous elle, le rang et le nom
/// de chacun, et la hauteur de sa bande en unités du monde (fiche 209).
struct Visible<'a> {
    case: &'a StoryboardPanel,
    boite: Boite,
    numero: String,
    place: PlaceDuNumero,
    champs: Vec<(usize, &'a str)>,
    bande: f32,
}

/// **Les cases du tableau actif qui tombent dans l'écran**, avec la boîte de leur cadre.
fn visibles<'a>(
    store: &'a Store,
    pass: ViewPass<'_>,
    (largeur, hauteur): (f32, f32),
) -> Vec<Visible<'a>> {
    let Some(board) = pass.board else {
        return Vec::new();
    };
    let scale = pass.echelle();
    let clip = Clip::nouveau((largeur, hauteur), pass.header_h, scale);
    store
        .toutes_les_cases(&board.id)
        .iter()
        .filter_map(|case| {
            let (sx, sy) = pass.vp.vers_l_ecran((case.x, case.y));
            let boite = (
                sx as f32,
                sy as f32,
                scale.world(case.width as f32),
                scale.world(case.height as f32),
            );
            let storyboard = store.storyboard(&board.id, &case.storyboard);
            let bande = board.bande_de_la_case(case) as f32;
            let entiere = (boite.0, boite.1, boite.2, boite.3 + scale.world(bande));
            if clip.rejects(entiere.0, entiere.1, entiere.2, entiere.3) {
                return None;
            }
            let champs = storyboard.map_or_else(Vec::new, |s| {
                s.textes_sous_les_cases()
                    .filter_map(|t| match t {
                        Texte::Champ(rang) => Some((rang, s.champs[rang].nom.as_str())),
                        Texte::Description => None,
                    })
                    .collect()
            });
            Some(Visible {
                case,
                boite,
                numero: store.numero_de_la_case(&board.id, case),
                place: storyboard.map_or_else(Default::default, |s| s.place_du_numero),
                champs,
                bande,
            })
        })
        .collect()
}

/// **Le badge du numéro, à l'écran** : dans la bande, ou dans le coin du cadre ; assez large
/// pour son numéro — « 12 » tient dans les 24 de Tauri, « 2.12 » l'élargit (fiche 206). La seule
/// géométrie, que le fond du badge et son numéro lisent.
fn badge(typo: &Typography, v: &Visible<'_>, scale: WorldScale) -> Boite {
    let (x, y, _, h) = v.boite;
    let un = |l: f32| scale.world(l);
    let mesure = typo.measure_text(&v.numero, CORPS, Face::Bold).0;
    let largeur = (mesure + 2.0 * MARGE).max(BADGE_TAILLE.0);
    let haut = match v.place {
        PlaceDuNumero::Bande => y + h + un(MARGE),
        PlaceDuNumero::Coin => y + un(MARGE),
    };
    (x + un(MARGE), haut, un(largeur), un(BADGE_TAILLE.1))
}

/// Le numéro, centré dans son badge.
fn ecrire_le_numero(p: &mut impl Surface, (bx, by, bw, bh): Boite, numero: &str, style: TextStyle) {
    let (nw, _) = p.typographie().measure_text(numero, style.size, Face::Bold);
    p.ecrire(
        (bx + (bw - nw) / 2.0, by + (bh - style.size) / 2.0),
        numero,
        style,
    );
}

/// **Les rectangles des cases visibles**, dans l'ordre où ils se peignent : par case, le cadre,
/// son bord, la bande, le badge.
pub(crate) fn rectangles(
    (store, couleurs, typo): (&Store, &CouleursDuStoryboard, &Typography),
    pass: ViewPass<'_>,
    ecran: (f32, f32),
) -> Vec<Rectangle> {
    let scale = pass.echelle();
    let mut liste = Vec::new();
    let mut poser = |(x, y, w, h): Boite, couleur: Color| {
        if let Some(rect) = Rect::from_xywh(x, y, w, h).and_then(on_pixel_grid) {
            liste.push(Rectangle { rect, couleur });
        }
    };
    for v in visibles(store, pass, ecran) {
        let (x, y, w, h) = v.boite;
        let un = |l: f32| scale.world(l);
        poser((x, y, w, h), couleurs.cadre);
        // Le bord, centré sur le cadre comme un trait de Tauri, d'un pixel au moins.
        let e = un(1.0).max(1.0);
        let bord = couleurs.bord;
        poser((x - e / 2.0, y - e / 2.0, w + e, e), bord);
        poser((x - e / 2.0, y + h - e / 2.0, w + e, e), bord);
        poser((x - e / 2.0, y + e / 2.0, e, h - e), bord);
        poser((x + w - e / 2.0, y + e / 2.0, e, h - e), bord);
        poser(
            (x, y + h + e / 2.0, w, un(v.bande) - e / 2.0),
            couleurs.bande,
        );
        // Entre deux rangées, un filet du bord : chaque champ se lit à part (fiche 209).
        for k in 1..=v.champs.len() {
            poser((x, y + h + un(RANGEE) * k as f32 - e / 2.0, w, e), bord);
        }
        // Dans le coin, le badge passe sur l'image : il se pose avec elle ([`numeros_au_coin`]).
        if v.place == PlaceDuNumero::Bande {
            poser(badge(typo, &v, scale), couleurs.badge);
        }
    }
    liste
}

/// **Le numéro et la description des cases visibles**, dans leur bande. Rend vrai si une case
/// en a reçu.
pub(super) fn ecrire_les_textes(
    kit: PaintKit<'_>,
    pixmap: &mut PixmapMut,
    store: &Store,
    pass: ViewPass<'_>,
) -> bool {
    let ecran = (pixmap.width() as f32, pixmap.height() as f32);
    let mut pixels = Pixels {
        pixmap,
        typographie: kit.typography,
    };
    textes(&mut pixels, (store, &kit.theme.storyboard, pass), ecran)
}

/// **Les textes des cases, sur n'importe quel peintre** — le canevas, ou le SVG d'un export
/// (P5, fiche 70) —, à toute distance : de loin, le canevas les peint du gris de leur encre
/// (GRIS-2, fiche 96). Rend vrai si une case en a reçu.
pub(super) fn textes(
    p: &mut impl Surface,
    (store, couleurs, pass): (&Store, &CouleursDuStoryboard, ViewPass<'_>),
    ecran: (f32, f32),
) -> bool {
    let scale = pass.echelle();
    let cases = visibles(store, pass, ecran);
    for v in &cases {
        ecrire(p, v, (scale, couleurs));
    }
    !cases.is_empty()
}

/// Le numéro centré dans son badge s'il s'écrit dans la bande, le sigle du plan s'il est dit, la
/// description à leur droite ; puis, une rangée chacun, les champs montrés sous la case — leur
/// nom en gras, leur texte à la droite du plus long (fiche 209).
fn ecrire(
    p: &mut impl Surface,
    v: &Visible<'_>,
    (scale, couleurs): (WorldScale, &CouleursDuStoryboard),
) {
    let (case, (x, y, w, h)) = (v.case, v.boite);
    let un = |l: f32| scale.world(l);
    let corps = un(CORPS);
    let style = |color, face| TextStyle {
        size: corps,
        color,
        face,
    };
    // Le haut et le bas de la rangée `k` : sa première ligne, au milieu du badge.
    let rangee = |k: usize| y + h + un(RANGEE) * k as f32;
    let ligne = |k: usize| rangee(k) + un(MARGE) + (un(BADGE_TAILLE.1) - corps) / 2.0;
    let haut = ligne(0);
    let mut gauche = x + un(MARGE);
    if v.place == PlaceDuNumero::Bande {
        let b = badge(p.typographie(), v, scale);
        ecrire_le_numero(p, b, &v.numero, style(couleurs.numero, Face::Bold));
        gauche = b.0 + b.2 + un(MARGE * 1.5);
    }
    // Le plan, par son sigle, avant la légende — là où une planche l'écrit (fiche 67).
    if let Some(plan) = case.plan {
        let sigle = plan.noms().1;
        p.ecrire((gauche, haut), sigle, style(couleurs.numero, Face::Bold));
        gauche += p.typographie().measure_text(sigle, corps, Face::Bold).0 + un(MARGE * 1.5);
    }
    let droite = x + w - un(MARGE);
    let encre = style(couleurs.texte, Face::Regular);
    ecrire_la_rangee(
        p,
        &case.description,
        (gauche, haut, droite, rangee(1)),
        encre,
    );
    let typo = p.typographie();
    let plus_long = v
        .champs
        .iter()
        .map(|(_, nom)| typo.measure_text(nom, corps, Face::Bold).0);
    let colonne = x + un(MARGE) + plus_long.fold(0.0, f32::max) + un(MARGE * 1.5);
    for (k, (rang, nom)) in v.champs.iter().enumerate() {
        let haut = ligne(k + 1);
        p.ecrire(
            (x + un(MARGE), haut),
            nom,
            style(couleurs.numero, Face::Bold),
        );
        let boite = (colonne, haut, droite, rangee(k + 2));
        ecrire_la_rangee(p, case.texte(*rang), boite, encre);
    }
}

/// **Un texte dans sa rangée** : coupé à sa largeur, de ligne en ligne depuis `haut`, tant
/// qu'une ligne tient avant le `bas` de la rangée ; ce qui n'y tient pas se compte ([`suite`]).
fn ecrire_la_rangee(
    p: &mut impl Surface,
    texte: &str,
    (gauche, haut, droite, bas): (f32, f32, f32, f32),
    style: TextStyle,
) {
    let corps = style.size;
    let typo = p.typographie();
    let avance = |_: usize, c: char| typo.advance(c, corps, Face::Regular);
    let largeur = (droite - gauche).max(0.0);
    let lignes: Vec<&str> = (wrap_paragraph(texte, largeur, avance).into_iter())
        .map(|(debut, fin)| &texte[debut..fin])
        .collect();
    let y = |k: usize| haut + k as f32 * corps * 1.3;
    let places = (0..lignes.len())
        .take_while(|k| y(*k) + corps <= bas)
        .count();
    let montre = suite::tenir(typo, lignes, (largeur, places), style);
    for (k, ligne) in montre.lignes.iter().enumerate() {
        p.ecrire((gauche, y(k)), ligne, style);
    }
    if let Some(c) = montre.compte {
        // Au pied de la dernière ligne, contre le bord droit.
        let at = (droite - c.largeur, y(places - 1) + corps - c.style.size);
        p.ecrire(at, &c.mots, c.style);
    }
}

/// **Les numéros dans le coin** (fiche 206) : le badge et son numéro, en haut à gauche du cadre,
/// par-dessus l'image qu'il porte — sur n'importe quel peintre, le canevas sur les deux voies ou
/// le SVG d'un export, au rang de la date (DATE-1) : du sens, jamais une prise.
pub(super) fn numeros_au_coin(
    p: &mut impl Surface,
    (store, couleurs, pass): (&Store, &CouleursDuStoryboard, ViewPass<'_>),
    ecran: (f32, f32),
) {
    let scale = pass.echelle();
    let style = TextStyle {
        size: scale.world(CORPS),
        color: couleurs.numero,
        face: Face::Bold,
    };
    for v in visibles(store, pass, ecran) {
        if v.place != PlaceDuNumero::Coin {
            continue;
        }
        let b = badge(p.typographie(), &v, scale);
        if let Some(rect) = Rect::from_xywh(b.0, b.1, b.2, b.3).and_then(on_pixel_grid) {
            p.remplir_net(rect, couleurs.badge);
        }
        ecrire_le_numero(p, b, &v.numero, style);
    }
}

/// **Les numéros dans le coin, sur le canevas** : après les nœuds, comme la date.
pub(super) fn poser_les_numeros_au_coin(
    pixmap: &mut PixmapMut,
    (store, pass, kit): (&Store, ViewPass<'_>, PaintKit<'_>),
) {
    let ecran = (pixmap.width() as f32, pixmap.height() as f32);
    let mut pixels = Pixels {
        pixmap,
        typographie: kit.typography,
    };
    let quoi = (store, &kit.theme.storyboard, pass);
    numeros_au_coin(&mut pixels, quoi, ecran);
}

/// **La croix de la case choisie, à l'écran** : au bout de la rangée de sa description — la
/// première de sa bande, `rangee` de haut ; les champs sous elle restent lisibles (fiche 209).
/// La seule géométrie, que le dessin et le clic lisent (loi L4).
pub(crate) fn croix((x, y, w, h): Boite, rangee: f32, densite: f32) -> Boite {
    let (cote, marge) = (CROIX.0 * densite, CROIX.1 * densite);
    (
        x + w - cote - marge,
        y + h + (rangee - cote).max(0.0) / 2.0,
        cote,
        cote,
    )
}

/// **Les deux « + » de la case choisie, à l'écran** (P2, proposition 3, fiche 66) : au milieu de
/// ses bords gauche et droit — insérer une case avant elle, ou après. De la taille de sa croix ;
/// la seule géométrie, que le dessin et le clic lisent (loi L4).
pub(crate) fn plus((x, y, w, h): Boite, densite: f32) -> [Boite; 2] {
    let cote = CROIX.0 * densite;
    let haut = y + (h - cote) / 2.0;
    [
        (x - cote / 2.0, haut, cote, cote),
        (x + w - cote / 2.0, haut, cote, cote),
    ]
}

/// **La boîte d'une case à l'écran**, cadre seul — pour qui doit la toucher.
pub(crate) fn boite_a_l_ecran(case: &StoryboardPanel, vp: &glucose_core::types::Viewport) -> Boite {
    let (sx, sy) = vp.vers_l_ecran((case.x, case.y));
    let zoom = vp.scale as f32;
    (
        sx as f32,
        sy as f32,
        case.width as f32 * zoom,
        case.height as f32 * zoom,
    )
}

/// **La case choisie** : le contour blanc de Tauri autour de son cadre, et sa croix. Dans la
/// couche du dessus : par-dessus l'image qu'elle porte.
pub(super) fn orner_la_case_choisie(
    pixmap: &mut PixmapMut,
    theme: &crate::theme::Theme,
    (store, pass): (&Store, ViewPass<'_>),
    choisie: Option<&str>,
) {
    let Some(id) = choisie else {
        return;
    };
    let ecran = (pixmap.width() as f32, pixmap.height() as f32);
    let Some(Visible { boite: b, .. }) = visibles(store, pass, ecran)
        .into_iter()
        .find(|v| v.case.id == id)
    else {
        return;
    };
    let scale = pass.echelle();
    let un = |l: f32| scale.world(l);
    // Tauri : un trait blanc de 1,5 à 0,8, à deux unités du cadre.
    let (e, ecart) = (un(1.5).max(1.0), un(2.0));
    let contour = rgba(0xffffff, 204);
    let (x, y, w, h) = (
        b.0 - ecart,
        b.1 - ecart,
        b.2 + 2.0 * ecart,
        b.3 + 2.0 * ecart,
    );
    for cote in [
        (x, y, w, e),
        (x, y + h - e, w, e),
        (x, y + e, e, h - 2.0 * e),
        (x + w - e, y + e, e, h - 2.0 * e),
    ] {
        if let Some(r) = Rect::from_xywh(cote.0, cote.1, cote.2, cote.3) {
            crate::renderer::scale::fill_crisp(pixmap, r, contour);
        }
    }
    let d = scale.screen(1.0);
    let boite = croix(b, un(RANGEE), d);
    super::zone::dessiner_la_croix(pixmap, theme, boite, d);
    for bouton in plus(b, d) {
        super::zone::dessiner_le_plus(pixmap, theme, bouton, d);
    }
    dessiner_la_poignee(pixmap, theme, (store, pass), id);
}

/// **La poignée du storyboard de la case choisie** (STORYBOARD-2) : au coin bas droit de sa
/// boîte, celle des nœuds — on la tire pour le retracer.
fn dessiner_la_poignee(
    pixmap: &mut PixmapMut,
    theme: &crate::theme::Theme,
    (store, pass): (&Store, ViewPass<'_>),
    choisie: &str,
) {
    let Some(board) = pass.board else {
        return;
    };
    let Some(sb) = store.storyboard_de_la_case(&board.id, choisie) else {
        return;
    };
    let Some(d) = store.disposition_actuelle(&board.id, &sb.id) else {
        return;
    };
    let (x, y, w, h) = d.boite();
    let (sx, sy) = pass.vp.vers_l_ecran((x, y));
    let scale = pass.echelle();
    let boite = (
        sx as f32,
        sy as f32,
        scale.world(w as f32),
        scale.world(h as f32),
    );
    let coin = [glucose_core::resize::Handle::BottomRight];
    crate::renderer::handles::draw_resize_handles(pixmap, theme, scale, boite, &coin);
}

#[cfg(test)]
mod tests;
