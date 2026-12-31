//! Les nœuds vus de loin peints en bandes sont l'image peinte d'un bloc, au bit près.

use super::peindre_en;
use crate::typography::Trace;
use glucose_core::membrane_forme::{peindre, peindre_un_rectangle, Arrondi, Membrane};
use tiny_skia::{Color, Pixmap};

const L: u32 = 61;
const H: u32 = 37;

/// Un fond qui change à chaque pixel, prémultiplié : une composition déplacée d'une ligne, ou
/// faite dans un autre ordre, s'y voit.
fn fond() -> Pixmap {
    let mut p = Pixmap::new(L, H).expect("une image");
    for (i, px) in p.data_mut().chunks_mut(4).enumerate() {
        let (x, y) = ((i as u32 % L) as u8, (i as u32 / L) as u8);
        px.copy_from_slice(&[x.wrapping_mul(4), y.wrapping_mul(7), x ^ y, 255]);
    }
    p
}

/// Un nœud et une puce coupés par la frontière de deux bandes (la ligne 19 quand il y en a deux),
/// ses lignes grises, et des traces qui se recouvrent à demi : l'ordre compte.
fn traces() -> Vec<Trace> {
    let gris = Color::from_rgba(0.6, 0.6, 0.62, 0.45).expect("une couleur");
    let rose = Color::from_rgba(0.9, 0.3, 0.5, 0.7).expect("une couleur");
    vec![
        Trace::Membrane(Membrane::plein(
            Arrondi::nouveau(3.3, 12.6, 40.2, 13.9, 5.0),
            [0.1, 0.1, 0.12],
            1.0,
        )),
        Trace::de((Arrondi::nouveau(5.4, 14.1, 30.7, 2.3, 0.0), gris)),
        Trace::de((Arrondi::nouveau(5.4, 18.55, 22.1, 0.9, 0.0), gris)),
        Trace::de((Arrondi::nouveau(27.0, 15.2, 7.6, 7.6, 3.8), rose)),
        Trace::Membrane(Membrane::plein(
            Arrondi::nouveau(30.1, 17.4, 25.0, 15.3, 7.5),
            [0.5, 0.7, 0.2],
            0.5,
        )),
        Trace::de((Arrondi::nouveau(0.0, 18.0, 61.0, 2.0, 0.0), rose)),
    ]
}

/// L'image peinte d'un bloc, par les peintres de l'image entière.
fn d_un_bloc() -> Pixmap {
    let mut p = fond();
    let (pixels, _) = p.data_mut().as_chunks_mut::<4>();
    for trace in traces() {
        match trace {
            Trace::Membrane(m) => {
                peindre(&m, pixels, L, H);
            }
            Trace::Rectangle(boite, teinte, alpha) => {
                peindre_un_rectangle(boite, (teinte, alpha), pixels, (L, H));
            }
        }
    }
    p
}

#[test]
fn test_les_noeuds_vus_de_loin_en_bandes_sont_l_image_d_un_bloc() {
    let attendue = d_un_bloc();
    assert_ne!(attendue.data(), fond().data(), "les traces peignent");
    let traces = traces();
    // Une bande par fil, puis plus de bandes que de fils, prises à mesure.
    for decoupe in (1..=9).map(|b| (b, b)).chain([(7, 2), (9, 3)]) {
        let bandes = decoupe.0;
        let mut p = fond();
        peindre_en(decoupe, &mut p.as_mut(), &traces);
        assert!(
            p.data() == attendue.data(),
            "{bandes} bandes : l'image diffère"
        );
    }
}

/// **Noter un nœud vu de loin, c'est le peindre** : deux nœuds qui se recouvrent, notés puis peints
/// en bandes, donnent l'image que leur dessin, l'un après l'autre, donne d'un bloc — papier, gris
/// des lignes, plaque de code, puces. De près, un nœud ne se note pas : ses lettres passent par
/// `tiny-skia`.
#[test]
fn test_un_noeud_note_de_loin_est_le_noeud_dessine() {
    use super::DeLoin;
    use crate::renderer::card::{draw_card_contenu, TextCard};
    use crate::renderer::pass::{Clip, Pass};
    use crate::renderer::scale::WorldScale;
    use glucose_core::types::Viewport;
    let renderer = crate::renderer::Renderer::new();
    let kit = renderer.kit();
    let corps = "# L'eau\n\nUn composé chimique, essentiel à tout ce qui vit.\n\n- polaire\n- \
                 trois états\n\n```\nH2O = 2 H + O\n```\n\nElle couvre la Terre.";
    let ctx = |zoom: f64| Pass {
        typography: kit.typography,
        math: kit.math,
        mises_en_page: kit.mises_en_page,
        tints: kit.tints,
        theme: kit.theme,
        vp: Viewport {
            x: 13.3,
            y: 7.7,
            scale: zoom,
        },
        scale: WorldScale::new(zoom, 1.0),
        clip: Clip::nouveau(
            (L as f32 * 4.0, H as f32 * 4.0),
            0.0,
            WorldScale::new(zoom, 1.0),
        ),
        poignees: true,
    };
    let carte = |origin, fond| TextCard {
        origin,
        size: (600.0, 400.0),
        body: corps,
        tint: (120, 160, 220),
        encre: None,
        bord: Default::default(),
        fond,
        eclaires: None,
        selected: false,
        editing: None,
        defile: Default::default(),
    };
    let cartes = || {
        [
            carte((0.0, 0.0), Some((20, 16, 16))),
            carte((340.3, 190.9), Some((40, 44, 52))),
        ]
    };
    let image = || {
        let mut p = Pixmap::new(L * 4, H * 4).expect("une image");
        p.fill(Color::from_rgba8(9, 30, 60, 255));
        p
    };
    let de_loin = ctx(0.13);
    let mut attendue = image();
    for c in cartes() {
        draw_card_contenu(&de_loin, &mut attendue.as_mut(), c);
    }
    assert_ne!(attendue.data(), image().data(), "les nœuds peignent");
    let mut notee = image();
    let mut liste = DeLoin::default();
    for c in cartes() {
        assert!(
            liste.noter(&de_loin, c, 1.0).is_none(),
            "de loin, le nœud se note"
        );
    }
    liste.peindre(&mut notee.as_mut());
    assert!(
        notee.data() == attendue.data(),
        "le nœud noté diffère du nœud dessiné"
    );
    let [une, _] = cartes();
    assert!(
        liste.noter(&ctx(1.0), une, 1.0).is_some(),
        "de près, ses lettres"
    );
}
