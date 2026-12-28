//! LIGNES-1 : lue au fil de ses lignes ou en entier, une photo a les mêmes points, à chaque étage.

use super::*;
use image::{ExtendedColorType, ImageEncoder, ImageFormat};

/// Des points tous différents, de `k` octets.
fn points((l, h): (u32, u32), k: usize) -> Vec<u8> {
    (0..l * h)
        .flat_map(|i| (0..k).map(move |c| ((i * 37 + c as u32 * 91 + i / 7) % 256) as u8))
        .collect()
}

fn png((l, h): (u32, u32), (couleur, octets): (ExtendedColorType, usize)) -> Vec<u8> {
    let mut sortie = Vec::new();
    image::codecs::png::PngEncoder::new(&mut sortie)
        .write_image(&points((l, h), octets), l, h, couleur)
        .expect("png encodé");
    sortie
}

fn jpeg((l, h): (u32, u32), (couleur, octets): (ExtendedColorType, usize)) -> Vec<u8> {
    let mut sortie = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut sortie, 90)
        .write_image(&points((l, h), octets), l, h, couleur)
        .expect("jpeg encodé");
    sortie
}

const COULEURS: [(ExtendedColorType, usize); 7] = [
    (ExtendedColorType::L8, 1),
    (ExtendedColorType::La8, 2),
    (ExtendedColorType::Rgb8, 3),
    (ExtendedColorType::Rgba8, 4),
    (ExtendedColorType::L16, 2),
    (ExtendedColorType::Rgb16, 6),
    (ExtendedColorType::Rgba16, 8),
];

const TAILLES: [(u32, u32); 7] = [
    (1, 1),
    (1, 9),
    (3, 1),
    (8, 8),
    (37, 23),
    (64, 33),
    (17, 100),
];

const ORIENTATIONS: [Orientation; 8] = [
    Orientation::NoTransforms,
    Orientation::FlipHorizontal,
    Orientation::FlipVertical,
    Orientation::Rotate180,
    Orientation::Rotate90,
    Orientation::Rotate90FlipH,
    Orientation::Rotate270,
    Orientation::Rotate270FlipH,
];

/// Le chemin de l'image entière : décodée, tournée, puis réduite.
fn entiere(octets: &[u8], orientation: Orientation) -> Option<Pyramide> {
    let rgba = image::load_from_memory(octets).ok()?.to_rgba8();
    let mut natif = Niveau::vide(rgba.width(), rgba.height())?;
    premultiplier(rgba.as_raw(), natif.octets_mut()?);
    Pyramide::batir(natif.oriente(orientation)?)
}

fn au_fil(
    octets: &[u8],
    format: ImageFormat,
    orientation: Orientation,
    plancher: usize,
) -> Option<Pyramide> {
    let mut photo = Photo::ouvrir(octets, Some(format)).expect("se lit au fil de ses lignes");
    photo.orientation = orientation;
    photo.pyramide(plancher)
}

fn memes(lue: &Pyramide, temoin: &Pyramide, plancher: usize, cas: &str) {
    assert_eq!(
        lue.niveaux_construits(),
        temoin.niveaux_construits(),
        "{cas}"
    );
    assert_eq!(lue.opaque(), temoin.opaque(), "{cas}");
    for rang in 0..temoin.niveaux_construits() {
        let (a, b) = (&lue.niveaux[rang], &temoin.niveaux[rang]);
        assert_eq!(
            (a.largeur, a.hauteur),
            (b.largeur, b.hauteur),
            "{cas}, étage {rang}"
        );
        match a.vue() {
            Some(vue) => assert_eq!(
                Some(vue.data()),
                b.vue().map(|v| v.data()),
                "{cas}, étage {rang}"
            ),
            None => assert!(rang < plancher, "{cas}, étage {rang} perdu"),
        }
    }
}

/// **Chaque couleur, chaque taille, chaque sens, chaque plancher** : au point près.
#[test]
fn lignes_1_au_fil_ou_en_entier_les_memes_points() {
    for taille in TAILLES {
        for couleur in COULEURS {
            let mut fichiers = vec![(png(taille, couleur), ImageFormat::Png)];
            if matches!(couleur.0, ExtendedColorType::L8 | ExtendedColorType::Rgb8) {
                fichiers.push((jpeg(taille, couleur), ImageFormat::Jpeg));
            }
            for (octets, format) in &fichiers {
                for orientation in ORIENTATIONS {
                    let temoin = entiere(octets, orientation).expect("décodée");
                    for plancher in 0..temoin.niveaux_construits() {
                        let lue = au_fil(octets, *format, orientation, plancher).expect("lue");
                        let cas = format!(
                            "{format:?} {taille:?} {couleur:?} {orientation:?}, dès {plancher}"
                        );
                        memes(&lue, &temoin, plancher, &cas);
                    }
                }
            }
        }
    }
}

/// **Une photo coupée montre ce qu'elle a**, pareil par les deux chemins. Après la coupure, rien n'est arrivé : chacun remplit à
/// sa façon.
#[test]
fn lignes_1_une_photo_coupee_montre_autant() {
    let entier = jpeg((200, 160), (ExtendedColorType::Rgb8, 3));
    for part in [30, 50, 90] {
        let coupe = &entier[..entier.len() * part / 100];
        let temoin = entiere(coupe, Orientation::NoTransforms);
        let lue = au_fil(coupe, ImageFormat::Jpeg, Orientation::NoTransforms, 0);
        let (lue, temoin) = (lue.expect("montrée"), temoin.expect("montrée"));
        // Les lignes dont les octets sont là, à une rangée de blocs près ; l'en-tête en prend sa part.
        let arrivees = 200 * 4 * (160 * (part - 10) / 100);
        let haut = |p: &Pyramide| p.native().expect("sa taille").data()[..arrivees].to_vec();
        assert!(haut(&lue) == haut(&temoin), "à {part} %");
        // Le reste est vide : le haut de la photo ne s'y répète pas.
        let points = lue.native().expect("sa taille").data().to_vec();
        let repete = |k: usize| points[k * 200 * 4..] == points[..(160 - k) * 200 * 4];
        assert!(!(8..=152).step_by(8).any(repete), "à {part} %, deux fois");
    }
    let entier = png((200, 160), (ExtendedColorType::Rgb8, 3));
    let coupe = &entier[..entier.len() / 2];
    assert!(entiere(coupe, Orientation::NoTransforms).is_none());
    assert!(au_fil(coupe, ImageFormat::Png, Orientation::NoTransforms, 0).is_none());
}

/// Un décodeur qui finit sans erreur après ces lignes-là.
struct Donne(u32);

impl super::Lignes for Donne {
    fn lire(&mut self, verser: &mut dyn FnMut(&[u8])) -> Option<()> {
        (0..self.0).for_each(|_| verser(&[7; 4]));
        Some(())
    }
}

/// **Un décodeur qui s'arrête trop tôt sans le dire ne passe pas pour une photo entière** : ses dernières rangées seraient vides.
#[test]
fn lignes_1_une_ligne_manque_et_la_photo_ne_se_montre_pas() {
    let photo = |lignes| Photo {
        lignes: Box::new(Donne(lignes)),
        dimensions: (4, 6),
        forme: (1, 1),
        orientation: Orientation::NoTransforms,
    };
    assert!(photo(6).pyramide(0).is_some());
    assert!(photo(5).pyramide(0).is_none());
}
