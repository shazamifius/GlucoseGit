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
//!   estompé par une lentille, désigné, éclairé, sa pastille effacée, son rang, la première ligne
//!   qu'il montre — et, s'il est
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
use glucose_core::arrow::Noeuds;
use glucose_core::geometry::Rect;
use glucose_core::quadtree::Noeud;
use glucose_core::store::Store;
use glucose_core::types::{
    Annotation, Board, BoardImage, BoardZone, CanvasFolder, Storyboard, StoryboardPanel, Viewport,
};

/// **Ce que la scène a montré à la dernière image**, que la suivante compare.
#[derive(Default)]
pub struct SondeDeLaScene {
    cadre: Option<Cadre>,
    /// Le regard sous lequel l'image d'avant s'est peinte.
    regard: Regard,
    noeuds: Liste<String, (Copie, Etat), Rect>,
    dessus: Liste<Morceau, (), Rect>,
    /// La vue n'a fait que glisser de pixels entiers depuis l'image d'avant (🐞 53) : la peinture
    /// décale l'image d'avant avant de repeindre ses régions.
    decale: Option<(i32, i32)>,
}

/// Une couleur sRGB, en octets — celle de l'avis de l'IA.
type Rgb = (u8, u8, u8);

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

/// **Ce qui change la place ou l'allure de tout** : la vue, et ce qui l'entoure. Le regard se
/// compare à part — deux regards qui posent les composants pareil se valent (🐞 53).
#[derive(Clone, PartialEq)]
struct Cadre {
    vue: Viewport,
    autour: Autour,
}

