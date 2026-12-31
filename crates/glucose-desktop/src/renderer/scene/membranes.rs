//! **Les membranes à l'écran** : leurs champs, leurs titres, leurs poignées, leurs réglettes.
//!
//! Extrait de [`super`] quand la loi des régions y est entrée (fiche 105) : la scène approchait des
//! six cents lignes que la fiche 05 admet. La loi elle-même : [`champs`], et
//! [`glucose_core::membrane_forme::Regions`].
//!
//! Les membranes suivent la même règle que les cartes (SCALE-1) : leur rayon, leurs halos,
//! leur cadre, leur pointillé et leur titre viennent d'une seule mise à l'échelle. Avant
//! R-45, le rayon était `clamp(4, 60)`, le décalage du titre `clamp(8, 20)` et
//! `clamp(12, 24)`, et sa police `clamp(12, 22)` — quatre seuils pour un seul cadre, plus
//! un pointillé de 10 px qui ne suivait pas le zoom du tout.
//!
//! # REGION-1 — le sol, ce qui se pose entre, les frontières
//!
//! Chaque membrane se peint comme une région de carte : la couleur en un point est celle de la
//! plus petite région qui le contient. Les deux voies posent la même liste dans le même ordre —
//! le sol de toutes les régions, puis la grille et les zones, puis toutes les frontières, puis
//! les titres —, le processeur par [`draw_membranes`], la carte graphique par ce que
//! [`formes_des_membranes`] et [`titres_par_la_carte`] lui confient (TITRE-3, fiche 108).

mod champs;
mod saisie;

use crate::params::ViewPass;
use crate::renderer::composants::{titre, Pieces, Regime};
use crate::renderer::domain::{draw_domain_gauge, gauge_width};
use crate::renderer::handles::draw_resize_handles;
use crate::renderer::pass::Clip;
use crate::renderer::scale::WorldScale;
use crate::renderer::{PaintKit, TextEditSession};
use crate::theme::Theme;
use crate::typography::{Face, TextStyle};
pub(crate) use champs::{sans_couleur, teinte_de_membrane, ton_du_corps, BLEU_DE_TAURI};
use glucose_core::membrane_forme::{Arrondi, Membrane, Regions};
use glucose_core::membrane_titre::porte_un_titre;
use glucose_core::resize::Handle;
use glucose_core::store::Store;
use glucose_core::types::Annotation;
use tiny_skia::{Color, PixmapMut};

/// Rayon des coins d'une membrane, en unités monde.
pub(super) const MEMBRANE_RADIUS: f32 = 60.0;
/// Débords des deux couches de halo d'une membrane, en unités monde.
const MEMBRANE_GLOW: [(f32, u8); 2] = [(20.0, 8), (10.0, 14)];
/// Le plus large débord de ses halos, en unités monde : ce qu'elle peint hors de sa boîte (🐞 54).
pub(in crate::renderer) const DEBORD_DU_HALO: f32 = if MEMBRANE_GLOW[0].0 > MEMBRANE_GLOW[1].0 {
    MEMBRANE_GLOW[0].0
} else {
    MEMBRANE_GLOW[1].0
};
/// Épaisseur du cadre d'une membrane, en unités monde.
const MEMBRANE_BORDER: f32 = 2.0;
/// Longueur d'un tiret du pointillé, en unités monde.
const MEMBRANE_DASH: f32 = 10.0;

// ── La mise en page ─────────────────────────────────────────────────────────

/// Mise en page d'une membrane. **En unités monde tant que `scaled` n'a pas été appelée.**
#[derive(Clone, Copy)]
struct MembraneLayout {
    width: f32,
    height: f32,
    radius: f32,
    label_dx: f32,
    label_dy: f32,
    label_font: f32,
    border: f32,
    dash: f32,
}

