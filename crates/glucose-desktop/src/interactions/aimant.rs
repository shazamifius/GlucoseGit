//! **L'aimant ne regarde que ses voisines, et ce que l'écran montre** (SNAP-4).
//!
//! Son retour du 29/09 : *« le système actuel de l'aimant est assez chiant, même pour les
//! créateurs : quand on a trop de nœuds, c'est juste invivable pour positionner ce qu'on
//! souhaite »* — et, dézoomé, glisser ne doit pas ralentir parce qu'on voit beaucoup. Il a
//! demandé les deux ensemble : **ce qu'on voit à l'écran**, et **une limitation** aux plus
//! pertinents, les proches.
//!
//! Les deux se tiennent sans aucun nombre choisi :
//!
//! * **l'écran** borne ce qu'on demande à l'index — la colonne et la rangée du rectangle,
//!   coupées au bord de la fenêtre ; ce qui n'est pas à l'écran n'aimante pas, et un guide ne
//!   montre jamais une ligne dont on ne voit pas la raison ;
//! * **les voisines** ([`Lignes::des_voisines`]) — la plus proche dans chacune des quatre
//!   directions — sont les seules qui aimantent : quatre boîtes au plus, douze lignes par axe,
//!   quel que soit le nombre de nœuds à l'écran.
//!
//! **Ce qu'une autre membrane contient n'aimante pas** (SNAP-5, fiche 465) : seuls tirent les nœuds
//! libres, et ceux des membranes où l'on est — le centre dedans, la loi du dépôt. Une membrane pleine
//! glissée sur une autre s'aligne sur elle, jamais sur les petits textes qu'elle porte.
//!
//! **Un texte aimante, et s'aimante, à la hauteur qu'il montre** (🐞 201, fiche 456) : ses voisines
//! s'alignent sur le bord qu'on voit, et le sien suit la place où la main le tient.
//!
//! Le coût d'un mouvement est celui de deux requêtes de l'index sur une bande de l'écran : il
//! ne dépend ni du document, ni de ce qu'on voit hors de la colonne et de la rangée.

use crate::app::GlucoseApp;
use crate::params::Tenu;
use crate::renderer::scene::fantome::rayon;
use glucose_core::arrow::Noeuds;
use glucose_core::quadtree::noeud_au_rang;
use glucose_core::quadtree::Noeud;
use glucose_core::smart_align::{
    snap_move_sur, union_rect, AlignRect, Lignes, MoveSnap, SnapGuides, SnapOptions,
};
use glucose_core::store::pousser::hauteur_montree;
use glucose_core::types::Annotation;
use std::collections::HashSet;

/// **La base d'un glisser**, notée à l'appui : ce que l'aimant regarde — les boîtes de ce qui est
/// emporté. Ce que chaque pas salit, la sonde de la scène le trouve (fiche 281) : l'encre de ce
/// qui bouge, le titre des membranes et les flèches qui s'y accrochent compris.
#[derive(Debug, Clone, PartialEq)]
pub struct BaseDuGlisser {
    /// Les boîtes enregistrées, réunies.
    boite: AlignRect,
    /// Les textes choisis qui demandent plus que leur boîte : leur boîte, et leur besoin.
    debordent: Vec<(AlignRect, f64)>,
}

impl BaseDuGlisser {
    /// La hauteur que montrera chaque texte qui déborde, une fois déplacé de `(dx, dy)` : un mur
    /// l'arrête plus ou moins haut selon la place.
    fn hauteurs(&self, (dx, dy): (f64, f64), murs: &[AlignRect]) -> Vec<f64> {
        (self.debordent.iter())
            .map(|(r, besoin)| {
                let la = AlignRect {
                    left: r.left + dx,
                    top: r.top + dy,
                    ..*r
                };
                hauteur_montree(la, *besoin, murs)
            })
            .collect()
    }

    /// Ce qu'on verra de la sélection déplacée de `(dx, dy)`, ses textes à ces hauteurs.
    fn montree(&self, (dx, dy): (f64, f64), hauteurs: &[f64]) -> AlignRect {
        let bas = (self.debordent.iter().zip(hauteurs))
            .map(|((r, _), h)| r.top + h - self.boite.top)
            .fold(self.boite.height, f64::max);
        AlignRect {
            left: self.boite.left + dx,
            top: self.boite.top + dy,
            width: self.boite.width,
            height: bas,
        }
    }
}

impl GlucoseApp {
    /// La base d'un glisser qui emporte ces boîtes. Un texte y montre peut-être plus que la sienne ;
    /// le contenu d'une membrane n'y compte pas : c'est elle qu'on aligne.
    pub(crate) fn base_du_glisser(&self, boites: &[AlignRect]) -> Option<BaseDuGlisser> {
        let choisis = &self.store.selected_annotation_ids;
        let debordent = (self.store.active_board().into_iter())
            .flat_map(|b| choisis.iter().filter_map(|id| b.annotation(id)))
            .filter_map(|a| {
                let (boite, besoin) = (a.rect()?, self.renderer.besoin_d_un_texte(a)?);
                (besoin > boite.height).then_some((boite, besoin))
            })
            .collect();
        union_rect(boites).map(|boite| BaseDuGlisser { boite, debordent })
    }