#[derive(Clone, PartialEq)]
struct Autour {
    tableau: String,
    fenetre: (u32, u32),
    bande: u32,
    theme: crate::theme::Theme,
    focus: Option<String>,
    /// Chaque minimisée visible : son rang, son échelle, son décalage.
    reduites: Vec<(u32, u64, (u64, u64))>,
    lecture: bool,
    choisies: (Option<String>, Option<String>),
    /// Ce que le tableau dessine hors de ses nœuds — ses zones, ses planches — et les domaines,
    /// dont la teinte colore ce qui les porte : rares à changer, ils repeignent tout.
    dessins: (Vec<BoardZone>, Vec<StoryboardPanel>, Vec<Storyboard>),
    domaines: Vec<glucose_core::types::Domain>,
    /// Les essais allumés (fiche 715) : en basculer un repeint tout.
    essais: crate::essais::Essais,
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
    /// L'opacité d'un lien — la souris le rapproche, le nombre de liens montrés le pâlit
    /// (LIEN-4) —, en niveaux d'écran : deux opacités à moins d'un 255ᵉ ne changent aucun pixel
    /// (`UN_NIVEAU`, fiche 103 ; sans quoi chaque frémissement de la souris salirait mille liens).
    opacite: Option<u8>,
    /// La lueur que l'IA donne à un nœud — sa couleur, et l'opacité que sa sûreté lui donne, en
    /// niveaux d'écran, comme le halo la peint (`halo::alpha_montre`) — et, d'une flèche, la
    /// teinte de ses deux bouts : un avis neuf de l'IA ne repeint que ce dont un pixel change.
    /// La sûreté brute dérive d'un cheveu à chaque avis recalculé (fiche 281) : comparée telle
    /// quelle, une couleur posée salissait la moitié de l'écran pour 608 pixels changés.
    lueur: Option<(Rgb, u8)>,
    bouts: Option<(Rgb, Rgb)>,
    /// Le texte qu'on écrit dans ce nœud : ce qu'il porte, sa sélection, son curseur montré.
    ecrit: Option<(String, glucose_core::text::Selection, bool)>,
    lumiere: bool,
    presence: f32,
    designe: Option<f32>,
    badge: Option<f32>,
    /// L'empreinte des passages qui le font briller, s'il y en a.
    eclaire: Option<u64>,
    /// Un texte posé sur quelque chose garde son papier (fiche 676) : ce qu'on glisse dessous le change en entier.
    pose: bool,
    /// La première ligne qu'un texte serré montre (🐞 214) : la molette la change, le document non.
    premiere_ligne: usize,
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
    /// Un « + » du nœud choisi, par son côté (fiche 666).
    Plus(glucose_core::plus::Cote),
    /// Une image qui arrive d'un dépôt web, par son numéro.
    Arrivage(u64),
    /// Le curseur d'un autre participant : son nom et sa couleur.
    Curseur(String, [u8; 3]),
    /// La marque d'une IA sur sa membrane : ce qu'elle dit.
    Acces(String),
    /// Le point d'un nœud qui attend d'être lu, par son rang.
    NonLu(usize),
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
        self.decale = None;
        self.noeuds.oublier();
        self.dessus.oublier();
    }

    /// **De combien de pixels l'image d'avant doit glisser** avant qu'on repeigne ses régions —
    /// pris une fois, comme la peinture le prend.
    pub fn prendre_le_decalage(&mut self) -> Option<(i32, i32)> {
        self.decale.take()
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
        let vide = self.noeuds.est_vide();
        // Le regard change au premier pas d'un geste, et à son arrêt : s'il pose les composants
        // pareil, l'image d'avant vaut encore (🐞 53).
        let pose = (self.cadre.as_ref()).is_some_and(|avant| {
            decalage::meme_pose((self.regard, avant.vue), (vue.regard, cadre.vue))
        });
        self.regard = vue.regard;
        self.decale = (self.cadre.as_ref())
            .and_then(|avant| cadre.decalage_depuis(avant))
            .filter(|_| pose && !vide);
        if let Some(d) = self.decale {
            // La vue n'a fait que glisser : l'image d'avant, décalée, vaut encore ; seule la bande
            // qu'elle découvre est à peindre (🐞 53).
            for bande in decalage::bandes_decouvertes(d, vue.fenetre, &cadre.vue) {
                sale.salir(bande);
            }
            self.cadre = Some(cadre);
        } else if self.cadre.as_ref() != Some(&cadre) || !pose || vide {
            // Rien à qui se comparer, ou tout a bougé : on retient l'image, et tout se repeint.
            sale.salissure = Salissure::Tout;
            self.cadre = Some(cadre);
        }
        let renderer: &Renderer = renderer;
        // Ce qui glisse se voit ailleurs que dans le document : la sonde le lit où il se voit,
        // et salit ainsi la place d'avant et celle d'après, exactement (🐞 57).
        let vues = renderer.vues_en_glissade(vue.store, None);
        // La sonde lit les tracés que le dessin lira, sans chercher d'itinéraire : chercher est le
        // travail de l'image, dans sa tranche (ITINERAIRE-2).
        renderer.itineraires.sans_chercher(|| {
            let lecteur = Lecteur::de(&vue, board, (renderer, &vues));
            self.noeuds.commencer();
            let principale = (rangs.as_slice(), (0.0, 0.0), 1.0);
            let reduites = sous_vues
                .iter()
                .map(|s| (s.rangs.as_slice(), s.decalage, s.echelle));
            for (rangs, decalage, echelle) in std::iter::once(principale).chain(reduites) {
                // Combien de liens cette passe montre : leur présence en dépend (LIEN-4).
                let liens = crate::renderer::arrow::presence::liens_a_l_ecran(rangs, board);
                for &rang in rangs {
                    let passe = (decalage, echelle, liens);
                    lecteur.noter(&mut self.noeuds, rang, passe, &mut sale);
                }
            }
            self.noeuds.finir(&mut |z| sale.salir(z));
            self.dessus.commencer();
            lecteur.noter_le_dessus(&mut self.dessus, &mut sale);
            self.dessus.finir(&mut |z| sale.salir(z));
        });
        // La lumière d'un essai va plus loin que la zone d'un nœud : quand il y en a une, ce qui change repeint tout.
        match vue.overlay.essais.un_seul() && !sale.salissure.est_propre() {
            true => Salissure::Tout,
            false => sale.salissure,
        }
    }
}