impl MembraneLayout {
    /// Le titre suit la loi du noyau (TITRE-1) : chacune de ses mesures grandit comme la racine de
    /// la surface de la membrane, à partir de celles d'une membrane neuve.
    fn new(width: f32, height: f32) -> Self {
        let [label_font, label_dx, label_dy] = titre::mesures_de_la_loi(width, height);
        Self {
            width,
            height,
            radius: MEMBRANE_RADIUS,
            label_dx,
            label_dy,
            label_font,
            border: MEMBRANE_BORDER,
            dash: MEMBRANE_DASH,
        }
    }

    /// L'UNIQUE transformation d'échelle de la membrane (SCALE-1).
    fn scaled(self, s: WorldScale) -> Self {
        Self {
            width: s.world(self.width),
            height: s.world(self.height),
            radius: s.world(self.radius),
            label_dx: s.world(self.label_dx),
            label_dy: s.world(self.label_dy),
            label_font: s.world(self.label_font),
            border: s.world(self.border),
            dash: s.world(self.dash),
        }
    }
}

/// Une membrane que l'écran montre : ce que le document en dit, et où elle se pose.
struct MembraneVue<'a> {
    id: &'a str,
    /// Son titre : celui du document, ou **ce qu'on y tape** quand on l'écrit (fiche 99).
    text: Option<&'a str>,
    /// La saisie de son titre, s'il s'écrit : sa sélection et son curseur se dessinent.
    saisie: Option<&'a TextEditSession>,
    domains: &'a [glucose_core::types::DomainAssignment],
    /// Son coin haut-gauche, à l'écran, et dans le monde.
    coin: (f32, f32),
    origine: (f64, f64),
    layout: MembraneLayout,
    /// Sa mise en page **dans le monde** : le titre s'y ajuste à la largeur, et ne change donc
    /// pas pendant un zoom (TITRE-3).
    monde: MembraneLayout,
    /// L'échelle de la vue, telle que le régime des composants la lit.
    vue: f64,
    teinte: (u8, u8, u8),
    /// **Sa présence** (ESTOMPE-1) : ce que la frise chronologique lui laisse, de 0 à 1.
    presence: f32,
    selectionnee: bool,
    /// Choisie seule, ou avec d'autres en un groupe qui porte les poignées (fiche 53 § 10).
    poignees: bool,
    scale: WorldScale,
}

/// **Chaque membrane visible, une fois, de la plus grande à la plus petite.** Le culling et la mise à l'échelle ne s'écrivent
/// qu'ici : la forme et les ornements les lisent, et ne peuvent donc pas diverger.
///
/// La saisie en cours y remplace le titre du document, **à la source** : le titre, sa mesure, son
/// ajustement à la largeur ne connaissent qu'un texte — celui qu'on voit.
fn pour_chaque_membrane(
    store_et_saisie: (&Store, Option<&TextEditSession>),
    pass: ViewPass<'_>,
    taille: (f32, f32),
    faire: impl FnMut(MembraneVue<'_>),
) {
    membranes_visibles(store_et_saisie, pass, taille)
        .into_iter()
        .for_each(faire);
}

/// **Les membranes visibles**, dans l'ordre de [`pour_chaque_membrane`] : une liste qu'on
/// parcourt plusieurs fois — les titres, puis celui qu'on écrit, puis les poignées.
fn membranes_visibles<'a>(
    (store, saisie): (&'a Store, Option<&'a TextEditSession>),
    pass: ViewPass<'a>,
    taille: (f32, f32),
) -> Vec<MembraneVue<'a>> {
    let mut vues = Vec::new();
    let Some(board) = pass.board else {
        return vues;
    };
    let en_groupe = store.emprise_du_groupe(&board.id).is_some();
    let scale = pass.echelle();
    let clip = Clip::nouveau(taille, pass.header_h, scale);
    // La plus grande d'abord, la plus petite par-dessus (REGION-1) : la loi des cartes, que
    // l'ordre du modèle ne donne pas — une fille peut y précéder sa mère. À surface égale, l'ordre
    // du modèle.
    let mut membranes: Vec<(&Annotation, f64)> = pass
        .visibles_de(board)
        .annotations()
        .filter_map(|ann| match ann {
            Annotation::Membrane { width, height, .. } => Some((ann, width * height)),
            _ => None,
        })
        .collect();
    membranes.sort_by(|a, b| b.1.total_cmp(&a.1));
    for (ann, _) in membranes {
        let Annotation::Membrane {
            id,
            x,
            y,
            width,
            height,
            text,
            color,
            domains,
            ..
        } = ann
        else {
            continue;
        };
        let monde = MembraneLayout::new(*width as f32, *height as f32);
        let layout = monde.scaled(scale);
        let (wx, wy) = pass.vp.vers_l_ecran((*x, *y));
        let coin = (wx as f32, wy as f32);
        // Le titre au-dessus du bord compte (TITRE-1) : une membrane encore sous l'écran peut y
        // montrer son nom.
        let titre = layout.label_dy;
        if clip.rejects(coin.0, coin.1 - titre, layout.width, layout.height + titre) {
            continue;
        }
        let saisie = saisie.filter(|s| s.ann_id == *id);
        // **Un cadre dessiné à une autre taille que sa boîte n'a pas de poignée** (L4) : la minimisée
        // du focus se montre à son cadre vu de l'intérieur ; ses poignées seraient prises ailleurs.
        let a_sa_taille = !pass.vues.iter().any(|(_, v)| v.id() == id)
            || (board.annotation(id).and_then(Annotation::rect))
                .is_some_and(|r| r.width == *width && r.height == *height);
        vues.push(MembraneVue {
            id,
            text: saisie.map_or(text.as_deref(), |s| Some(s.buffer.as_str())),
            saisie,
            domains,
            coin,
            origine: (*x, *y),
            layout,
            monde,
            vue: pass.vp.scale,
            teinte: champs::teinte_de_membrane(color.as_deref()),
            presence: store.presence(ann.regard()),
            selectionnee: store.selected_annotation_ids.contains(id),
            poignees: !en_groupe && a_sa_taille,
            scale,
        });
    }
    vues
}

