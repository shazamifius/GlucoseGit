//! **La scène se liste** (🐞 50, fiche 281) : chaque nœud visible, son contenu et sa place ; ce
//! qui se pose dessus ; et ce qui change toute l'image d'un coup.
//!
//! # Trois listes, trois réponses
//!
//! * **Le cadre** ([`Cadre`]) : la vue, la fenêtre, le thème, le regard, le focus, les
//!   minimisées, la lecture, la zone et la case choisies. Ils changent la place ou l'allure de
//!   tout : s'il change, tout se repeint — c'est la seule réponse juste, pas une prudence.
//! * **Les nœuds** : un nœud se compare à sa copie d'avant (sa donnée entière, telle que le
//!   document la tient : tout champ ajouté demain compte sans qu'on y pense) et à son état —
//!   ce que la scène lit ailleurs que dans sa donnée : choisi, survolé, écrit, allumé (une
//!   flèche dont un bout est choisi ou survolé, `en_lumiere`, la même fonction que le dessin),
//!   estompé par une lentille, désigné, éclairé, sa pastille effacée, son rang — et, s'il est
//!   le texte qu'on écrit, ce qu'il porte, sa sélection et son curseur. Sa place est son
//!   encre — une flèche, son tracé ancré ; dans une minimisée, là où elle le montre : le texte
//!   qu'on écrit dans un nœud réduit se repeint là où il se voit, pas à sa place vraie.
//! * **Ce qui se pose dessus** : le rectangle élastique, les guides de l'aimant, le fantôme, le
//!   gabarit, le dossier où lâcher, le cadre du groupe.
//!
//! # Ce qu'elle ne regarde pas, et pourquoi
//!
//! Ce qui change sans geste de la main se déclare là où il arrive, comme avant : une photo qui
//! finit de charger, la famille qu'une IA trouve à un texte, le curseur d'un autre participant,
//! une image qui arrive d'un dépôt, la souris qui rapproche les liens (LIEN-4, que le survol
//! suit déjà : `la_main_change_un_lien`). La sonde remplace ce que la main déclarait — l'appui,
//! le relâchement, le glisser, le rectangle élastique.

use super::Liste;
use crate::params::SceneOverlay;
use crate::renderer::{Regard, Renderer};
use crate::salissure::Salissure;
use crate::ui::UiState;
use glucose_core::geometry::Rect;
use glucose_core::quadtree::Noeud;
use glucose_core::store::Store;
use glucose_core::types::{Annotation, Board, BoardImage, CanvasFolder, Viewport};

/// **Ce que la scène a montré à la dernière image**, que la suivante compare.
#[derive(Default)]
pub struct SondeDeLaScene {
    cadre: Option<Cadre>,
    noeuds: Liste<String, (Copie, Etat), Rect>,
    dessus: Liste<Morceau, (), Rect>,
}

/// Ce que la sonde lit à cette image.
pub struct Vue<'a> {
    pub store: &'a Store,
    pub ui: &'a UiState,
    pub overlay: &'a SceneOverlay<'a>,
    pub fenetre: (u32, u32),
    pub regard: Regard,
}

impl<'a> Vue<'a> {
    pub fn de(
        (store, ui, overlay): (&'a Store, &'a UiState, &'a SceneOverlay<'a>),
        fenetre: (u32, u32),
        regard: Regard,
    ) -> Self {
        Self {
            store,
            ui,
            overlay,
            fenetre,
            regard,
        }
    }
}

/// **Ce qui change la place ou l'allure de tout.**
#[derive(Clone, PartialEq)]
struct Cadre {
    tableau: String,
    vue: Viewport,
    fenetre: (u32, u32),
    bande: u32,
    theme: crate::theme::Theme,
    regard: Regard,
    focus: Option<String>,
    /// Chaque minimisée visible : son rang, son échelle, son décalage.
    reduites: Vec<(u32, u64, (u64, u64))>,
    lecture: bool,
    choisies: (Option<String>, Option<String>),
}

/// La donnée d'un nœud, telle que le document la tient.
#[derive(Clone, PartialEq)]
enum Copie {
    Image(BoardImage),
    Annotation(Annotation),
    Dossier(CanvasFolder),
}

impl Copie {
    fn de(n: Noeud<'_>) -> Self {
        match n {
            Noeud::Image(i) => Self::Image(i.clone()),
            Noeud::Annotation(a) => Self::Annotation(a.clone()),
            Noeud::Dossier(f) => Self::Dossier(f.clone()),
        }
    }

