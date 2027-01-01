//! La bande du haut — la barre et les onglets — rendue **une fois par changement**, et posée
//! d'une copie le reste du temps.
//!
//! # Ce que ça coûtait, mesuré
//!
//! `bench_salissure`, sur 429 photos en glissement : la barre coûtait 13 à 15 % de l'image, et
//! tout entier dans ses **boutons** — une dizaine d'icônes tracées par `fill_path` anti-aliasé,
//! ~0,1 ms chacune — pendant que la bande était identique à l'image précédente sur 119 images
//! sur 119. Le fond, le logo et le layout ne coûtaient rien.
//!
//! # Pourquoi la clé est exacte, et non devinée
//!
//! La barre et les onglets sont déjà des **layouts** : [`super::layout_topbar`] et
//! [`super::layout_tabs`] produisent des données, et le dessin ne fait que les lire. Ce dont
//! le dessin dépend est donc ce dont le layout dépend — la largeur, l'échelle, l'état de
//! l'interface, le document — plus le seul état de survol, que le pointeur ne donne qu'à
//! travers le bouton ou l'onglet qu'il désigne. Comme `bench_chrome` l'a établi pour les
//! panneaux : la clé n'est pas la position du pointeur, c'est **ce qui est survolé**.
//!
//! Le thème n'y figure pas : l'application n'en a qu'un. Le jour où elle en aura deux, il y
//! entrera, et un test le réclamera avant.
//!
//! # Pourquoi le rendu en cache est identique au rendu direct, au bit près
//!
//! La bande commence à l'origine de l'écran : rendue dans un tampon de sa taille, chaque
//! primitive reçoit exactement les coordonnées qu'elle recevait dans l'écran entier. Aucun
//! décalage, donc aucune phase de glyphe à préserver (GLYPH-1 ne se pose pas). Et la bande
//! est opaque : elle se **remplace**, une copie par ligne.

mod rangee;

use super::neuve::coins::Coin;
use super::{
    layout_tabs, layout_topbar, ActiveTool, TabButtonLayout, TopbarButtonDef, TopbarLayout, UiState,
};
use crate::params::{Pointer, ScaledRect};
use crate::renderer::scale::fill_crisp;
use crate::renderer::scene::grid::{grid_params, phase};
use crate::theme::Theme;
use crate::typography::{Face, TextStyle, Typography};
use glucose_core::report::Melange;
use glucose_core::store::Store;
use glucose_core::types::Viewport;
use rangee::render_board_tabs;
pub(crate) use rangee::{bord_du_mot, mots_du_temoin, phrase_du_temoin};
use tiny_skia::{Color, Pixmap, PixmapMut, Rect};

/// Tout ce dont l'aspect de la bande dépend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BandeKey {
    largeur: u32,
    echelle: u32,
    outil: ActiveTool,
    smart_align: bool,
    /// La porte aux IA publiques : Collaborer allumé (fiche 116).
    porte: bool,
    /// Combien d'agents attendent sa réponse : le petit nombre de « Collaborer ».
    attend: usize,
    /// Le mot du témoin : sa phrase entière ou sa forme courte (🐞 198). Il dit aussi son état, donc sa couleur.
    temoin: Option<String>,
    /// La ligne de la mise à jour (🐞 189), par ses mots : ils disent tout ce qu'elle montre.
    mise_a_jour: Option<String>,
    images: usize,
    /// Les onglets — identifiant, nom, lequel est actif — et ce qu'on leur fait — le nom
    /// qu'on tape, celui qui glisse —, réduits à une empreinte.
    tableaux: u64,
    survol: Survol,
    /// La barre est-elle partie sur le côté ? La bande n'a plus alors que les onglets.
    rail: bool,
    /// Ce que la barre d'état prend en haut (BORD-1) : la bande grandit d'autant.
    marge: u32,
    /// Les boutons de la fenêtre (BARRE-1) : présents, et agrandie ou non.
    cadre: (bool, bool),
    /// **Le thème** (THEME-2, fiche 221) : ses couleurs changées refont la bande d'elles-mêmes.
    theme: u64,
    /// L'interface neuve (fiche 708) : le nom qu'elle écrit, s'il y est, si elle est étroite, et la grille qui passe dessous.
    neuve: Option<(Option<String>, bool, Option<[u32; 4]>)>,
}

