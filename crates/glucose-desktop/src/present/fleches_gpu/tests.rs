//! **Ce que la voie graphique doit garantir sur les flèches** : les pixels du processeur, à
//! l'arrondi de l'écriture près — et chaque pixel écrit une fois, coudes compris.

use super::*;
use crate::present::banc_gpu;
use glucose_core::arrow::champ::{self, Champ, Disque};
use tiny_skia::Pixmap;

const TAILLE: (u32, u32) = (400, 260);

fn disque(centre: [f32; 2], rayon: f32, fond: [f32; 3], contour: [f32; 3]) -> Option<Disque> {
    Some(Disque {
        centre,
        rayon,
        demi_contour: 1.0,
        fond,
        contour,
    })
}

/// Des flèches qui éprouvent tout : un coude aigu, une courbe aplatie en nombreux segments, une
/// flèche sélectionnée aux gros disques, deux flèches qui se croisent, une plus fine qu'un
/// pixel, des disques qui se chevauchent, et un repli dont les deux brins sont à portée l'un de
/// l'autre sans se suivre.
fn fleches() -> Vec<Champ> {
    let base = |segments: Vec<[f32; 4]>| Champ {
        axe: [
            segments[0][0],
            segments[0][1],
            segments.last().map_or(0.0, |s| s[2]),
            segments.last().map_or(0.0, |s| s[3]),
        ],
        segments,
        teintes: [[0.9, 0.35, 0.25], [0.95, 0.8, 0.4], [0.3, 0.55, 0.95]],
        halo: [3.0, 0.18],
        ame: [1.0, 0.92],
        ame_blanche: false,
        disques: [None, None],
        opacite: 1.0,
    };
    let mut coude = base(vec![
        [20.3, 200.0, 150.0, 30.5],
        [150.0, 30.5, 190.7, 210.0],
    ]);
    coude.disques[1] = disque([190.7, 210.0], 3.0, [0.067; 3], [0.3, 0.55, 0.95]);
    let arc: Vec<[f32; 4]> = (0..24)
        .map(|k| {
            let a = |k: f32| {
                let t = k / 24.0 * std::f32::consts::PI;
                (230.0 + 70.0 * t.cos(), 140.0 - 90.0 * t.sin())
            };
            let (p, q) = (a(k as f32), a(k as f32 + 1.0));
            [p.0, p.1, q.0, q.1]
        })
        .collect();
    let mut courbe = base(arc);
    courbe.disques[0] = disque([300.0, 140.0], 3.0, [0.067; 3], [0.9, 0.35, 0.25]);
    courbe.disques[1] = disque([160.0, 140.0], 3.0, [0.067; 3], [0.3, 0.55, 0.95]);
    let mut choisie = base(vec![[30.0, 60.0, 370.0, 90.0]]);
    choisie.ame_blanche = true;
    choisie.halo = [6.0, 0.45];
    choisie.disques = [
        disque([30.0, 60.0], 12.0, [0.9, 0.35, 0.25], [1.0; 3]),
        disque([370.0, 90.0], 12.0, [0.3, 0.55, 0.95], [1.0; 3]),
    ];
    let croisee = base(vec![[40.0, 240.0, 380.0, 20.0]]);
    let mut fine = base(vec![[10.5, 120.25, 390.5, 130.75]]);
    fine.halo = [0.4, 0.18];
    fine.ame = [0.3, 0.92];
    let mut serres = base(vec![[100.0, 230.0, 104.0, 232.0]]);
    serres.disques = [
        disque([100.0, 230.0], 8.0, [0.067; 3], [0.9, 0.35, 0.25]),
        disque([104.0, 232.0], 8.0, [0.067; 3], [0.3, 0.55, 0.95]),
    ];
    let repli = base(vec![
        [60.0, 14.0, 200.0, 14.0],
        [200.0, 14.0, 200.0, 18.0],
        [200.0, 18.0, 60.0, 18.0],
    ]);
    vec![coude, courbe, choisie, croisee, fine, serres, repli]
}

