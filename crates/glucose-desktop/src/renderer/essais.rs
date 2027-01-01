//! **Les lumières des essais** (fiche 715) : ce qui se pose après les lueurs de tous les jours, sous les cartes, quand un essai est
//! allumé. Aucune ne touche au papier ni aux lettres.
//!
//! Une [`Lumiere`] dit où elle s'arrête et quelle loi la calcule. La loi s'écrit deux fois, ici et dans `present/essais_gpu` : une
//! épreuve compare les deux images.

mod fenetre;
pub(crate) mod grain;
pub(crate) mod lampe;
mod pixels;
mod sujets;
mod trace;
mod tube;
pub(crate) mod vignette;

pub(crate) use fenetre::{eclaire, Fenetre};
pub(crate) use pixels::peindre;
pub(crate) use sujets::un_texte_a_des_couleurs;
pub(crate) use tube::a_une_couleur_choisie;

use super::{card, PaintKit, TextEditSession};
use crate::essais::Essai;
use crate::params::{SceneOverlay, ViewPass};
use glucose_core::membrane_forme::Arrondi;
use glucose_core::store::Store;
use glucose_core::types::Annotation;
use tiny_skia::PixmapMut;

/// Ce qu'on repeint de l'écran : gauche, haut, largeur, hauteur.
pub(super) type Zone = (f32, f32, f32, f32);

/// Ce qu'une lumière occupe pour la carte graphique, en quatuors.
pub(crate) const VECTEURS: usize = 18;

/// **Une lumière autour d'un bloc**, en pixels d'écran.
#[derive(Debug, Clone, PartialEq)]
pub struct Lumiere {
    /// La carte qu'elle entoure, et sous laquelle elle ne passe pas.
    pub(crate) carte: Arrondi,
    /// Combien de pixels font une unité du tableau.
    pub(crate) unite: f32,
    pub(crate) grain: grain::Reglage,
    /// Le fond du canevas, que la lumière éclaircit.
    pub(crate) fond: [f32; 3],
    pub(crate) loi: Loi,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Loi {
    Fenetre(Box<Fenetre>),
    /// Une couleur et sa force à chaque coin : haut-gauche, haut-droite, bas-gauche, bas-droite.
    Tube([[f32; 4]; 4]),
    /// Ce qui reste d'un texte effacé : de 0 à 1, et de combien son bord s'est défait.
    Trace {
        force: f32,
        flou: f32,
    },
}

impl Lumiere {
    /// Au-delà, elle ne change plus rien : gauche, haut, droite, bas. Le grain porte la lumière un peu plus loin qu'elle ne va :
    /// sans ses trois écarts-types, ses points s'arrêteraient sur une ligne droite. À des pixels entiers, les deux voies en
    /// calculent les mêmes.
    pub(crate) fn bornes(&self) -> [f32; 4] {
        let portee = match self.loi {
            Loi::Fenetre(_) => fenetre::PORTEE,
            Loi::Tube(_) => tube::PORTEE,
            Loi::Trace { flou, .. } => flou,
        };
        let portee = portee + 3.0 * self.grain.saut;
        let b = self.carte.dilate(portee * self.unite);
        [
            b.gauche.floor(),
            b.haut.floor(),
            b.droite.ceil(),
            b.bas.ceil(),
        ]
    }

    /// **Ce qu'elle pose en ce point**, prémultiplié.
    pub(crate) fn en(&self, (x, y): (f32, f32)) -> [f32; 4] {
        let q = (
            (x - self.carte.gauche) / self.unite,
            (y - self.carte.haut) / self.unite,
        );
        // Chaque point lit la lumière un peu à côté : le grain n'invente aucune couleur.
        let depuis = |v: f32, bord: f32| v.floor() as i32 - (bord + 0.5).floor() as i32;
        let [dx, dy, clarte] =
            (self.grain).en((depuis(x, self.carte.gauche), depuis(y, self.carte.haut)));
        let la = (q.0 + dx * self.grain.saut, q.1 + dy * self.grain.saut);
        let grain = (clarte, &self.grain);
        let mut couleur = match &self.loi {
            Loi::Fenetre(f) => f.en(la, 1.0 / self.unite, (grain, self.fond)),
            &Loi::Trace { force, flou } => {
                trace::en(la, self.cote(), (force, flou), (grain, self.fond))
            }
            Loi::Tube(coins) => tube::en(coins, la, self.cote()),
        };
        if couleur[3] > 0.0 {
            let d = grain::contre_les_bandes((x, y));
            (couleur[..3].iter_mut()).for_each(|c| *c = (*c + d).max(0.0));
        }
        if self.dans_la_feuille() {
            return couleur;
        }
        // La carte découpe la lumière, comme elle découpe sa lueur (LUEUR-1).
        let dehors = 1.0 - (0.5 - self.carte.distance(x, y)).clamp(0.0, 1.0);
        couleur.map(|v| v * dehors)
    }

    /// Les côtés de la carte, en unités du tableau.
    fn cote(&self) -> (f32, f32) {
        (
            (self.carte.droite - self.carte.gauche) / self.unite,
            (self.carte.bas - self.carte.haut) / self.unite,
        )
    }

    /// Passe-t-elle sous tout le reste ? Une trace est dans la feuille.
    pub(crate) fn dans_la_feuille(&self) -> bool {
        matches!(self.loi, Loi::Trace { .. })
    }