/// **Ce que le pointeur survole dans la bande** : un bouton, un onglet — la seule chose de la
/// bande qu'il change.
///
/// Une seule définition, lue deux fois : par le dessin, pour sa clé, et par la souris, pour
/// savoir s'il y a quelque chose à redessiner. Deux définitions finiraient par ne plus
/// désigner le même bouton, et la souris redessinerait pour rien — ou ne redessinerait pas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Survol {
    bouton: Option<usize>,
    onglet: Option<usize>,
    /// Un bouton de la fenêtre (BARRE-1).
    cadre: Option<super::cadre::Bouton>,
    /// Un coin de l'interface neuve.
    coin: Option<Coin>,
}

impl Survol {
    /// Le bouton de la barre survolé, s'il y en a un.
    #[cfg(test)]
    pub fn bouton(&self) -> Option<usize> {
        self.bouton
    }
}

/// Ce que le pointeur survole dans des layouts déjà calculés.
fn survol(barre: &TopbarLayout, onglets: &[TabButtonLayout], pointer: Pointer) -> Survol {
    Survol {
        bouton: barre
            .buttons
            .iter()
            .position(|b| contient(b.x, b.y, b.w, b.h, pointer)),
        onglet: onglets
            .iter()
            .position(|t| contient(t.x, t.y, t.width, t.height, pointer)),
        ..Survol::default()
    }
}

/// [`survol`], et les boutons de la fenêtre, qui passent devant tout.
fn survol_ici(
    barre: &TopbarLayout,
    onglets: &[TabButtonLayout],
    (ui, typo): (&UiState, &Typography),
    largeur: f32,
    pointer: Pointer,
) -> Survol {
    let coins = super::neuve::coins::placer(ui, typo, largeur);
    let coin = coins.and_then(|c| super::neuve::coins::sous(&c, (pointer.x, pointer.y)));
    if coin.is_some() {
        return Survol {
            coin,
            ..Survol::default()
        };
    }
    let cadre = super::cadre::sous(ui, largeur, pointer.x, pointer.y);
    if cadre.is_some() {
        return Survol {
            cadre,
            ..Survol::default()
        };
    }
    survol(barre, onglets, pointer)
}

/// **Ce que la bande occupe, pour Windows** (BARRE-1) : ses boutons et ses onglets attendent un
/// clic, le reste déplace la fenêtre. Rien ne la déplace quand un menu ou une question passe
/// par-dessus : leur clic serait volé.
pub(super) fn les_zones(
    (ui, typo): (&UiState, &Typography),
    largeur: f32,
    barre: &TopbarLayout,
    (onglets, bout): (&[TabButtonLayout], &super::onglets::Bout),
) -> crate::plateforme::cadre::Zones {
    let boite = |x: f32, y: f32, l: f32, h: f32| {
        [
            x.floor() as i32,
            y.floor() as i32,
            l.ceil() as i32,
            h.ceil() as i32,
        ]
    };
    let couverte = ui.context_menu_at.is_some() || ui.question.is_some() || ui.sans_interface();
    let hauteur = if ui.la_barre_est_ailleurs() {
        ui.header_height()
    } else {
        ui.topbar_height()
    };
    let mut tenus: Vec<[i32; 4]> = barre
        .buttons
        .iter()
        .map(|b| boite(b.x, b.y, b.w, b.h))
        .collect();
    tenus.extend(onglets.iter().map(|t| boite(t.x, t.y, t.width, t.height)));
    let coins = super::neuve::coins::placer(ui, typo, largeur);
    // Les deux coins de l'interface neuve se touchent, eux aussi.
    let nom = coins
        .as_ref()
        .and_then(|c| c.nom.as_ref())
        .map(|(_, b, _)| *b);
    let reponses = (coins.as_ref()).and_then(|c| c.reponses.as_ref().map(|r| r.1));
    let nom = nom.into_iter().chain(reponses);
    let coins = nom.chain(coins.as_ref().map(|c| c.partager));
    tenus.extend(coins.map(|(x, y, l, h)| boite(x, y, l, h)));
    tenus.extend((bout.ligne.as_ref()).map(|p| {
        let [x, y, l, h] = p.boite;
        boite(x, y, l, h)
    }));
    // Le témoin se touche (🐞 198) : il dit sa phrase entière.
    tenus.extend(bout.temoin.as_ref().map(|t| {
        boite(
            t.bord,
            ui.topbar_height(),
            largeur - t.bord,
            ui.tabs_height(),
        )
    }));
    tenus.extend(
        super::cadre::boutons(ui, largeur)
            .iter()
            .map(|(_, [x, y, l, h])| boite(*x, *y, *l, *h)),
    );
    crate::plateforme::cadre::Zones {
        bande: if couverte { 0 } else { hauteur.floor() as i32 },
        tenus,
    }
}