/// Ce que le **processeur** rend : un fond noir opaque, puis les flèches, dans l'ordre.
fn par_le_processeur(champs: &[Champ]) -> Pixmap {
    let mut p = Pixmap::new(TAILLE.0, TAILLE.1).expect("un pixmap");
    p.fill(tiny_skia::Color::BLACK);
    for c in champs {
        let (pixels, _) = p.data_mut().as_chunks_mut::<4>();
        c.peindre(pixels, TAILLE.0, TAILLE.1);
    }
    p
}

/// Ce que la **carte** rend, sur le même fond.
fn par_la_carte(champs: &[Champ]) -> Option<Pixmap> {
    let (peripherique, file) = banc_gpu::carte()?;
    let mut passe = FlechesGpu::nouvelles(&peripherique, banc_gpu::FORMAT);
    passe.preparer(
        &peripherique,
        &file,
        (TAILLE.0 as f32, TAILLE.1 as f32),
        champs,
    );
    let cible = banc_gpu::cible(&peripherique, TAILLE);
    let vue = cible.create_view(&Default::default());
    let mut encodeur = peripherique.create_command_encoder(&Default::default());
    banc_gpu::passe(&mut encodeur, &vue, wgpu::Color::BLACK, |p| passe.poser(p));
    file.submit(Some(encodeur.finish()));
    banc_gpu::relire(&peripherique, &file, &cible, TAILLE)
}

/// **La carte peint les flèches du processeur**, pixel pour pixel. Un coude composé deux fois
/// y doublerait le halo — de 18 % à 33 % — et un disque oublié y manquerait entier : ni l'un
/// ni l'autre ne tiendrait la borne.
///
/// # La borne : un niveau par flèche superposée — mesurée, et déduite
///
/// Les deux voies évaluent la même loi ; chacune compose ensuite la flèche sur l'image **en
/// huit bits**, et arrondit — le processeur en virgule fixe, la carte à son mélangeur. Chaque
/// composition peut donc les écarter d'un demi-niveau de chaque côté : d'un niveau par flèche
/// qui passe sur le pixel. Mesuré sur ce banc : 825 pixels à un niveau sous une flèche, 432
/// sous deux, et deux pixels à deux niveaux, là où trois se croisent.
#[test]
fn test_fleche_2_la_carte_peint_les_fleches_du_processeur() {
    let champs = fleches();
    let Some(carte) = par_la_carte(&champs) else {
        eprintln!("aucune carte utilisable : test saute");
        return;
    };
    let processeur = par_le_processeur(&champs);
    for y in 0..TAILLE.1 {
        for x in 0..TAILLE.0 {
            let (a, b) = (
                processeur.pixel(x, y).expect("dedans"),
                carte.pixel(x, y).expect("dedans"),
            );
            let ecart = [
                a.red().abs_diff(b.red()),
                a.green().abs_diff(b.green()),
                a.blue().abs_diff(b.blue()),
            ]
            .into_iter()
            .max()
            .unwrap_or(0);
            let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
            let couches = champs.iter().filter(|c| c.couleur(cx, cy)[3] > 0.0).count();
            assert!(
                usize::from(ecart) <= couches,
                "({x}, {y}) : {ecart} niveaux sous {couches} flèche(s)"
            );
        }
    }
}

/// **Aucune flèche, aucun pixel** : la passe ne pose rien.
#[test]
fn test_fleche_2_sans_fleche_rien_ne_se_pose() {
    let Some(carte) = par_la_carte(&[]) else {
        return;
    };
    assert!(carte
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .all(|p| *p == [0, 0, 0, 255]));
}

/// **Chaque flèche occupe exactement la place que le nuanceur lit** : douze `vec4`. Un champ
/// oublié décalerait toutes les flèches qui suivent.
#[test]
fn test_fleche_2_une_fleche_occupe_la_place_du_nuanceur() {
    let champs = fleches();
    let ecrit = Ecrit::de(&champs);
    assert_eq!(ecrit.fleches.len(), champs.len() * OCTETS_FLECHE);
    let quads: usize = champs
        .iter()
        .map(|c| c.segments.len() + c.disques.iter().flatten().count())
        .sum();
    assert_eq!(ecrit.instances.len(), quads * OCTETS_INSTANCE);
}