    /// **Où l'aimant tire la sélection, déplacée de `brut` par la main** (SNAP-1). Une fonction de la
    /// main seule, jamais de l'image d'avant : le même point tire toujours pareil, même près d'un mur
    /// où la hauteur d'un texte change avec sa place. Si elle change encore à l'arrivée, son bas et
    /// son milieu ne seraient plus où l'aimant les a mis : son haut seul s'aligne en hauteur.
    pub(crate) fn aimanter_le_glisser(&mut self, brut: (f64, f64)) -> Option<MoveSnap> {
        let base = self.glisser.base.clone()?;
        let hauteurs = base.hauteurs(brut, self.renderer.defilement.murs());
        let propose = base.montree(brut, &hauteurs);
        // Les voisines de la sélection, parmi ce que l'écran montre (SNAP-4).
        let exclus = std::mem::take(&mut self.glisser.exclus);
        let lignes = self.lignes_d_aimant(propose, &exclus);
        self.glisser.exclus = exclus;
        let options = self.options_d_aimant();
        let snap = snap_move_sur(propose, &lignes, options);
        let arrivee = (brut.0 + snap.dx, brut.1 + snap.dy);
        if base.hauteurs(arrivee, self.renderer.defilement.murs()) == hauteurs {
            return Some(snap);
        }
        let haut_seul = AlignRect {
            height: 0.0,
            ..propose
        };
        Some(snap_move_sur(haut_seul, &lignes, options))
    }

    /// **Ce que l'aimant propose à la main qui a mené la sélection en `brut`** : un fantôme et ses
    /// guides ; ce qu'elle tient ne bouge pas d'un pixel. Rien au point de départ : ce qui n'a pas
    /// bougé n'a rien à aligner. Rien non plus au-dessus d'un dossier, qui va la ranger.
    pub(crate) fn proposer_une_place(&mut self, brut: (f64, f64), axe: Option<super::drag::Axe>) {
        self.active_guides = SnapGuides::default();
        self.glisser.fantome = None;
        // L'aimant regarde les voisines du monde : rien à aligner dans une minimisée.
        if !self.ui.smart_align || self.glisser.reduction.is_some() {
            return;
        }
        let Some(snap) = self.aimanter_le_glisser(brut) else {
            return;
        };
        let libre = brut != (0.0, 0.0) && self.glisser.depot.is_none();
        // `Maj` tenu, l'aimant ne ramène pas sur l'axe qu'on a quitté.
        let sur = |a| libre && axe.is_none_or(|tenu| tenu == a);
        let lignes = (
            (snap.guides.x.is_some() && sur(super::drag::Axe::Horizontal))
                .then_some(brut.0 + snap.dx),
            (snap.guides.y.is_some() && sur(super::drag::Axe::Vertical))
                .then_some(brut.1 + snap.dy),
        );
        let instant = (self.options_d_aimant().seuil(), self.horloge_ms());
        let montre = self.glisser.propose.suivre(brut, lignes, instant, false);
        if montre == (None, None) {
            return;
        }
        self.active_guides = SnapGuides {
            x: snap.guides.x.filter(|_| montre.0.is_some()),
            y: snap.guides.y.filter(|_| montre.1.is_some()),
        };
        let la = (montre.0.unwrap_or(brut.0), montre.1.unwrap_or(brut.1));
        let murs = self.renderer.defilement.murs();
        self.glisser.fantome =
            (self.glisser.base.as_ref()).map(|b| b.montree(la, &b.hauteurs(la, murs)));
    }

    /// **Le lâcher accepte le fantôme** : la sélection y glisse, dans le même geste.
    pub(crate) fn poser_sur_le_fantome(&mut self, board: &str) {
        let brut = self.glisser.applique;
        let (x, y) = self.glisser.propose.au_lacher(self.doigt_qui_se_leve());
        let la = (x.unwrap_or(brut.0), y.unwrap_or(brut.1));
        if la == brut {
            return;
        }
        self.en_glissant(board, |app| {
            app.store.glisser_la_selection(board, la);
        });
        self.glisser.applique = la;
    }

    /// L'heure, si le geste finit parce qu'un doigt se lève : il glisse un peu en partant.
    pub(crate) fn doigt_qui_se_leve(&self) -> Option<f64> {
        self.toucher.se_leve.then(|| self.horloge_ms())
    }

    /// **Le fantôme du geste en cours** : où le lâcher poserait ce que la main tient.
    pub(crate) fn fantome_du_geste(&self) -> Option<super::placement::Fantome> {
        let tire = self.resize_session.as_ref().and_then(|s| s.fantome);
        Some(super::placement::Fantome {
            rect: self.glisser.fantome.or(tire)?,
            guides: self.active_guides.clone(),
            tenu: self.ce_que_la_main_tient(),
        })
    }