/// **Ce que le pointeur survole dans la bande d'une fenêtre large de `largeur`.**
pub fn survol_de_la_bande(
    store: &Store,
    ui: &UiState,
    typo: &Typography,
    largeur: f32,
    pointer: Pointer,
) -> Survol {
    let barre = la_barre(largeur, ui, typo, store.nombre_d_images());
    let onglets = layout_tabs(store, ui, typo, largeur);
    survol_ici(&barre, &onglets, (ui, typo), largeur, pointer)
}

/// La bande déjà dessinée, et la clé sous laquelle elle l'a été.
pub struct BandeCache {
    /// Partagé avec la carte, qui le lit sans copie quand la bande change (CHROME-1).
    pub(super) pixmap: std::rc::Rc<Pixmap>,
    cle: BandeKey,
    /// Combien de fois la bande a été **réellement** dessinée depuis le début de la session.
    ///
    /// C'est ce qui rend le cache testable : sans ce compte, un cache qui repeindrait tout à
    /// chaque image rendrait les mêmes pixels et passerait toutes les épreuves d'aspect. On
    /// ne saurait qu'il est inutile qu'au chronomètre — la leçon des vignettes, qui ont servi
    /// à un pour cent pendant cinq sessions.
    pub(super) dessins: u64,
}

/// **Tout ce dont l'aspect de la bande dépend**, lu de l'état de l'interface.
fn cle_de(
    (ui, theme): (&UiState, &Theme),
    largeur: f32,
    images: usize,
    (onglets, bout, survol): (&[TabButtonLayout], &super::onglets::Bout, Survol),
    neuve: Option<(&super::neuve::coins::Coins, Option<[u32; 4]>)>,
) -> BandeKey {
    BandeKey {
        largeur: largeur.to_bits(),
        echelle: ui.scale_factor.to_bits(),
        outil: ui.active_tool,
        smart_align: ui.smart_align,
        porte: ui.porte_ouverte,
        attend: ui.agent_attend,
        temoin: bout.temoin.as_ref().map(|t| t.mot.clone()),
        mise_a_jour: bout.ligne.as_ref().map(|p| p.texte.clone()),
        images,
        tableaux: super::onglets::empreinte(onglets, &ui.onglets),
        survol,
        rail: ui.rail.actif,
        marge: ui.marge_du_haut().to_bits(),
        cadre: (ui.cadre_maison, ui.fenetre_agrandie),
        theme: theme.empreinte(),
        neuve: neuve.map(|(c, grille)| {
            let nom = c.nom.as_ref().map(|n| n.0.clone());
            // Les réponses changent la place de ce qui les suit, et leurs mots se lisent.
            let nom = nom.map(|n| match &c.reponses {
                Some((mot, _)) => format!("{n}\u{0}{mot}"),
                None => n,
            });
            let nom = nom.map(|n| match &c.tableau {
                Some(tableau) => format!("{n}\u{1}{tableau}"),
                None => n,
            });
            (nom, ui.neuve_etroite(), grille)
        }),
    }
}

/// Ce dont la grille sous la bande dépend : son point, et sa phase sur les deux axes. Rien : elle est éteinte.
fn grille_dessous(vue: &Viewport) -> Option<[u32; 4]> {
    let (pas, rayon, opacite) = grid_params(vue)?;
    let phases = [vue.x, vue.y].map(|v| phase(v, pas, vue.scale).to_bits());
    let periode = (pas * vue.scale) as f32;
    // L'opacité suit le rayon : la même loi les donne, de l'échelle.
    let point = rayon.to_bits() ^ opacite.to_bits().rotate_left(16);
    Some([periode.to_bits(), point, phases[0], phases[1]])
}