impl<'a> MembraneVue<'a> {
    /// **Le titre tel qu'il se pose** : son texte, son corps, son retrait et son élévation à
    /// l'écran — ou rien pour une membrane sans titre. **Aucun ne se cache**, à aucune distance (TITRE-1, demande
    /// du 8/11/2026). Le corps est celui de la loi, ramené s'il le faut au plus grand qui tient
    /// dans la largeur de la membrane (un retrait de chaque côté) — un nom ne déborde jamais sur
    /// la région voisine, la règle des cartes. Il ne fait que rétrécir : ce que la disposition et
    /// l'encre réservent au titre de la loi lui suffit toujours. Toutes ses mesures rétrécissent
    /// ensemble — le corps, le retrait de chaque côté, l'élévation —, comme une membrane plus
    /// petite : sa ligne de base garde sa proportion.
    ///
    /// Rend le texte, puis le corps, le retrait et l'élévation, en pixels.
    fn titre(&self, kit: PaintKit<'_>) -> Option<(&'a str, [f32; 3])> {
        let (label, mesures) = self.titre_du_monde(kit)?;
        Some((label, mesures.map(|v| self.scale.world(v))))
    }

    /// **Le même, en unités du monde** (TITRE-3) : l'ajustement à la largeur se mesure dans le
    /// monde, puis passe à l'écran par la seule mise à l'échelle (SCALE-1). Mesuré à l'écran, il
    /// variait d'un zoom à l'autre — d'un ulp, ou franchement de loin, où une lettre de moins
    /// d'un pixel se mesure comme d'un pixel — et la texture du titre se serait refaite à
    /// chaque image d'un zoom. Le corps du monde vaut au moins celui d'une membrane neuve.
    fn titre_du_monde(&self, kit: PaintKit<'_>) -> Option<(&'a str, [f32; 3])> {
        // Un titre vide qu'on écrit a sa place : son curseur s'y pose avant la première lettre.
        let label = self
            .text
            .filter(|l| self.saisie.is_some() || porte_un_titre(Some(l)))?;
        let taille = (self.monde.width, self.monde.height);
        Some((
            label,
            titre::mesures_du_monde(kit.typography, label, taille),
        ))
    }