    /// Ce que la main déplace ou agrandit, là où on le voit. Plusieurs nœuds se tiennent par leur
    /// cadre, dont les coins sont droits.
    fn ce_que_la_main_tient(&self) -> Option<Tenu> {
        let board = self.store.active_board()?;
        let noeuds = self.renderer.noeuds_du_rendu(board);
        let celui = |id: &str| {
            let rang = noeuds.index?.rang_de(id)?;
            noeud_au_rang(board, rang).filter(|noeud| noeud.id() == id)
        };
        if let Some(s) = &self.resize_session {
            let noeud = celui(s.target.id())?;
            let montree = match noeud {
                Noeud::Annotation(a) => noeuds.boite_montree(a),
                _ => None,
            };
            return Some(Tenu {
                boite: montree.or_else(|| noeud.rect())?,
                rayon: rayon(&noeud),
            });
        }
        let base = self.glisser.base.as_ref()?;
        let ici = self.glisser.applique;
        let store = &self.store;
        let mut choisis = (store.selected_image_ids.iter())
            .chain(&store.selected_annotation_ids)
            .chain(&store.selected_folder_ids);
        let seul = choisis.next().filter(|_| choisis.next().is_none());
        let noeud = seul.and_then(|id| celui(id));
        Some(Tenu {
            boite: base.montree(ici, &base.hauteurs(ici, self.renderer.defilement.murs())),
            rayon: noeud.as_ref().map_or(0.0, rayon),
        })
    }

    /// Les options de l'aimant à l'échelle présente : son seuil est en pixels logiques (DPI-1).
    pub(crate) fn options_d_aimant(&self) -> SnapOptions {
        SnapOptions {
            scale: self.zoom_logique(),
            ..Default::default()
        }
    }

    /// **Les lignes qui aimantent `rect`** : celles de ses voisines, parmi ce que l'écran montre
    /// dans sa colonne et dans sa rangée, sans ce que le geste emporte (`exclus`).
    pub(crate) fn lignes_d_aimant(&mut self, rect: AlignRect, exclus: &HashSet<String>) -> Lignes {
        let seuil = self.options_d_aimant().seuil();
        let vp = self.store.viewport();
        let (largeur, hauteur) = self.taille_de_la_fenetre();
        let (x0, y0) = vp.vers_le_monde((0.0, f64::from(self.ui.header_height())));
        let (x1, y1) = vp.vers_le_monde((f64::from(largeur), f64::from(hauteur)));
        // La colonne et la rangée du rectangle, au seuil près, coupées au bord de l'écran.
        let colonne = (
            (rect.left - seuil).max(x0),
            y0,
            (rect.right() + seuil).min(x1),
            y1,
        );
        let rangee = (
            x0,
            (rect.top - seuil).max(y0),
            x1,
            (rect.bottom() + seuil).min(y1),
        );
        let mut rangs = Vec::new();
        for (a, b, c, d) in [colonne, rangee] {
            if a < c && b < d {
                rangs.extend(self.renderer.rangs_du_present(&self.store, (a, b, c, d)));
            }
        }
        rangs.sort_unstable();
        rangs.dedup();
        let Some(board) = self.store.active_board() else {
            return Lignes::AUCUNE;
        };
        // Ce qui a une boîte — photo, carte, note, membrane, dossier ; une flèche n'en a pas —,
        // sans ce que le geste emporte.
        let noeuds = self.renderer.noeuds_du_rendu(board);
        let candidats: Vec<Noeud> = (rangs.into_iter())
            .filter_map(|k| noeud_au_rang(board, k))
            .filter(|noeud| !exclus.contains(noeud.id()))
            .collect();
        let ici = membranes_autour(&candidats, rect);
        let cibles: Vec<AlignRect> = candidats
            .into_iter()
            .filter(|noeud| noeud.membrane().is_none_or(|m| ici.contains(m)))
            // La boîte qu'on voit. L'index range l'enregistrée : une voisine dont seule la partie qui
            // dépasse est dans la rangée n'y est pas (🐞 215).
            .filter_map(|noeud| match noeud {
                Noeud::Annotation(a) => noeuds.boite_montree(a).or_else(|| a.rect()),
                _ => noeud.rect(),
            })
            .collect();
        Lignes::des_voisines(rect, &cibles, seuil)
    }
}

/// Les membranes où `rect` est : celles qui portent son centre, comme au dépôt
/// ([`glucose_core::membrane_space::reconcile_membership`]).
fn membranes_autour<'a>(candidats: &[Noeud<'a>], rect: AlignRect) -> HashSet<&'a str> {
    let (cx, cy) = (rect.left + rect.width / 2.0, rect.top + rect.height / 2.0);
    (candidats.iter())
        .filter_map(|noeud| match noeud {
            Noeud::Annotation(a @ Annotation::Membrane { .. }) => Some((a.id(), a.rect()?)),
            _ => None,
        })
        .filter(|(_, r)| (r.left..=r.right()).contains(&cx) && (r.top..=r.bottom()).contains(&cy))
        .map(|(id, _)| id)
        .collect()
}

#[cfg(test)]
#[path = "aimant_tests.rs"]
mod tests;