    /// Ce nœud est-il encore celui-ci, champ pour champ ?
    fn est(&self, n: Noeud<'_>) -> bool {
        match (self, n) {
            (Self::Image(a), Noeud::Image(b)) => a == b,
            (Self::Annotation(a), Noeud::Annotation(b)) => a == b,
            (Self::Dossier(a), Noeud::Dossier(b)) => a == b,
            _ => false,
        }
    }
}

/// **Ce que la scène lit d'un nœud ailleurs que dans sa donnée.**
#[derive(Clone, PartialEq)]
struct Etat {
    rang: u32,
    choisi: bool,
    survole: bool,
    /// Le texte qu'on écrit dans ce nœud : ce qu'il porte, sa sélection, son curseur montré.
    ecrit: Option<(String, glucose_core::text::Selection, bool)>,
    lumiere: bool,
    presence: f32,
    designe: Option<f32>,
    badge: Option<f32>,
    /// L'empreinte des passages qui le font briller, s'il y en a.
    eclaire: Option<u64>,
}

/// Un morceau de ce qui se pose sur la scène.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Morceau {
    Rectangle,
    GuideX(usize),
    GuideY(usize),
    Fantome,
    Gabarit(usize),
    Depot,
    Groupe,
}

/// **Ce qui s'est sali** : des zones du monde, jusqu'à ce que leur aire passe la moitié de la
/// fenêtre — au-delà, les régions refuseraient de toute façon (`Salissure::regions`), et
/// fondre des milliers de zones coûterait plus que l'image qu'elles évitent.
struct Sale {
    salissure: Salissure,
    aire: f64,
    plafond: f64,
    echelle: f64,
}

impl Sale {
    fn nouvelle(fenetre: (u32, u32), echelle: f64) -> Self {
        Self {
            salissure: Salissure::Rien,
            aire: 0.0,
            plafond: f64::from(fenetre.0) * f64::from(fenetre.1) / 2.0,
            echelle,
        }
    }

    fn salir(&mut self, zone: Rect) {
        if self.salissure == Salissure::Tout {
            return;
        }
        self.aire += zone.width * zone.height * self.echelle * self.echelle;
        let sale = std::mem::replace(&mut self.salissure, Salissure::Rien);
        self.salissure = if self.aire > self.plafond {
            Salissure::Tout
        } else {
            sale.avec(zone)
        };
    }
}

impl SondeDeLaScene {
    /// **Oublie l'image d'avant** : elle a été peinte sans la sonde (la carte graphique), et ce
    /// qu'elle montre, la sonde ne l'a pas vu. La prochaine comparaison dira `Tout`.
    pub fn oublier(&mut self) {
        self.cadre = None;
        self.noeuds.oublier();
        self.dessus.oublier();
    }

    /// **Ce qui a changé depuis la dernière image** — et la sonde retient celle-ci.
    pub fn comparer(&mut self, renderer: &mut Renderer, vue: Vue<'_>) -> Salissure {
        let Some(board) = vue.store.active_board() else {
            self.oublier();
            return Salissure::Tout;
        };
        let header_h = vue.ui.header_height();
        let (rangs, sous_vues) =
            renderer.visibles_de_l_image(vue.store, vue.fenetre, header_h, vue.regard);
        let cadre = Cadre::de(&vue, board, renderer, &sous_vues);
        let mut sale = Sale::nouvelle(vue.fenetre, cadre.vue.scale);
        let neuf = self.cadre.as_ref() != Some(&cadre) || self.noeuds.est_vide();
        if neuf {
            // Rien à qui se comparer, ou tout a bougé : on retient l'image, et tout se repeint.
            sale.salissure = Salissure::Tout;
            self.cadre = Some(cadre);
        }
        let renderer: &Renderer = renderer;
        // La sonde lit les tracés que le dessin lira, sans chercher d'itinéraire : chercher est le
        // travail de l'image, dans sa tranche (ITINERAIRE-2).
        renderer.itineraires.sans_chercher(|| {
            let lecteur = Lecteur::de(&vue, board, renderer);
            self.noeuds.commencer();
            let principale = (rangs.as_slice(), (0.0, 0.0), 1.0);
            let reduites = sous_vues
                .iter()
                .map(|s| (s.rangs.as_slice(), s.decalage, s.echelle));
            for (rangs, decalage, echelle) in std::iter::once(principale).chain(reduites) {
                for &rang in rangs {
                    lecteur.noter(&mut self.noeuds, rang, (decalage, echelle), &mut sale);
                }
            }
            self.noeuds.finir(&mut |z| sale.salir(z));
            self.dessus.commencer();
            lecteur.noter_le_dessus(&mut self.dessus, &mut sale);
            self.dessus.finir(&mut |z| sale.salir(z));
        });
        sale.salissure
    }
}