/// Ce dont la sonde a besoin pour lire un nœud.
struct Lecteur<'a> {
    store: &'a Store,
    board: &'a Board,
    overlay: &'a SceneOverlay<'a>,
    plus: &'a [glucose_core::plus::Plus],
    noeuds: crate::renderer::arrow::NoeudsDuRendu<'a>,
    vivante: Option<&'a (String, Rect)>,
    fenetre: (u32, u32),
    /// Pour mesurer ce qui garde sa taille d'écran (les arrivées, les curseurs) : la typographie
    /// et l'échelle de l'interface.
    ecran: (&'a crate::typography::Typography, f32),
    /// Ce que l'IA dit de chaque lien : sa sûreté pèse sur sa présence (LIEN-4).
    sens: &'a crate::renderer::sens::SensDesTextes,
    defilement: &'a crate::renderer::card::defile::Defilement,
    /// La densité du tampon, comme le rendu la prend (`UiState::scale`).
    densite: f32,
}

impl<'a> Lecteur<'a> {
    fn de(
        vue: &Vue<'a>,
        board: &'a Board,
        (renderer, vues): (&'a Renderer, &'a [(u32, glucose_core::quadtree::Vu)]),
    ) -> Self {
        Self {
            store: vue.store,
            board,
            overlay: vue.overlay,
            plus: &vue.ui.plus,
            noeuds: crate::renderer::arrow::NoeudsDuRendu {
                vues,
                ..renderer.noeuds_du_rendu(board)
            },
            vivante: renderer.boite_vivante.as_ref(),
            fenetre: vue.fenetre,
            ecran: (&renderer.typography, vue.ui.scale_factor),
            sens: &renderer.sens_des_textes,
            defilement: &renderer.defilement,
            densite: vue.ui.scale(),
        }
    }

    /// Un nœud visible, à sa place — dans une minimisée, là où elle le montre.
    fn noter(
        &self,
        liste: &mut Liste<String, (Copie, Etat), Rect>,
        rang: u32,
        ((dx, dy), k, liens): ((f64, f64), f64, usize),
        sale: &mut Sale,
    ) {
        let Some(n) = glucose_core::quadtree::noeud_vu(self.board, self.noeuds.vues, rang) else {
            return;
        };
        let encre = self.encre(n);
        let place = Rect {
            left: dx + k * encre.left,
            top: dy + k * encre.top,
            width: k * encre.width,
            height: k * encre.height,
        };
        let etat = self.etat(n, rang, (k, liens));
        let meme = |(copie, avant): &(Copie, Etat)| *avant == etat && copie.est(n);
        let neuf = || (n.id().to_owned(), (Copie::de(n), etat.clone()));
        liste.noter(n.id(), place, (meme, neuf), &mut |z| sale.salir(z));
    }

    /// Ce que le nœud montre : sa boîte — d'un texte, celle qu'on voit —, l'encre d'une membrane (son titre), le tracé d'une
    /// flèche — et la boîte vivante du texte qu'on écrit, qui grandit avant le document.
    fn encre(&self, n: Noeud<'_>) -> Rect {
        let encre = match n {
            Noeud::Image(i) => i.rect(),
            // Un texte, à la hauteur qu'il montre (🐞 214) : `None` pour les autres.
            Noeud::Annotation(a) => (self.noeuds.boite_montree(a))
                .unwrap_or_else(|| glucose_core::arrow::encre_vue(a, self.noeuds)),
            Noeud::Dossier(f) => f.rect(),
        };
        match self.vivante {
            Some((id, boite)) if id == n.id() => encre.union(*boite),
            _ => encre,
        }
    }