/// **Tient la bande à jour** : la refait si quelque chose dont elle dépend a changé, et sinon
/// ne fait rien. La poser revient à la voie qui l'emploie ([`super::chrome`]).
pub(super) fn tenir_la_bande(
    store: &Store,
    ui: &mut UiState,
    typo: &Typography,
    theme: &Theme,
    largeur: f32,
    pointer: Pointer,
) {
    let images = store.nombre_d_images();
    let barre = la_barre(largeur, ui, typo, images);
    let onglets = layout_tabs(store, ui, typo, largeur);
    let bout = super::onglets::bout(store, ui, typo, largeur);
    if ui.cadre_maison {
        let zones = les_zones((ui, typo), largeur, &barre, (&onglets, &bout));
        crate::plateforme::cadre::poser_les_zones(zones);
    }
    let survol = survol_ici(&barre, &onglets, (ui, typo), largeur, pointer);
    let coins = super::neuve::coins::placer(ui, typo, largeur);
    let cle = cle_de(
        (ui, theme),
        largeur,
        images,
        (&onglets, &bout, survol),
        coins
            .as_ref()
            .map(|c| (c, grille_dessous(&store.viewport()))),
    );
    let hauteur = ui.header_height().ceil() as u32;
    let perime = ui
        .bande_cache
        .as_ref()
        .is_none_or(|c| c.cle != cle || c.pixmap.width() != largeur as u32);
    if perime {
        let Some(mut tampon) = Pixmap::new(largeur.max(1.0) as u32, hauteur.max(1)) else {
            return;
        };
        {
            let mut vue = tampon.as_mut();
            let survole = cle.survol.bouton;
            poser_le_fond(
                &mut vue,
                (ui, typo, theme),
                (largeur, &barre, survole),
                store.viewport(),
            );
            render_board_tabs(
                &mut vue,
                (ui, typo, theme),
                largeur,
                (&onglets, &bout),
                cle.survol.onglet,
            );
            if let Some(c) = &coins {
                let suivi = !onglets.is_empty();
                super::neuve::coins::dessiner(
                    &mut vue,
                    (ui, typo, theme),
                    c,
                    (cle.survol.coin, suivi),
                );
            }
            super::cadre::dessiner(&mut vue, ui, theme, largeur, cle.survol.cadre);
        }
        let dessins = ui.bande_cache.as_ref().map_or(0, |c| c.dessins) + 1;
        ui.bande_cache = Some(BandeCache {
            pixmap: std::rc::Rc::new(tampon),
            cle,
            dessins,
        });
        crate::perf::compteur("bande_dessins", dessins as f64);
    }
}

/// **Ce qui se pose sous les onglets** : la barre du haut ; sans elle, de quoi couvrir la barre d'état (BORD-1) — la bande remplace
/// ce qu'elle couvre, et un vide y laissait passer n'importe quoi. Dans l'interface neuve, la feuille elle-même.
fn poser_le_fond(
    vue: &mut PixmapMut,
    (ui, typo, theme): (&UiState, &Typography, &Theme),
    (largeur, barre, survole): (f32, &TopbarLayout, Option<usize>),
    camera: Viewport,
) {
    if ui.neuve.is_some() {
        rangee::poser_la_feuille(vue, theme, camera);
    } else if ui.rail.actif {
        if let Some(r) = Rect::from_xywh(0.0, 0.0, largeur, ui.marge_du_haut()) {
            fill_crisp(vue, r, theme.bg_header);
        }
    } else {
        render_topbar(vue, ui, typo, theme, largeur, barre, survole);
    }
}

/// La bande tenue puis posée, comme la voie processeur le fait — pour les épreuves du cache.
#[cfg(test)]
pub(super) fn render_bande(
    pixmap: &mut PixmapMut,
    store: &Store,
    ui: &mut UiState,
    typo: &Typography,
    theme: &Theme,
    largeur: f32,
    pointer: Pointer,
) {
    tenir_la_bande(store, ui, typo, theme, largeur, pointer);
    if let Some(cache) = &ui.bande_cache {
        crate::composition::poser(pixmap, &cache.pixmap, (0.0, 0.0), Melange::Remplacer);
    }
}

/// **Ce que la bande donne à poser** : son tampon, à l'origine de l'écran, qui remplace — elle
/// est opaque.
pub(super) fn morceau(ui: &UiState) -> Option<super::chrome::Morceau<'_>> {
    let cache = ui.bande_cache.as_ref()?;
    Some(super::chrome::Morceau::Tampon {
        nom: "bande",
        dessins: cache.dessins,
        pixmap: &cache.pixmap,
        origine: (0.0, 0.0),
        melange: Melange::Remplacer,
        opacite: 1.0,
    })
}