impl Cadre {
    fn de(
        vue: &Vue<'_>,
        board: &Board,
        renderer: &Renderer,
        sous_vues: &[crate::renderer::reduites::SousVue],
    ) -> Self {
        let reduites = sous_vues
            .iter()
            .map(|s| {
                (
                    s.cadre,
                    s.echelle.to_bits(),
                    (s.decalage.0.to_bits(), s.decalage.1.to_bits()),
                )
            })
            .collect();
        Self {
            tableau: board.id.clone(),
            vue: vue.store.viewport(),
            fenetre: vue.fenetre,
            bande: vue.ui.header_height().to_bits(),
            theme: renderer.theme.clone(),
            regard: vue.regard,
            focus: renderer.focus.membrane().map(str::to_owned),
            reduites,
            lecture: vue.ui.lecture.is_some(),
            choisies: (
                vue.ui.zones.choisie.clone(),
                vue.ui.storyboard.choisie.clone(),
            ),
        }
    }
}

/// Ce dont la sonde a besoin pour lire un nœud.
struct Lecteur<'a> {
    store: &'a Store,
    board: &'a Board,
    overlay: &'a SceneOverlay<'a>,
    noeuds: crate::renderer::arrow::NoeudsDuRendu<'a>,
    vivante: Option<&'a (String, Rect)>,
    fenetre: (u32, u32),
}

impl<'a> Lecteur<'a> {
    fn de(vue: &Vue<'a>, board: &'a Board, renderer: &'a Renderer) -> Self {
        Self {
            store: vue.store,
            board,
            overlay: vue.overlay,
            noeuds: renderer.noeuds_du_rendu(board),
            vivante: renderer.boite_vivante.as_ref(),
            fenetre: vue.fenetre,
        }
    }

    /// Un nœud visible, à sa place — dans une minimisée, là où elle le montre.
    fn noter(
        &self,
        liste: &mut Liste<String, (Copie, Etat), Rect>,
        rang: u32,
        ((dx, dy), k): ((f64, f64), f64),
        sale: &mut Sale,
    ) {
        let Some(n) = glucose_core::quadtree::noeud_au_rang(self.board, rang) else {
            return;
        };
        let encre = self.encre(n);
        let place = Rect {
            left: dx + k * encre.left,
            top: dy + k * encre.top,
            width: k * encre.width,
            height: k * encre.height,
        };
        let etat = self.etat(n, rang);
        let meme = |(copie, avant): &(Copie, Etat)| *avant == etat && copie.est(n);
        let neuf = || (n.id().to_owned(), (Copie::de(n), etat.clone()));
        liste.noter(n.id(), place, (meme, neuf), &mut |z| sale.salir(z));
    }

    /// Ce que le nœud montre : sa boîte, l'encre d'une membrane (son titre), le tracé d'une
    /// flèche — et la boîte vivante du texte qu'on écrit, qui grandit avant le document.
    fn encre(&self, n: Noeud<'_>) -> Rect {
        let encre = match n {
            Noeud::Image(i) => i.rect(),
            Noeud::Annotation(a) => glucose_core::arrow::encre_vue(a, self.noeuds),
            Noeud::Dossier(f) => f.rect(),
        };
        match self.vivante {
            Some((id, boite)) if id == n.id() => encre.union(*boite),
            _ => encre,
        }
    }