/// **Un segment qui n'est pas un voisin ne change aucun pixel** (fiche 653) : en chaque point à
/// portée du tracé, le plus proche de tous les segments a pour voisins tous ceux qui y sont à
/// portée. C'est ce qui rend l'image d'avant.
#[test]
fn test_653_les_voisins_suffisent_en_chaque_point() {
    let mut eprouves = 0;
    for champ in fleches() {
        let r = champ.portee();
        let boites: Vec<_> = champ.segments.iter().map(|s| boite(*s, r)).collect();
        for (x, y) in (0..TAILLE.1).flat_map(|y| (0..TAILLE.0).map(move |x| (x, y))) {
            let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
            let d = |k: usize| champ::distance_au_segment(champ.segments[k], x, y);
            let a_portee: Vec<usize> = (0..boites.len()).filter(|k| d(*k) < r).collect();
            let Some(&proche) = a_portee.iter().min_by(|a, b| d(**a).total_cmp(&d(**b))) else {
                continue;
            };
            let v = voisins(&boites, boites[proche]);
            assert!(a_portee.iter().all(|k| v.contains(k)), "({x}, {y})");
            eprouves += 1;
        }
    }
    assert!(eprouves > 5_000, "{eprouves} points seulement");
}

/// **Ce qu'un point relit ne grandit pas avec la longueur de la flèche** (fiche 653) : de 24
/// segments ou de 240, chacun garde les mêmes voisins.
#[test]
fn test_653_une_longue_fleche_ne_se_relit_pas_toute() {
    let au_plus = |n: usize| {
        let boites: Vec<_> = (0..n)
            .map(|k| boite([k as f32 * 15.0, 40.0, (k + 1) as f32 * 15.0, 40.0], 3.5))
            .collect();
        boites.iter().map(|b| voisins(&boites, *b).len()).max()
    };
    assert_eq!(
        au_plus(24),
        Some(3),
        "le sien, celui d'avant, celui d'après"
    );
    assert_eq!(au_plus(240), au_plus(24));
}

/// 🐞 483 : **un compte de segments lu faux ne fait pas tourner la carte sans fin**, et l'image reste la même. La borne se vérifie
/// d'abord, calculée par la carte ; la flèche qui dit quatre milliards de segments ne se dessine qu'ensuite.
#[test]
fn bug_483_un_compte_de_segments_faux_rend_la_main() {
    let Some((peripherique, file)) = banc_gpu::carte() else {
        return banc_gpu::sans_carte();
    };
    assert_eq!(
        crate::present::boucles::verifier("ce nuanceur", NUANCEUR),
        2
    );
    let mut droite = fleches().remove(2);
    droite.disques = [None, None];
    let champs = [droite];
    let attendue = par_la_carte(&champs).expect("la carte répond");
    let mut passe = FlechesGpu::nouvelles(&peripherique, banc_gpu::FORMAT);
    let ecran = (TAILLE.0 as f32, TAILLE.1 as f32);
    passe.preparer(&peripherique, &file, ecran, &champs);
    let vaut = |expression: &str| {
        let lie = (&passe.disposition, &passe.tampons.liaison);
        crate::present::boucles::vaut((&peripherique, &file), NUANCEUR, lie, expression)
    };
    let porte = (passe.tampons.capacites[1] / OCTETS_SEGMENT) as u32;
    assert_eq!(vaut("tours(3u)"), Some(3), "un compte juste reste le sien");
    assert_eq!(
        vaut("tours(0xffffffffu)"),
        Some(porte),
        "ce que le tampon porte"
    );

    // Combien de voisins son quad dit avoir : le quatrième nombre de son instance.
    let en_disant = |compte: u32| {
        file.write_buffer(&passe.tampons.instances, 12, &compte.to_le_bytes());
        let cible = banc_gpu::cible(&peripherique, TAILLE);
        let vue = cible.create_view(&Default::default());
        let mut encodeur = peripherique.create_command_encoder(&Default::default());
        banc_gpu::passe(&mut encodeur, &vue, wgpu::Color::BLACK, |p| passe.poser(p));
        file.submit(Some(encodeur.finish()));
        let image = banc_gpu::relire(&peripherique, &file, &cible, TAILLE);
        banc_gpu::pire_ecart(&attendue, &image.expect("la carte rend la main"))
    };
    assert!(en_disant(0) > 100, "c'est bien ce compte que la carte lit");
    assert_eq!(en_disant(u32::MAX), 0);
}