    /// Ce que la carte graphique lit, dans l'ordre du nuanceur.
    pub(crate) fn en_vecteurs(&self) -> [[f32; 4]; VECTEURS] {
        let mut v = [[0.0; 4]; VECTEURS];
        v[0] = self.bornes();
        let c = &self.carte;
        v[1] = [c.gauche, c.haut, c.droite, c.bas];
        let genre = match self.loi {
            Loi::Fenetre(_) => 0.0,
            Loi::Tube(_) => 1.0,
            Loi::Trace { .. } => 2.0,
        };
        let (part, depart) = self.grain.part_et_depart();
        v[2] = [c.rayon, genre, self.unite, part];
        v[3] = [self.fond[0], self.fond[1], self.fond[2], depart];
        match &self.loi {
            Loi::Fenetre(f) => f.ecrire(&mut v[4..]),
            Loi::Tube(coins) => v[4..8].copy_from_slice(coins),
            Loi::Trace { force, flou } => v[4] = [*force, *flou, 0.0, 0.0],
        }
        v[16..].copy_from_slice(&self.grain.en_vecteurs());
        v
    }
}

/// Ce qui ne change pas d'une lumière à l'autre dans une image.
struct Passe<'a> {
    store: &'a Store,
    kit: PaintKit<'a>,
    pass: ViewPass<'a>,
    edition: Option<&'a TextEditSession>,
    grain: grain::Reglage,
    essais: crate::essais::Essais,
    /// Largeur et hauteur de ce qu'on peint.
    ecran: (f32, f32),
}

impl<'a> Passe<'a> {
    fn de(
        (store, kit): (&'a Store, PaintKit<'a>),
        (pass, edition, ecran): (ViewPass<'a>, Option<&'a TextEditSession>, (f32, f32)),
        essais: crate::essais::Essais,
    ) -> Self {
        let unite = pass.echelle().world(1.0).max(1e-4);
        Self {
            store,
            kit,
            pass,
            edition,
            grain: grain::Reglage::pour(essais.grain, unite),
            essais,
            ecran,
        }
    }

    /// La lumière de ce texte, calculée par cette loi ; `cote` donne les côtés de la carte.
    fn autour(&self, ann: &Annotation, loi: impl FnOnce((f32, f32)) -> Loi) -> Option<Lumiere> {
        let kit = self.kit;
        let mesure = (kit.typography, kit.math, kit.mises_en_page);
        let boite = card::boite_montree(mesure, ann, self.edition, kit.defilement.murs())?;
        let echelle = self.pass.echelle();
        let (x, y) = self.pass.vp.vers_l_ecran((boite.left, boite.top));
        let cotes = (boite.width as f32, boite.height as f32);
        let fond = kit.theme.bg_canvas;
        Some(Lumiere {
            carte: card::forme_de_la_carte(
                (x as f32, y as f32),
                (echelle.world(cotes.0), echelle.world(cotes.1)),
                echelle.world(card::CORNER_RADIUS),
            ),
            unite: echelle.world(1.0).max(1e-4),
            grain: self.grain,
            fond: [fond.red(), fond.green(), fond.blue()],
            loi: loi(cotes),
        })
    }
}

/// **Les lumières de cette image**, dans l'ordre où elles se posent : les traces d'abord, qui vont sous tout le reste. Rien d'allumé : une liste vide, et rien n'est lu.
pub(crate) fn lumieres(
    overlay: &SceneOverlay<'_>,
    (store, kit): (&Store, PaintKit<'_>),
    (pass, edition, ecran): (ViewPass<'_>, Option<&TextEditSession>, (f32, f32)),
) -> Vec<Lumiere> {
    let essais = overlay.essais;
    let mut poses = Vec::new();
    let Some(board) = pass.board.filter(|_| essais.un_seul()) else {
        return poses;
    };
    let passe = Passe::de((store, kit), (pass, edition, ecran), essais);
    if essais.a(Essai::Feuille) {
        trace::poser(&passe, board, overlay.traces, &mut poses);
    }
    if [Essai::Franche, Essai::Lampe, Essai::Couleurs]
        .iter()
        .any(|e| essais.a(*e))
    {
        tube::poser(essais, &passe, board, &mut poses);
    }
    if essais.a(Essai::Fenetre) {
        poses.extend(fenetre::autour_du_choisi(&passe, board));
    }
    poses
}

/// La fenêtre allumée de cette image, pour les lueurs que le processeur peint.
pub(super) fn lampe(
    overlay: &SceneOverlay<'_>,
    ce_qui_se_montre: (&Store, PaintKit<'_>),
    pass: ViewPass<'_>,
) -> Option<lampe::Lampe> {
    let board = (pass.board).filter(|_| overlay.essais.a(Essai::Fenetre))?;
    let regard = (pass, overlay.editing, (0.0, 0.0));
    let passe = Passe::de(ce_qui_se_montre, regard, overlay.essais);
    fenetre::autour_du_choisi(&passe, board)?.lampe()
}

/// **Sans carte graphique** : celles qui sont dans la feuille, ou les autres, dans la seule région qu'on repeint.
pub(super) fn poser(
    pixmap: &mut PixmapMut,
    overlay: &SceneOverlay<'_>,
    ce_qui_se_montre: (&Store, PaintKit<'_>),
    (pass, zone, sous): (ViewPass<'_>, Option<Zone>, bool),
) {
    let ecran = (pixmap.width() as f32, pixmap.height() as f32);
    let mut lumieres = lumieres(overlay, ce_qui_se_montre, (pass, overlay.editing, ecran));
    lumieres.retain(|l| l.dans_la_feuille() == sous);
    peindre(pixmap, &lumieres, zone);
}

#[cfg(test)]
mod derriere_tests;
#[cfg(test)]
mod teinte_tests;
#[cfg(test)]
pub(crate) mod tests;