    fn etat(&self, n: Noeud<'_>, rang: u32) -> Etat {
        let (store, o) = (self.store, self.overlay);
        let id = n.id();
        let choisi = store.selected_annotation_ids.contains(id)
            || store.selected_image_ids.contains(id)
            || store.selected_folder_ids.contains(id);
        let (lumiere, presence) = match n {
            Noeud::Annotation(a) => (
                crate::renderer::arrow::en_lumiere(store, o.survole, a),
                store.presence(a.regard()),
            ),
            Noeud::Image(i) => (false, store.presence_d_une_image(i)),
            Noeud::Dossier(_) => (false, 1.0),
        };
        let valeur = |l: &[(String, f32)]| l.iter().find(|(c, _)| c == id).map(|(_, v)| *v);
        Etat {
            rang,
            choisi,
            survole: o.survole == Some(id),
            ecrit: o
                .editing
                .filter(|e| e.ann_id == id)
                .map(|e| (e.buffer.clone(), e.selection, e.curseur_visible)),
            lumiere,
            presence,
            designe: valeur(o.designees),
            badge: valeur(o.badges),
            eclaire: empreinte_des_eclairages(o.eclairages, id),
        }
    }

    /// Ce qui se pose sur la scène, chaque morceau à sa place.
    fn noter_le_dessus(&self, liste: &mut Liste<Morceau, (), Rect>, sale: &mut Sale) {
        let mut noter = |m: Morceau, place: Rect| {
            let rien = (|_: &()| true, || (m.clone(), ()));
            liste.noter(&m, place, rien, &mut |z| sale.salir(z));
        };
        let o = self.overlay;
        if let Some((x0, y0, x1, y1)) = o.selection_box {
            noter(Morceau::Rectangle, rect_de(x0, y0, x1, y1));
        }
        let vp = self.store.viewport();
        for (i, trait_) in traits_des_guides(o.guides, &vp, self.fenetre)
            .into_iter()
            .enumerate()
        {
            noter(trait_.0.morceau(i), trait_.1);
        }
        let poses = o.fantome.iter().map(|r| (Morceau::Fantome, *r));
        let poses = poses.chain(o.depot.iter().map(|r| (Morceau::Depot, *r)));
        let poses = poses.chain(
            o.gabarit
                .iter()
                .enumerate()
                .map(|(i, r)| (Morceau::Gabarit(i), *r)),
        );
        for (m, r) in poses {
            noter(m, r);
        }
        let tableau = self.board.id.as_str();
        if let Some(groupe) = self.store.emprise_du_groupe(tableau) {
            noter(Morceau::Groupe, groupe);
        }
    }
}

/// L'empreinte des passages qui font briller ce nœud — `None` s'il ne brille pas.
fn empreinte_des_eclairages(eclairages: &[crate::params::Eclairage], id: &str) -> Option<u64> {
    use std::hash::{Hash, Hasher};
    let mut miens = eclairages.iter().filter(|e| e.carte == id).peekable();
    miens.peek()?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for e in miens {
        (&e.plages, e.teinte).hash(&mut h);
    }
    Some(h.finish())
}

fn rect_de(x0: f64, y0: f64, x1: f64, y1: f64) -> Rect {
    Rect {
        left: x0.min(x1),
        top: y0.min(y1),
        width: (x1 - x0).abs(),
        height: (y1 - y0).abs(),
    }
}

/// Un guide vertical (`X`) ou horizontal (`Y`).
#[derive(Clone, Copy)]
enum Axe {
    X,
    Y,
}

impl Axe {
    fn morceau(self, i: usize) -> Morceau {
        match self {
            Self::X => Morceau::GuideX(i),
            Self::Y => Morceau::GuideY(i),
        }
    }
}

/// **Le trait de chaque guide**, d'un bord de la fenêtre à l'autre, sur deux pixels d'écran :
/// le pixel du trait (`renderer::scene::traits_des_guides`) tombe à moins d'un pixel de sa
/// place vraie, d'un côté ou de l'autre.
fn traits_des_guides(
    guides: &glucose_core::smart_align::SnapGuides,
    vp: &Viewport,
    (l, h): (u32, u32),
) -> Vec<(Axe, Rect)> {
    let (l, h) = (f64::from(l) / vp.scale, f64::from(h) / vp.scale);
    let (gauche, haut) = (-vp.x / vp.scale, -vp.y / vp.scale);
    let trait_ = 2.0 / vp.scale;
    let verticaux = guides.x.iter().flatten().map(|&x| {
        let r = Rect::new(x - trait_ / 2.0, haut, trait_, h);
        (Axe::X, r)
    });
    let horizontaux = guides.y.iter().flatten().map(|&y| {
        let r = Rect::new(gauche, y - trait_ / 2.0, l, trait_);
        (Axe::Y, r)
    });
    verticaux.chain(horizontaux).collect()
}

#[cfg(test)]
mod tests;
