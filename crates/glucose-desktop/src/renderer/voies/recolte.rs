//! **Ce que la passe graphique récolte** : les photos et les cartes de texte que l'écran montre,
//! chacune comme une texture à son rang — ou, plus grande que l'écran, comme des formes (fiche
//! 73) —, et tout ce qui sait se rendre.
//!
//! Extrait de [`super`] quand les formes y sont entrées : six cent quatre lignes là où la
//! fiche 05 en admet six cents. La coupure tombe là où la question change — ici *ce qui part
//! vers la carte*, là-bas *ce que le processeur peint*.

use super::cran;
use super::tenue::pose_tenue;
use super::APoser;
use crate::params::ViewPass;
use crate::present::formes_gpu::{Formes, Suite, Tranche};
use crate::present::scene_gpu::{Cle, Pose};
use crate::renderer::composants::{cellule_de, Composant, Pieces, Regime, Retard};
use crate::renderer::PaintKit;
use glucose_core::quadtree::Visibles;
use glucose_core::store::Store;
use glucose_core::types::Board;
use glucose_core::types::Viewport;

/// **Ce qu'une tranche récolte** : ce qui se pose, ce qui se dessine en formes, ce qui se
/// prépare, et tout ce qui sait se rendre.
#[derive(Default)]
pub(in crate::renderer) struct Recolte {
    /// Où chaque texture se pose, dans l'ordre du modèle.
    pub posees: Vec<APoser>,
    /// Ce qui se rend **à la demande** : les cartes de texte, les photos en chemin, et leur
    /// texture à préparer.
    pub composants: Vec<Composant>,
    /// Les formes de ce qui est plus grand que l'écran, chacune à son rang (fiche 73).
    pub formes: Formes,
    /// **Ce qui se prépare dans le temps qui reste**, sans jamais se poser : la texture d'un
    /// composant dessiné en formes, prête pour le dézoom.
    pub a_preparer: Vec<APoser>,
    /// **Les échelles où chaque photo posée garde son niveau** (LOT-1).
    pub echelles: super::lot::Intervalle,
}

/// **ESTOMPE-1 — les pièces d'un nœud, à sa présence** (fiche 114) : sa texture posée à cette
/// opacité — une opacité de groupe, comme le processeur la compose —, ses formes à cette part de
/// leur couleur prémultipliée.
fn estomper(pieces: &mut Pieces, presence: f32) {
    if presence >= 1.0 {
        return;
    }
    if let Some(c) = pieces.posee.as_mut() {
        c.pose.opacite *= presence;
    }
    for p in &mut pieces.formes {
        p.couleur = p.couleur.map(|v| v * presence);
    }
}

/// **Les nœuds qu'une boucle de cette image parcourt** : ceux que l'écran voit — ou, quand les
/// tuiles du monde portent le gris et les lueurs (fiche 301), seulement ceux qui ne sont pas à leur
/// place du document (un nœud en glissade, un nœud qu'on édite) et ceux dont la tuile n'est pas encore
/// prête (`retard`), et ceux qui n'ont pas de tuile (un pense-bête). Les tuiles prêtes ne se reparcourent pas.
pub(in crate::renderer) fn a_dessiner<'a>(
    board: &'a Board,
    pass: ViewPass<'a>,
    (edition, retard): (
        Option<&crate::renderer::TextEditSession>,
        Option<&'a Retard>,
    ),
) -> Box<dyn Iterator<Item = &'a glucose_core::types::Annotation> + 'a> {
    let Some(retard) = retard else {
        return Box::new(pass.visibles_de(board).annotations());
    };
    let saisi = edition.and_then(|e| board.annotation(&e.ann_id));
    // **Un seul parcours de ce que l'écran voit** (🐞 69, 10/12) : un volant se reconnaît à sa marque
    // (`annotations_marquees`), jamais en parcourant `pass.vues` — poussées, des milliers de cartes
    // glissent, dont quelques dizaines se voient, et la boucle des lueurs en parcourait quatre mille
    // à chaque image (6 ms) pour n'en poser que trente.
    let visibles = pass.visibles_de(board);
    // Ce que le geste en cours a touché n'est pas dans les tuiles (🐞 102) : un volant comme un autre.
    let en_geste = &retard.en_geste;
    let marquees = move || {
        (visibles.annotations_marquees())
            .zip(visibles.annotations_indexees())
            .map(|((a, volant), (i, _))| (a, volant || en_geste.binary_search(&i).is_ok()))
    };
    let volants = marquees()
        .filter(|(_, volant)| *volant)
        .map(|(a, _)| a)
        .chain(saisi);
    // Un volant n'est dans aucune tuile : il vient déjà par `volants`, une seule fois.
    let en_retard = marquees()
        .filter(move |(a, volant)| {
            !volant
                && cellule_de(a).is_none_or(|c| retard.cellules.contains(&c))
                && !saisi.is_some_and(|s| s.id() == a.id())
        })
        .map(|(a, _)| a);
    Box::new(volants.chain(en_retard))
}