    fn etat(&self, n: Noeud<'_>, rang: u32, passe: (f64, usize)) -> Etat {
        let (store, o) = (self.store, self.overlay);
        let id = n.id();
        let choisi = store.selected_annotation_ids.contains(id)
            || store.selected_image_ids.contains(id)
            || store.selected_folder_ids.contains(id);
        let (lumiere, presence) = match n {
            // Ce que le dessin lit : une flèche suit les lentilles de ses deux bouts.
            Noeud::Annotation(a) => (
                crate::renderer::arrow::en_lumiere(store, o.survole, a),
                crate::renderer::estompe::de_l_annotation(
                    store,
                    (self.board, self.noeuds.index),
                    a,
                ),
            ),
            Noeud::Image(i) => (false, store.presence_d_une_image(i)),
            Noeud::Dossier(_) => (false, 1.0),
        };
        let valeur = |l: &[(String, f32)]| crate::animation::designation::de(l, id);
        Etat {
            rang,
            choisi,
            opacite: self.opacite(n, passe, lumiere),
            lueur: match n {
                Noeud::Annotation(a) => {
                    let (rgb, surete) = self.sens.lueur(a);
                    let eclat = crate::renderer::halo::Eclat::de(a, o.designees)
                        .allume(store.est_allume(id));
                    let presence = store.presence(a.regard());
                    Some((
                        rgb,
                        crate::renderer::halo::alpha_montre(eclat, surete, presence),
                    ))
                }
                _ => None,
            },
            bouts: self.bouts(n),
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
            pose: self.defilement.est_pose(id),
            premiere_ligne: self.defilement.premiere_ligne(id),
        }
    }

    /// **La teinte des deux bouts d'une flèche**, comme le dessin la lit (par l'index).
    fn bouts(&self, n: Noeud<'_>) -> Option<(Rgb, Rgb)> {
        let Noeud::Annotation(Annotation::Arrow {
            source_id,
            target_id,
            ..
        }) = n
        else {
            return None;
        };
        let index = self.noeuds.index?;
        let bout = |id: &Option<String>| {
            crate::renderer::arrow::couleur_d_un_bout(self.sens, (self.board, index), id.as_deref())
        };
        Some((bout(source_id), bout(target_id)))
    }

    /// **L'opacité d'un lien selon la main** (LIEN-4) : la souris qui s'approche le rallume — les
    /// mêmes fonctions que le dessin, à l'échelle de la passe (`k` dans une minimisée).
    fn opacite(&self, n: Noeud<'_>, (k, liens): (f64, usize), lumiere: bool) -> Option<u8> {
        let Noeud::Annotation(a @ Annotation::Arrow { .. }) = n else {
            return None;
        };
        let densite = self.densite;
        let zoom = self.store.viewport().scale * k;
        let lecture = crate::renderer::scale::WorldScale::new(zoom, densite).lecture();
        let surete = self.sens.surete_d_un_lien(a);
        let souris = self.overlay.souris;
        let regle = (liens, lecture, surete);
        use crate::renderer::arrow::presence::{opacite, presence_qui_compte};
        let presence = presence_qui_compte(a, self.noeuds, souris, regle);
        let niveaux = opacite(lumiere, presence, lecture) * 255.0;
        Some(niveaux.round().clamp(0.0, 255.0) as u8)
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
        for p in self.plus {
            let demi = glucose_core::plus::PRISE_A_LA_SOURIS * f64::from(self.densite) / vp.scale;
            noter(Morceau::Plus(p.cote), p.carre(demi));
        }
        let (typo, echelle) = self.ecran;
        let au_monde = |(x, y, l, h): (f32, f32, f32, f32)| {
            let (gauche, haut) = vp.vers_le_monde((f64::from(x), f64::from(y)));
            let (l, h) = (f64::from(l) / vp.scale, f64::from(h) / vp.scale);
            Rect::new(gauche, haut, l, h)
        };
        for a in o.arrivages {
            let (_, pilule) = crate::renderer::arrivage::marqueur(typo, a, (&vp, echelle));
            noter(Morceau::Arrivage(a.numero), au_monde(pilule));
        }
        for m in o.acces {
            noter(Morceau::Acces(m.texte.clone()), au_monde(m.place));
        }
        for (i, &(x, y, r)) in o.non_lus.iter().enumerate() {
            // Un pixel de plus autour : son bord est adouci.
            let (r, cote) = (r + 1.0, 2.0 * (r + 1.0));
            noter(Morceau::NonLu(i), au_monde((x - r, y - r, cote, cote)));
        }
        for c in o.curseurs {
            let place = au_monde(crate::renderer::curseurs::emprise(typo, c, (&vp, echelle)));
            noter(Morceau::Curseur(c.nom.clone(), c.couleur), place);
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

mod cadre;
mod decalage;
#[cfg(test)]
mod tests;