    /// **Qui pose son titre ?** (TITRE-3) — le processeur, celui qu'on écrit. Et celui qui dépasse la
    /// fenêtre pendant que la frise l'estompe : ses lettres et leur contour, chacun à demi effacé, se
    /// verraient l'un à travers l'autre. `None` : il n'en a pas.
    fn lieu_du_titre(&self, kit: PaintKit<'_>, fenetre: (u32, u32)) -> Option<LieuDuTitre> {
        let (texte, [corps, ..]) = self.titre_du_monde(kit)?;
        Some(if self.saisie.is_some() {
            LieuDuTitre::Processeur
        } else if titre::tient_dans_la_fenetre(kit, (texte, corps), self.vue, fenetre) {
            LieuDuTitre::Texture
        } else if self.presence < 1.0 {
            LieuDuTitre::Processeur
        } else {
            LieuDuTitre::Formes
        })
    }
}

/// Qui pose le titre d'une membrane, sur la voie graphique.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LieuDuTitre {
    /// La carte graphique, par sa texture.
    Texture,
    /// La carte graphique, depuis ses contours : il est plus grand que la fenêtre.
    Formes,
    /// La couche du dessous.
    Processeur,
}

/// **Les titres que la carte graphique pose** (TITRE-3), dans l'ordre des membranes : la
/// texture de chacun, ou ses formes s'il dépasse la fenêtre, sous les photos, juste après les
/// frontières des régions. Celui qu'elle ne pose pas ([`LieuDuTitre`]) reste dans la couche du dessous
/// ([`draw_membrane_ornaments`]).
pub(in crate::renderer) fn titres_par_la_carte(
    (kit, regime): (PaintKit<'_>, &Regime),
    store_et_saisie: (&Store, Option<&TextEditSession>),
    pass: ViewPass<'_>,
    fenetre: (u32, u32),
) -> Vec<Pieces> {
    let taille = (fenetre.0 as f32, fenetre.1 as f32);
    membranes_visibles(store_et_saisie, pass, taille)
        .iter()
        .filter_map(|m| {
            let lieu = m.lieu_du_titre(kit, fenetre)?;
            let (texte, mesures) = m.titre_du_monde(kit)?;
            let du_monde = titre::TitreDuMonde {
                membrane: m.id,
                texte,
                coin: m.origine,
                mesures,
                teintes: (m.teinte, kit.theme.bg_canvas),
            };
            match lieu {
                LieuDuTitre::Processeur => None,
                LieuDuTitre::Formes => Some(regime.titre_en_formes(kit, &du_monde)),
                LieuDuTitre::Texture => {
                    let mut titre = regime.titre(kit, &du_monde);
                    // Le titre s'estompe avec sa membrane (ESTOMPE-1).
                    titre.pose.opacite = m.presence;
                    Some(Pieces {
                        posee: Some(titre),
                        ..Pieces::default()
                    })
                }
            }
        })
        .collect()
}

/// **Les champs des régions que l'écran montre** (REGION-1), dans l'ordre où ils se posent :
/// chacune pose son sol, puis sa frontière, sur le fond du canevas du thème — celui que le mode
/// Focus teinte. Ce qui ne se voit pas n'y est pas.
pub(in crate::renderer) fn formes_des_membranes(
    (store, theme): (&Store, &Theme),
    pass: ViewPass<'_>,
    taille: (u32, u32),
) -> Regions {
    let mut regions = Regions::default();
    ajouter_les_formes_des_membranes(&mut regions, (store, theme), pass, taille);
    regions
}

/// Les formes des membranes de cette passe, posées par-dessus celles déjà là — celles d'une
/// membrane minimisée par-dessus celles de la scène (fiche 278).
pub(in crate::renderer) fn ajouter_les_formes_des_membranes(
    regions: &mut Regions,
    (store, theme): (&Store, &Theme),
    pass: ViewPass<'_>,
    taille: (u32, u32),
) {
    let ecran = (taille.0 as f32, taille.1 as f32);
    let c = theme.bg_canvas;
    let canevas = [c.red(), c.green(), c.blue()];
    pour_chaque_membrane((store, None), pass, ecran, |m| {
        let (sol, frontiere) = m.champs(canevas);
        regions.poser(sol, frontiere, ecran);
    });
}

/// **Des champs de membrane en SVG** (P5, fiche 69) : leurs remplissages, puis leur trait. Les
/// couches d'un champ portent la même teinte : la composition du lecteur rend exactement l'opacité
/// que la loi calcule (MEMB-FORME-1). Le bord part, comme le `<rect>` du SVG, du haut juste après
/// le coin haut gauche, dans le sens des aiguilles d'une montre : le pointillé tombe au même
/// endroit.
pub(in crate::renderer) fn champs_en_svg(svg: &mut crate::renderer::svg::Svg, champs: &[Membrane]) {
    use crate::renderer::svg::n;
    for forme in champs {
        let [r, g, b] = forme.teinte.map(|c| (c * 255.0).round() as u8);
        let teinte = crate::renderer::svg::hex((r, g, b));
        let boite = |a: &Arrondi| (a.gauche, a.haut, a.droite - a.gauche, a.bas - a.haut);
        for (arrondi, alpha) in forme.remplissages.iter().filter(|(_, a)| *a > 0.0) {
            svg.rectangle(boite(arrondi), arrondi.rayon, (&teinte, *alpha));
        }
        let bord = forme.bord;
        if bord.alpha <= 0.0 {
            continue;
        }
        let (x, y, l, h) = boite(&bord.forme);
        let tirets = bord.pointille.map_or(String::new(), |p| {
            let t = n(p.tiret);
            format!(r#" stroke-dasharray="{t} {t}" stroke-linecap="round""#)
        });
        svg.poser(&format!(
            r#"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="none" stroke="{teinte}" stroke-opacity="{}" stroke-width="{}"{tirets}/>"#,
            n(x), n(y), n(l), n(h), n(bord.forme.rayon), n(bord.alpha), n(bord.demi_largeur * 2.0)
        ));
    }
}

/// **Les titres et les réglettes des membranes en SVG**, au-dessus de toutes les formes, comme au
/// canevas : le titre détouré du fond, puis la réglette, alignée à droite du bord haut.
pub(in crate::renderer) fn ornements_des_membranes_en_svg(
    (kit, store, pass): (PaintKit<'_>, &Store, ViewPass<'_>),
    taille: (u32, u32),
    svg: &mut crate::renderer::svg::Svg,
) {
    let ecran = (taille.0 as f32, taille.1 as f32);
    pour_chaque_membrane((store, None), pass, ecran, |m| {
        ornements_en_svg(kit, svg, &m);
    });
}

/// Le titre et la réglette d'une membrane — la sœur de `poser_les_ornements`.
fn ornements_en_svg(kit: PaintKit<'_>, svg: &mut crate::renderer::svg::Svg, m: &MembraneVue<'_>) {
    let (sx, sy) = m.coin;
    let (layout, (r, g, b)) = (m.layout, m.teinte);
    if let Some((label, [corps, retrait, elevation])) = m.titre(kit) {
        let style = TextStyle {
            size: corps,
            color: Color::from_rgba8(r, g, b, 255),
            face: Face::Bold,
        };
        let at = (sx + retrait, sy - elevation);
        svg.texte_detoure(kit.typography, at, label, (style, kit.theme.bg_canvas));
    }
    let gauge_x = sx + layout.width - gauge_width(m.scale, m.domains.len());
    let mut vecteurs = crate::renderer::surface::Vecteurs {
        svg,
        typographie: kit.typography,
    };
    let coin = (gauge_x, sy);
    crate::renderer::domain::reglette(&mut vecteurs, kit.tints, m.scale, coin, m.domains);
}

/// **Les membranes entières, au processeur** : le sol des régions, puis ce que `entre` pose sur
/// lui — la grille, les zones (REGION-1) —, puis leurs frontières, puis leurs ornements. Rend vrai
/// si au moins une membrane a reçu de l'encre.
///
/// Toutes les formes d'abord, les ornements ensuite — l'ordre de la voie graphique, où la
/// carte pose les formes sous la couche qui porte les ornements. Un titre passe donc au-dessus
/// du voile d'une membrane voisine sur les deux voies, au lieu de dépendre de la voie.
pub(in crate::renderer) fn draw_membranes(
    (kit, pixmap): (PaintKit<'_>, &mut PixmapMut),
    (store, saisie): (&Store, Option<&TextEditSession>),
    (pass, sous_vues): (ViewPass<'_>, &[crate::renderer::reduites::SousVue]),
    entre: impl FnOnce(&mut PixmapMut),
) -> bool {
    let (l, h) = (pixmap.width(), pixmap.height());
    // Les membranes des minimisées (fiche 278) dans les mêmes régions : tous les sols, puis la
    // grille, puis toutes les frontières — l'ordre que la carte graphique suit.
    let passes = std::iter::once(pass)
        .chain((sous_vues.iter()).map(|sv| crate::renderer::reduites::passe_de(pass, sv)));
    let mut regions = Regions::default();
    let passes: Vec<ViewPass<'_>> = passes.collect();
    for p in &passes {
        ajouter_les_formes_des_membranes(&mut regions, (store, kit.theme), *p, (l, h));
    }
    let mut encre = peindre(pixmap, regions.sol());
    entre(pixmap);
    encre |= peindre(pixmap, regions.frontieres());
    for p in passes {
        encre |= draw_membrane_ornaments(kit, pixmap, (store, saisie), (p, false));
    }
    encre
}

/// Peint des champs de membrane, dans l'ordre. Rend vrai si l'un d'eux a posé de l'encre.
fn peindre(pixmap: &mut PixmapMut, champs: &[Membrane]) -> bool {
    let (l, h) = (pixmap.width(), pixmap.height());
    let (pixels, _) = pixmap.data_mut().as_chunks_mut::<4>();
    let mut encre = false;
    for champ in champs {
        encre |= glucose_core::membrane_forme::peindre(champ, pixels, l, h);
    }
    encre
}

/// **Les ornements des membranes** : les titres, les poignées, les réglettes des domaines. Rend
/// vrai si quelque chose a été posé — c'est ce qui décide si la couche du dessous doit être
/// relevée et envoyée.
///
/// **Tous les titres, puis toutes les poignées et réglettes** : une affordance passe sur le
/// contenu, et reste attrapable (ORNEMENTS-1). Le titre qu'on écrit passe **après** les autres,
/// au-dessus, comme la carte qu'on écrit (COMPOSANT-2). `par_la_carte` : sur la voie graphique,
/// la carte pose déjà les autres titres, sous cette couche (TITRE-3) — ils ne se dessinent pas
/// ici, et seuls restent celui qu'on écrit et ceux qui dépasseraient la fenêtre. Ceux-là passent
/// donc au-dessus des titres posés par la carte : le seul écart d'ordre entre les deux voies, et
/// il ne se voit que si un titre plus grand que la fenêtre en chevauche un autre.
pub(in crate::renderer) fn draw_membrane_ornaments(
    kit: PaintKit<'_>,
    pixmap: &mut PixmapMut,
    store_et_saisie: (&Store, Option<&TextEditSession>),
    (pass, par_la_carte): (ViewPass<'_>, bool),
) -> bool {
    let fenetre = (pixmap.width(), pixmap.height());
    let taille = (fenetre.0 as f32, fenetre.1 as f32);
    let membranes = membranes_visibles(store_et_saisie, pass, taille);
    let mut encre = false;
    let ecrits = membranes.iter().filter(|m| m.saisie.is_none());
    let ici = |m: &&MembraneVue<'_>| {
        !par_la_carte || m.lieu_du_titre(kit, fenetre) == Some(LieuDuTitre::Processeur)
    };
    for m in ecrits.filter(ici) {
        encre |= poser_le_titre(kit, pixmap, m);
    }
    for m in membranes.iter().filter(|m| m.saisie.is_some()) {
        encre |= poser_le_titre(kit, pixmap, m);
    }
    for m in &membranes {
        encre |= poser_les_poignees(kit, pixmap, m);
    }
    encre
}

/// Le titre d'une membrane, détouré du fond du canevas — et, s'il s'écrit, sa sélection
/// dessous et son curseur dessus. Rend vrai s'il a posé de l'encre.
fn poser_le_titre(kit: PaintKit<'_>, pixmap: &mut PixmapMut, m: &MembraneVue<'_>) -> bool {
    let (sx, sy) = m.coin;
    let (r, g, b) = m.teinte;
    let Some((label, [corps, retrait, elevation])) = m.titre(kit) else {
        return false;
    };
    let titre = saisie::Titre {
        texte: label,
        at: (sx + retrait, sy - elevation),
        corps,
    };
    let couleur = Color::from_rgba8(r, g, b, 255);
    if let Some(s) = m.saisie {
        saisie::surligner(kit, pixmap, titre, s);
    }
    let style = TextStyle {
        size: corps,
        color: couleur,
        face: Face::Bold,
    };
    let (x, y) = titre.at;
    // ESTOMPE-1 : il s'estompe avec sa membrane, en groupe — sa texture sur la carte graphique
    // aussi —, sauf celui qu'on écrit. Sa boîte : l'encre du texte détouré, et un pixel pour
    // l'anticrénelage.
    let presence = if m.saisie.is_some() { 1.0 } else { m.presence };
    let (g, h, d, b) = kit
        .typography
        .ligne_detouree(label, corps, Face::Bold)
        .encre;
    let boite = (x + g - 1.0, y + h - 1.0, d - g + 2.0, b - h + 2.0);
    crate::renderer::estompe::en_groupe(pixmap, presence, boite, |p, (ox, oy)| {
        kit.typography
            .draw_text_with_outline(p, label, x - ox, y - oy, style, kit.theme.bg_canvas);
    });
    if let Some(s) = m.saisie {
        saisie::poser_le_curseur(kit, pixmap, titre, (s, m.scale, couleur));
    }
    true
}

/// Les poignées d'une membrane choisie, et sa réglette de domaines. Rend vrai s'il a posé de
/// l'encre.
fn poser_les_poignees(kit: PaintKit<'_>, pixmap: &mut PixmapMut, m: &MembraneVue<'_>) -> bool {
    let (sx, sy) = m.coin;
    let layout = m.layout;
    let mut encre = !m.domains.is_empty();
    if m.selectionnee && m.poignees {
        draw_resize_handles(
            &mut *pixmap,
            kit.theme,
            m.scale,
            (sx, sy, layout.width, layout.height),
            &Handle::ALL,
        );
        encre = true;
    }
    // La réglette d'une membrane s'aligne à DROITE de son bord haut : le coin haut-gauche est
    // déjà occupé par le titre protecteur, et deux textes superposés ne se lisent ni l'un ni
    // l'autre.
    let gauge_x = sx + layout.width - gauge_width(m.scale, m.domains.len());
    draw_domain_gauge(
        kit.typography,
        kit.tints,
        pixmap,
        m.scale,
        ((gauge_x, sy), m.presence),
        m.domains,
    );
    encre
}

#[cfg(test)]
mod titres;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scale_1_a_membrane_is_self_similar_at_every_zoom() {
        let world = MembraneLayout::new(800.0, 600.0);
        for zoom in [0.25_f64, 0.5, 1.0, 2.0, 4.0] {
            let screen = world.scaled(WorldScale::new(zoom, 1.0));
            for (on_screen, in_world) in [
                (screen.radius, world.radius),
                (screen.label_dx, world.label_dx),
                (screen.label_dy, world.label_dy),
                (screen.label_font, world.label_font),
                (screen.border, world.border),
                (screen.dash, world.dash),
            ] {
                let expected = in_world / world.width;
                let observed = on_screen / screen.width;
                assert!(
                    (observed - expected).abs() < 1e-6,
                    "zoom {zoom} : rapport {observed} au lieu de {expected}"
                );
            }
        }
    }
}