impl Recolte {
    /// **Range les pièces d'un composant** dans cette tranche : sa texture à son rang, ou ses
    /// formes juste avant la texture qui le suivra ; et ce qui sait se rendre.
    fn ranger(&mut self, pieces: Pieces, tranche: Tranche) {
        let tient_la_place = pieces.posee.is_some();
        if let Some(c) = pieces.posee {
            self.posees.push(APoser {
                cle: (&c.cle).into(),
                identite: (&c.identite).into(),
                pose: c.pose,
                repli: None,
            });
            self.composants.push(c);
        }
        if !pieces.formes.is_empty() {
            let debut = self.formes.primitives.len();
            self.formes.primitives.extend(pieces.formes);
            self.formes.suites.push(Suite {
                tranche,
                avant: self.posees.len(),
                primitives: debut..self.formes.primitives.len(),
                tient_la_place,
            });
        }
        if let Some(c) = pieces.a_preparer {
            self.a_preparer.push(APoser {
                cle: (&c.cle).into(),
                identite: (&c.identite).into(),
                pose: c.pose,
                repli: None,
            });
            self.composants.push(c);
        }
    }
}

impl super::Confie {
    /// **Ajoute ce qu'une autre vue récolte** — photos et cartes d'une membrane minimisée (fiche
    /// 278) — par-dessus ce qui est déjà confié, chaque suite de formes recalée sur sa tranche.
    pub(in crate::renderer) fn absorber(&mut self, photos: Recolte, cartes: Recolte) {
        for (recolte, posees) in [(photos, &mut self.photos), (cartes, &mut self.cartes)] {
            let mut formes = recolte.formes;
            for suite in &mut formes.suites {
                suite.avant += posees.len();
            }
            posees.extend(recolte.posees);
            self.formes.etendre(formes);
            self.composants.extend(recolte.composants);
            self.a_preparer.extend(recolte.a_preparer);
        }
    }
}

impl Recolte {
    /// **La récolte des photos, puis celle des cartes, confiées à la carte** : les poses de
    /// chacune dans sa tranche, et tout le reste mis bout à bout, dans l'ordre du modèle.
    pub fn puis_les_cartes(self, cartes: Recolte, confie: super::Confie) -> super::Confie {
        let mut composants = self.composants;
        composants.extend(cartes.composants);
        let mut formes = self.formes;
        formes.etendre(cartes.formes);
        let mut a_preparer = self.a_preparer;
        a_preparer.extend(cartes.a_preparer);
        super::Confie {
            photos: self.posees,
            cartes: cartes.posees,
            composants,
            formes,
            a_preparer,
            ..confie
        }
    }
}

/// **Ou chaque photo visible se pose a l'ecran**, en pixels et en radians -- et, pour
/// celles dont les octets ne sont pas encore la, le composant qui les dessinera.
///
/// # Ce que cette fonction est, et ce qu'elle n'est pas
///
/// Elle ne dessine rien. Elle traduit ce que le **modele** dit en ce que la carte attend :
/// un rectangle d'ecran et un angle par photo. C'est exactement la frontiere que la fiche 21
/// trace entre le socle -- le *quoi* -- et les executants -- le *comment*.
///
/// Le culling a deja fait son travail, donc `rangs` ne designe que ce qui touche l'ecran.
///
/// **Reclamer, sinon rien n'est jamais decode.** Le magasin ne decode que ce qu'on lui
/// demande, et il oublie ce qu'on ne lui redemande pas. C'est ici que chaque photo visible se
/// reclame, et `reclamer` dit du meme coup si elle est la : sinon, elle se pose comme un
/// cadre en chemin, **a son rang** -- ni dessous ni dessus les autres, exactement ou la voie
/// processeur la dessine.
///
/// L'angle est celui du modele, en **radians** : le multiplier par pi sur cent quatre-vingts
/// posait droite une photo penchee de pi sur huit, et aucune epreuve ne le voyait parce que
/// Les rangs que l'écran retient, et les nœuds qui s'y voient ailleurs que dans le document
/// (🐞 80 : une photo poussée glisse).
pub(in crate::renderer) type Vus<'a> = (&'a [u32], &'a [(u32, glucose_core::quadtree::Vu)]);

