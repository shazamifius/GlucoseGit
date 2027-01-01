//! Le témoin est `fontdue`, que les épreuves seules connaissent encore : chaque lettre doit être la sienne.

use super::*;
use crate::renderer::math::FONTS;
use crate::typography::trace::se_trace;
use crate::typography::{FACE_BYTES, RESTE_BYTES};

fn toutes() -> Vec<&'static [u8]> {
    let textes = FACE_BYTES.iter().copied().chain([RESTE_BYTES]);
    textes.chain(FONTS.iter().map(|(_, o)| *o)).collect()
}

/// Le plus grand corps dont on fait une image : au-delà, la lettre se trace.
fn le_plus_grand() -> f32 {
    let grand = (1..).map(|c| c as f32).take_while(|c| !se_trace(*c));
    grand.last().expect("un corps")
}

/// Un processeur qui n'est pas celui d'un PC additionne autrement dans `fontdue`, pas ici : un niveau de gris d'écart, au plus.
fn voisins(a: u8, b: u8) -> bool {
    a == b || cfg!(not(target_arch = "x86_64")) && a.abs_diff(b) == 1
}

/// Compare ce glyphe à celui du témoin, à ce corps ; dit ce qui diffère.
fn comparer(ici: &Fonte, temoin: &fontdue::Font, indice: u16, corps: f32) -> Result<(), String> {
    let (m, image) = ici.image(indice, corps);
    let (t, sienne) = temoin.rasterize_indexed(indice, corps);
    let boite = (m.xmin, m.ymin, m.width, m.height, m.advance_width);
    let la_sienne = (t.xmin, t.ymin, t.width, t.height, t.advance_width);
    if boite != la_sienne || ici.metrics_de(indice, corps) != m {
        return Err(format!("{indice} à {corps} : {boite:?}, pas {la_sienne:?}"));
    }
    let pareil =
        image.len() == sienne.len() && (image.iter().zip(&sienne)).all(|(a, b)| voisins(*a, *b));
    pareil
        .then_some(())
        .ok_or_else(|| format!("{indice} à {corps} : l'image"))
}

fn comparer_tout(un_sur: usize, corps: &[f32]) -> usize {
    let mut vues = 0;
    for octets in toutes() {
        let ici = Fonte::lire(octets).expect("lisible");
        let reglages = fontdue::FontSettings::default();
        let temoin = fontdue::Font::from_bytes(octets, reglages).expect("lisible");
        let mut signes: Vec<(char, u16)> = (temoin.chars().iter())
            .map(|(c, i)| (*c, i.get()))
            .collect();
        signes.sort_unstable();
        // À ces corps, les points de la police tombent pile sur les bords des pixels.
        let sur_les_bords = [64.0, 32.0, 16.0].map(|k| ici.par_em() / k);
        // Un rond creux, une lettre et son accent, une croix qui passe par les coins, et le signe absent : toujours.
        let choisis = (signes.iter().step_by(un_sur))
            .chain(signes.iter().filter(|(c, _)| "oé˟".contains(*c)));
        for (signe, indice) in choisis.copied().chain([('\u{F0000}', 0)]) {
            assert_eq!(ici.indice(signe), indice, "{signe:?}");
            for corps in corps.iter().chain(&sur_les_bords) {
                assert_eq!(comparer(&ici, &temoin, indice, *corps), Ok(()), "{signe:?}");
                vues += 1;
            }
        }
        let (l, t) = (ici.lignes(14.0), temoin.horizontal_line_metrics(14.0));
        let t = t.expect("des lignes");
        assert_eq!(
            (l.ascent, l.descent, l.new_line_size),
            (t.ascent, t.descent, t.new_line_size)
        );
    }
    vues
}

/// **FONTE-2 — un tirage** : un signe sur trente et un de chaque police, du plus petit corps au plus grand.
#[test]
fn fonte_2_une_lettre_est_celle_de_fontdue() {
    let vues = comparer_tout(31, &[1.0, 9.5, 14.0, 33.3, le_plus_grand()]);
    assert!(vues > 2_000, "{vues}");
}

/// **FONTE-2 — toutes**, et chaque signe qu'un texte peut porter trouve le même glyphe.
#[test]
#[ignore = "une centaine de milliers d'images"]
fn fonte_2_toutes_les_lettres_sont_celles_de_fontdue() {
    let corps = [5.0, 9.5, 12.5, 14.0, 16.3, 21.7, 33.0, 64.0];
    println!("{} images, toutes pareilles", comparer_tout(1, &corps));
    for octets in toutes() {
        let ici = Fonte::lire(octets).expect("lisible");
        let reglages = fontdue::FontSettings::default();
        let temoin = fontdue::Font::from_bytes(octets, reglages).expect("lisible");
        let autre = ('\0'..=char::MAX).find(|c| ici.indice(*c) != temoin.lookup_glyph_index(*c));
        assert_eq!(autre, None);
    }
}