/// **La barre du haut, ou rien** quand elle est sur le côté ([`super::rail`]) : la bande n'a
/// alors que les onglets, et ni dessin ni survol de boutons. C'est celle que le dessin, le survol
/// et les zones données à Windows lisent : les épreuves y cherchent ce que l'œil voit.
pub(crate) fn la_barre(
    largeur: f32,
    ui: &UiState,
    typo: &Typography,
    images: usize,
) -> TopbarLayout {
    if ui.la_barre_est_ailleurs() {
        TopbarLayout {
            buttons: Vec::new(),
            separators: Vec::new(),
            img_badge: None,
        }
    } else {
        // Les boutons de la fenêtre gardent leur place au bout : `layout_topbar` la retire
        // (BARRE-2).
        layout_topbar(largeur, ui, typo, images)
    }
}

/// Le pointeur est-il dans cette boîte ?
fn contient(x: f32, y: f32, w: f32, h: f32, p: Pointer) -> bool {
    p.x >= x && p.x < x + w && p.y >= y && p.y < y + h
}

/// Rectangle d'un bouton de barre d'outils, échelle UI comprise.
fn box_of(btn: &TopbarButtonDef, scale: f32) -> ScaledRect {
    ScaledRect {
        x: btn.x,
        y: btn.y,
        w: btn.w,
        h: btn.h,
        scale,
    }
}

/// Un trait vertical d'un pixel, **posé sur la grille de pixels**.
///
/// Les boutons sont désormais mesurés, donc leurs abscisses sont fractionnaires. Un trait
/// d'un pixel à une abscisse fractionnaire s'étale en gris sur deux colonnes ; et dans un
/// build de debug, `tiny-skia` refuse par assertion le rectangle intérieur de largeur nulle
/// que produit son anti-aliasing sur ce cas. Arrondir est la seule bonne réponse aux deux.
fn draw_separator(pixmap: &mut PixmapMut, x: f32, y: f32, h: f32, color: Color) {
    if let Some(rect) = Rect::from_xywh(x.round(), y.round(), 1.0, h) {
        fill_crisp(pixmap, rect, color);
    }
}

fn render_topbar(
    pixmap: &mut PixmapMut,
    ui: &UiState,
    typo: &Typography,
    theme: &Theme,
    width: f32,
    layout: &TopbarLayout,
    survole: Option<usize>,
) {
    let s = ui.scale();
    let topbar_h = ui.topbar_height();
    // Le fond couvre la barre d'état ; le titre et les traits se centrent dessous (BORD-1).
    let marge = ui.marge_du_haut();
    let milieu = |haut: f32| marge + (topbar_h - marge - haut) / 2.0;

    // Fond et bordure inférieure : deux rectangles alignés, donc nets (SCALE-3).
    if let Some(rect) = Rect::from_xywh(0.0, 0.0, width, topbar_h) {
        fill_crisp(pixmap, rect, theme.bg_header);
    }
    if let Some(rect) = Rect::from_xywh(0.0, topbar_h - 1.0, width, 1.0) {
        fill_crisp(pixmap, rect, theme.border_subtle);
    }

    typo.draw_text(
        pixmap,
        "GLUCOSE",
        12.0 * s,
        milieu(14.0 * s),
        TextStyle {
            size: 14.0 * s,
            color: theme.text_primary,
            face: Face::Bold,
        },
    );

    for sep_x in &layout.separators {
        draw_separator(
            pixmap,
            *sep_x,
            milieu(20.0 * s),
            20.0 * s,
            theme.border_subtle,
        );
    }

    for (i, btn) in layout.buttons.iter().enumerate() {
        let state = btn.etat(survole == Some(i));
        if btn.is_tool {
            super::boutons::draw_tool_button(pixmap, theme, box_of(btn, s), btn.icon, state);
        } else {
            super::boutons::draw_action_button(
                pixmap,
                typo,
                theme,
                box_of(btn, s),
                btn.icon,
                btn.label,
                state,
            );
        }
        super::boutons::draw_pastille(pixmap, typo, theme, box_of(btn, s), btn.attend);
    }

    // Badge nombre d'images à droite
    if let Some((badge_x, ref badge_txt)) = layout.img_badge {
        typo.draw_text(
            pixmap,
            badge_txt,
            badge_x,
            (topbar_h - 11.0 * s) / 2.0,
            TextStyle {
                size: 11.0 * s,
                color: theme.badge_text,
                face: Face::Regular,
            },
        );
    }
}

#[cfg(test)]
mod tests;