/// la photo penchee du temoin est en chemin.
pub(in crate::renderer) fn poses_des_photos(
    (regime, kit): (&Regime, PaintKit<'_>),
    (magasin, carte): (
        &mut crate::renderer::magasin::Magasin,
        &mut cran::EtatDeLaCarte,
    ),
    (vp, (rangs, vues), store, board): (&Viewport, Vus<'_>, &Store, Option<&Board>),
) -> Recolte {
    // Le cran de cette image d'abord, sur la vue qu'elle montre (ETAGES-3).
    carte.juger(magasin, board, (vp, rangs));
    recolter_les_photos(
        (regime, kit),
        (magasin, carte),
        (vp, (rangs, vues), store, board),
    )
}

/// Les photos de ces rangs dans cette vue, au cran déjà jugé — celui de la scène, pour les
/// photos d'une membrane minimisée (fiche 278).
pub(in crate::renderer) fn recolter_les_photos(
    (regime, kit): (&Regime, PaintKit<'_>),
    (magasin, carte): (
        &mut crate::renderer::magasin::Magasin,
        &mut cran::EtatDeLaCarte,
    ),
    (vp, (rangs, vues), store, board): (&Viewport, Vus<'_>, &Store, Option<&Board>),
) -> Recolte {
    let mut photos = Recolte::default();
    let Some(board) = board else {
        return photos;
    };
    let mut en_chemin = 0.0f64;
    for img in Visibles::nouvelles(rangs, board).avec(vues).images() {
        // ESTOMPE-1 : la photo se pose à la présence que les lentilles lui laissent, fois son
        // opacité (fiche 216).
        let presence = store.presence_d_une_image(img);
        let estompee = |pose: Pose| Pose {
            opacite: presence,
            ..pose
        };
        match pose_tenue(magasin, img, (vp, carte.cran, carte.plafond_des_textures)) {
            Some(tenue) => {
                photos
                    .echelles
                    .resserrer(tenue.echelles.0, tenue.echelles.1);
                photos.posees.push(APoser {
                    cle: Cle::Niveau(tenue.numero, tenue.facteur, tenue.generation),
                    identite: Cle::Photo(tenue.numero),
                    pose: estompee(tenue.pose),
                    repli: tenue.repli.map(|(facteur, pose)| {
                        Box::new(APoser {
                            cle: Cle::Niveau(tenue.numero, facteur, tenue.generation),
                            identite: Cle::Repli(tenue.numero),
                            pose: estompee(pose),
                            repli: None,
                        })
                    }),
                });
            }
            None => {
                let cadre = magasin.cadre(img);
                if let Some(mut pieces) = regime.photo_en_chemin(kit, img, cadre) {
                    estomper(&mut pieces, presence);
                    photos.ranger(pieces, Tranche::Photos);
                    en_chemin += 1.0;
                }
            }
        }
    }
    crate::perf::compteur("photos_en_chemin", en_chemin);
    photos
}

/// **Les cartes de texte que l'ecran montre**, comme composants (COMPOSANT-1).
///
/// La teinte symbiotique se calcule ici, comme dans `draw_annotations` : c'est le meme
/// parcours, au meme endroit, et c'est elle qui entre dans l'empreinte.
///
/// # La carte qu'on edite en est une aussi (COMPOSANT-2)
///
/// Elle en etait exclue, et elle se redessinait donc en entier a chaque image : le terrain du
/// 22/09 la chiffre a 9,74 ms en median sur le geste « editer du texte », dont l'image
/// mediane coute 19,48 ms. **Cinquante et une images par seconde pendant qu'on ecrit**, la ou
/// la charte en demande cent -- et ce n'est pas la frappe qui coute, c'est de refaire a
/// l'identique entre deux touches.
///
/// Ce qu'elle montre ne change qu'a la frappe et deux fois par seconde pour le curseur : son
/// empreinte le dit, et la texture ne se refait que la. Elle se pose **en dernier**, donc
/// au-dessus des autres cartes, ce qui est exactement le rang que le processeur lui donnait
/// en la dessinant dans sa seconde passe.
pub(in crate::renderer) fn composants_de_texte(
    (regime, eclairages): (&Regime, &[crate::params::Eclairage]),
    kit: PaintKit<'_>,
    (store, pass, edition): (
        &Store,
        ViewPass<'_>,
        Option<&crate::renderer::TextEditSession>,
    ),
    (retard, noms_poses): (Option<&Retard>, Option<&std::collections::HashSet<u64>>),
) -> Recolte {
    let mut recolte = Recolte::default();
    let Some(board) = pass.board else {
        return recolte;
    };
    // Ce qu'on edite passe au-dessus des autres cartes : on le met de cote et on l'ajoute
    // apres, plutot que de trier une liste dont l'ordre est deja celui du modele.
    let mut en_saisie = None;
    let annotations = a_dessiner(board, pass, (edition, retard));
    for ann in annotations {
        let glucose_core::types::Annotation::Text { x, y, text, .. } = ann else {
            continue;
        };
        let saisie = edition.filter(|e| e.ann_id == ann.id());
        let Some((w, h)) = ann.size() else {
            continue;
        };
        let teinte = kit.sens.teinte(ann);
        // Le tampon de saisie remplace le texte enregistre : c'est ce qu'on voit a l'ecran
        // pendant qu'on tape, et c'est ce que `carte_de` fait deja sur la voie processeur.
        let corps = saisie.map_or(text.as_str(), |e| e.buffer.as_str());
        let Some(mut pieces) = regime.carte(
            kit,
            ann.id(),
            (*x, *y, w as f32, h as f32),
            (corps, teinte),
            (
                saisie,
                crate::renderer::passages::eclaires_de(eclairages, ann.id(), teinte),
            ),
        ) else {
            continue;
        };
        regime.tenir_la_place(&mut pieces, kit, noms_poses);
        estomper(&mut pieces, store.presence(ann.regard()));
        if saisie.is_some() {
            en_saisie = Some(pieces);
        } else {
            recolte.ranger(pieces, Tranche::Cartes);
        }
    }
    if let Some(pieces) = en_saisie {
        recolte.ranger(pieces, Tranche::Cartes);
    }
    recolte
}