/// **FONTE-1 — seules les lettres vues sont dépliées**, et mesurer un texte n'en déplie aucune.
#[test]
fn fonte_1_seules_les_lettres_vues_se_deplient() {
    let inter = Fonte::lire(FACE_BYTES[0]).expect("lisible");
    let depliees = || inter.depliees.iter().filter(|d| d.get().is_some()).count();
    for c in "Une phrase à mesurer".chars() {
        assert!(inter.avance(inter.indice(c), 14.0) > 0.0);
    }
    assert_eq!(depliees(), 0);
    for corps in [12.0, 14.0, 33.0] {
        "été"
            .chars()
            .for_each(|c| drop(inter.image(inter.indice(c), corps)));
    }
    assert_eq!(depliees(), 2, "é et t");
    assert_eq!(inter.image(u16::MAX, 14.0).1, Vec::<u8>::new());
}

/// Ce que l'œil attend, sans témoin : le rond est creux, l'accent monte, le signe absent se voit, une espace ne pèse rien.
#[test]
fn fonte_2_les_lettres_ont_leur_forme() {
    let inter = Fonte::lire(FACE_BYTES[0]).expect("lisible");
    let (o, image) = inter.image(inter.indice('o'), 40.0);
    let au_milieu = image[o.height / 2 * o.width + o.width / 2];
    assert_eq!(au_milieu, 0, "creux");
    assert_eq!(image.iter().max(), Some(&255), "plein");
    let haute = |c| inter.metrics(c, 40.0).height;
    assert!(haute('é') > haute('e') + 5);
    assert_eq!(inter.indice('\u{F0000}'), 0);
    assert!(inter.image(0, 40.0).1.contains(&255), "le signe absent");
    let (espace, rien) = inter.image(inter.indice(' '), 40.0);
    assert!(rien.is_empty() && espace.advance_width > 5.0);
}

/// **FONTE-3 — un fichier abîmé se refuse, ou se dessine de travers ; rien ne tombe.**
#[test]
fn fonte_3_un_fichier_abime_ne_fait_rien_tomber() {
    assert!(Fonte::lire(b"").is_err() && Fonte::lire(b"pas une police").is_err());
    let petite = FONTS.iter().map(|(_, o)| *o).min_by_key(|o| o.len());
    let (mut graine, mut lues) = (0x9E37_79B9_7F4A_7C15u64, 0);
    let mut tirer = |parmi: usize| {
        graine ^= graine << 13;
        graine ^= graine >> 7;
        graine ^= graine << 17;
        (graine >> 16) as usize % parmi
    };
    for (octets, essais) in [(petite.expect("une police"), 300), (FACE_BYTES[2], 20)] {
        for essai in 0..essais {
            let mut abimes = octets.to_vec();
            for _ in 0..=tirer(12) {
                let ou = tirer(abimes.len());
                abimes[ou] = tirer(256) as u8;
            }
            if essai % 5 == 0 {
                abimes.truncate(tirer(octets.len()));
            }
            let Ok(fonte) = Fonte::lire(Box::leak(abimes.into_boxed_slice())) else {
                continue;
            };
            lues += 1;
            fonte.lignes(20.0);
            for indice in 0..fonte.face.number_of_glyphs().min(200) {
                let (m, image) = fonte.image(indice, 20.0);
                assert_eq!(image.len(), m.width * m.height);
            }
        }
    }
    assert!(lues > 50, "assez de fichiers abîmés se lisent : {lues}");
}

/// Un segment qui sort de l'image n'écrit nulle part, de quelque côté qu'il sorte.
#[test]
fn fonte_3_un_segment_faux_n_ecrit_pas_ailleurs() {
    let p = contour::Point;
    for (de, a) in [
        (p(50.0, 0.0), p(50.0, 90.0)),
        (p(-50.0, 0.0), p(-50.0, 90.0)),
        (p(1.0, -30.0), p(70.0, 90.0)),
        (p(f32::NAN, 0.0), p(1.0, 3.0)),
    ] {
        let faux = Contour {
            droits: vec![(de, a)],
            penches: vec![(de, a)],
            boite: contour::VIDE.boite,
        };
        assert_eq!(
            couverture::remplir(&faux, (4, 4), 1.0, (0.0, 0.0)).len(),
            16
        );
    }
}
