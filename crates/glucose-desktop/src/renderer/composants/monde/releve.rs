//! **Le relevé d'une tuile** (🐞 53, fiche 301) : le gris et la lueur de ses nœuds, en unités du
//! monde relatives à l'origine de la tuile — chaque élément avec le rang, dans le tableau, de son
//! nœud : l'ordre de dessin du monde est celui du tableau (fiche 305).

use super::encre::{de_ces_formes, teinte_de, Choisie};
use super::{contenu_de, passe_locale, Lecture, SANS_BORNE};
use crate::present::formes_gpu::{Genre, Primitive};
use crate::present::lueurs_gpu::Lueur;
use crate::present::lumiere_gpu::Encre;
use crate::renderer::card::vecteurs::carte_en_gris;
use crate::renderer::halo;
use crate::renderer::scale::WorldScale;
use crate::renderer::vectoriel::Releve;
use glucose_core::types::{Annotation, Viewport};

/// Ce qu'une tuile porte : ses formes et ses lueurs, chacune avec le rang de son nœud, et la boîte.
pub(super) struct Gris {
    pub primitives: Vec<Primitive>,
    pub cles_p: Vec<u32>,
    pub lueurs: Vec<Lueur>,
    pub cles_l: Vec<u32>,
    pub encres: Vec<Encre>,
    pub boite: [f64; 4],
}

/// **Le gris et la lueur de ces nœuds, en unités du monde relatives à `origine`**, et où ils
/// touchent le monde.
pub(super) fn relever(
    noeuds: &[(usize, &Annotation)],
    origine: (f64, f64),
    lecture: &Lecture<'_>,
) -> Gris {
    let ctx = passe_locale(lecture.kit, origine);
    let (vp, echelle) = (ctx.vp, ctx.scale);
    let mut releve = Releve::nouveau((SANS_BORNE, SANS_BORNE));
    let mut lueurs = Vec::with_capacity(noeuds.len());
    let (mut cles_p, mut cles_l) = (Vec::new(), Vec::new());
    let mut encres = Vec::new();
    for &(rang, ann) in noeuds {
        let Some((contenu, presence)) = contenu_de(ann, lecture) else {
            continue;
        };
        let Some(carte) = contenu.carte() else {
            continue;
        };
        let choisie = carte.encre;
        let avant = releve.primitives.len();
        carte_en_gris(&ctx, carte, &mut releve);
        if presence < 1.0 {
            for p in &mut releve.primitives[avant..] {
                p.couleur = p.couleur.map(|v| v * presence);
            }
        }
        cles_p.resize(releve.primitives.len(), rang as u32);
        if lecture.kit.theme.eclaire() {
            let teinte = teinte_de(ann, lecture);
            let choisie = Choisie::de(choisie, lecture.kit.theme);
            encres.extend(de_ces_formes(&releve.primitives[avant..], teinte, choisie));
        }
        if let Some(l) = sa_lueur(ann, presence, (&vp, echelle), lecture) {
            lueurs.push(l);
            cles_l.push(rang as u32);
        }
    }
    let boite = boite_des_formes(&releve.primitives, &lueurs, origine);
    Gris {
        primitives: releve.primitives,
        cles_p,
        lueurs,
        cles_l,
        encres,
        boite,
    }
}

/// **La lueur de ce nœud**, en unités du monde : celle que `lueurs_a_poser` pose à l'écran, à
/// l'échelle 1 et sans rogner. Sa portée est celle d'un flou continu : à l'écran, la carte y ajoute
/// deux pixels — le quad n'est qu'une borne, la loi est analytique.
fn sa_lueur(
    ann: &Annotation,
    presence: f32,
    (vp, echelle): (&Viewport, WorldScale),
    lecture: &Lecture<'_>,
) -> Option<Lueur> {
    let mesure = (
        lecture.kit.typography,
        lecture.kit.math,
        lecture.kit.mises_en_page,
    );
    let montree =
        crate::renderer::card::boite_montree(mesure, ann, None, lecture.kit.defilement.murs())?;
    let papier = crate::renderer::card::papier_du(lecture.kit).de(ann, None);
    let eclat = halo::Eclat::de(ann, lecture.designees).sur(papier);
    let eclat = eclat.allume(lecture.store.est_allume(ann.id()));
    let (teinte, surete) = halo::lueur_montree(lecture.store, lecture.kit, ann);
    let alpha = halo::alpha_montre(eclat, surete, presence);
    if alpha == 0 {
        return None;
    }
    let cadre = (SANS_BORNE, SANS_BORNE, -SANS_BORNE);
    let boite = halo::halo_geometry(montree, (vp, echelle), cadre, eclat)?;
    let mut lueur = Lueur::de(boite, teinte, alpha);
    // Le flou continu : la portée d'un sigma de 64, ramenée à celui-ci (un peu large, jamais courte).
    const REFERENCE: f32 = 64.0;
    lueur.portee = halo::portee_du_flou(REFERENCE, alpha) / REFERENCE * lueur.sigma * 1.02;
    Some(lueur)
}

/// Où ces formes et ces lueurs touchent le monde : gauche, haut, droite, bas.
fn boite_des_formes(primitives: &[Primitive], lueurs: &[Lueur], origine: (f64, f64)) -> [f64; 4] {
    let mut boite = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    let mut etendre = |g: f32, h: f32, d: f32, b: f32, marge: f32| {
        boite[0] = boite[0].min(origine.0 + f64::from(g - marge));
        boite[1] = boite[1].min(origine.1 + f64::from(h - marge));
        boite[2] = boite[2].max(origine.0 + f64::from(d + marge));
        boite[3] = boite[3].max(origine.1 + f64::from(b + marge));
    };
    for p in primitives {
        if let Genre::Arrondi { forme, demi } = &p.genre {
            etendre(
                forme.gauche,
                forme.haut,
                forme.droite,
                forme.bas,
                demi + 1.0,
            );
        }
    }
    for l in lueurs {
        etendre(l.gauche, l.haut, l.droite, l.bas, l.portee + 2.0);
    }
    boite
}
