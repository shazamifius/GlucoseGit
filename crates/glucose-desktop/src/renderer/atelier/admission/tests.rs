//! La porte d'admission, éprouvée sur des nombres fixés : la même règle dit la même chose sur
//! un téléphone et sur un serveur.
//!
//! Chaque décodage simulé tient la porte dans un fil à lui, et toute attente a un délai : une
//! règle cassée fait **tomber** l'épreuve, elle ne la bloque jamais.

use super::*;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread::JoinHandle;
use std::time::Duration;

/// Une machine qui laisse mille octets : ce qui est en vol en prend cinq cents.
fn mille() -> Option<Memoire> {
    Some(Memoire {
        totale: 4_000,
        disponible: 1_000,
    })
}

/// Le temps qu'une règle juste laisse à un décodage pour entrer ; une règle cassée ne
/// l'atteindrait jamais — l'épreuve tombe alors au lieu d'attendre sans fin.
const ENTRER: Duration = Duration::from_secs(30);
/// Le temps pendant lequel un décodage qui ne tient pas doit rester dehors.
const RESTER_DEHORS: Duration = Duration::from_millis(500);

/// Un décodage simulé : il entre par la porte, le dit, et tient jusqu'à ce qu'on le lâche.
struct Decodage {
    entre: Receiver<u64>,
    lacher: Sender<()>,
    fil: JoinHandle<()>,
}

fn decoder(porte: &'static Admission, octets: u64) -> Decodage {
    let (dire, entre) = channel();
    let (lacher, attendre) = channel::<()>();
    let fil = std::thread::spawn(move || {
        porte.pendant(octets, || {
            let _ = dire.send(porte.en_vol());
            let _ = attendre.recv();
            Some(())
        });
    });
    Decodage { entre, lacher, fil }
}

impl Decodage {
    fn finir(self) {
        let _ = self.lacher.send(());
        self.fil.join().expect("le décodage a fini");
    }
}

fn porte(machine: fn() -> Option<Memoire>) -> &'static Admission {
    Box::leak(Box::new(Admission::avec(machine)))
}

/// **Deux décodages qui ne tiennent pas ensemble passent l'un après l'autre** : le second
/// attend la fin du premier, puis entre seul ; à la fin, tout est rendu.
#[test]
fn test_memoire_3_ce_qui_ne_tient_pas_attend_la_fin_d_un_autre() {
    let porte = porte(mille);
    let premier = decoder(porte, 400);
    assert_eq!(premier.entre.recv_timeout(ENTRER), Ok(400));
    let second = decoder(porte, 200);
    assert!(
        second.entre.recv_timeout(RESTER_DEHORS).is_err(),
        "400 + 200 dépasse la moitié de 1 000 : il attend"
    );
    premier.finir();
    assert_eq!(
        second.entre.recv_timeout(ENTRER),
        Ok(200),
        "le premier fini, il entre seul"
    );
    second.finir();
    assert_eq!(porte.en_vol(), 0, "tout est rendu");
}

/// **Ce qui tient ensemble passe ensemble**, sans attendre.
#[test]
fn test_memoire_3_ce_qui_tient_ensemble_passe_ensemble() {
    let porte = porte(mille);
    let a = decoder(porte, 300);
    assert_eq!(a.entre.recv_timeout(ENTRER), Ok(300));
    let b = decoder(porte, 200);
    assert_eq!(b.entre.recv_timeout(ENTRER), Ok(500), "pile la moitié");
    a.finir();
    b.finir();
}

/// **Un décodage seul passe toujours**, même plus grand que la moitié de ce qui reste — sinon
/// une grande photo ne viendrait jamais ; et sur une machine qui ne dit pas sa mémoire, tout
/// passe, comme avant.
#[test]
fn test_memoire_3_seul_ou_sans_mesure_il_passe() {
    let seul = decoder(porte(mille), 3_000);
    assert_eq!(seul.entre.recv_timeout(ENTRER), Ok(3_000));
    seul.finir();
    let aveugle = porte(|| None);
    let a = decoder(aveugle, 10_000);
    assert_eq!(a.entre.recv_timeout(ENTRER), Ok(10_000));
    let b = decoder(aveugle, 10_000);
    assert_eq!(b.entre.recv_timeout(ENTRER), Ok(20_000));
    a.finir();
    b.finir();
}

/// **Ce que la machine entière ne tiendrait pas est refusé** (le fuzz, fiche 393) : sur une
/// machine de 4 000 octets, un décodage qui en annonce 4 001 ne commence pas, même seul — rien
/// n'est compté, rien n'attend ; 4 000 tout juste passe. Sans mesure, tout passe encore.
#[test]
fn test_memoire_3_ce_que_la_machine_ne_tiendrait_pas_est_refuse() {
    let p = porte(mille);
    let mut fait = false;
    let refuse = p.pendant(4_001, || {
        fait = true;
        Some(())
    });
    assert_eq!(refuse, None);
    assert!(!fait, "le travail n'a pas commencé");
    assert_eq!(p.en_vol(), 0);
    assert_eq!(p.pendant(4_000, || Some(7)), Some(7));
    assert_eq!(porte(|| None).pendant(u64::MAX, || Some(7)), Some(7));
    // Un en-tête de 2³¹ × 2³¹ pixels : le pic sature au lieu de déborder.
    assert_eq!(pic(0, (1 << 31, 1 << 31)), u64::MAX);
}

/// **Le pic se somme exactement** : une image de 4 × 4 a trois niveaux — 16, 4 et 1 pixels —,
/// soit 84 octets de pyramide ; plus quatre octets par pixel natif pour le décodeur (le pire
/// mesuré), et ses octets encodés.
#[test]
fn test_memoire_3_le_pic_se_somme_niveau_par_niveau() {
    assert_eq!(pic(10, (4, 4)), 10 + (16 + 4 + 1) * 4 + 16 * 4);
    // Un côté impair s'arrondit vers le haut à chaque étage : 3 × 1, puis 2 × 1, puis 1 × 1.
    assert_eq!(pic(0, (3, 1)), (3 + 2 + 1) * 4 + 3 * 4);
}

/// Un JPEG gris de ces dimensions, uni ou plein de détails.
fn jpeg((l, h): (u32, u32), uni: bool) -> Vec<u8> {
    let point = |i: u32| {
        if uni {
            128
        } else {
            (i.wrapping_mul(2_654_435_761) >> 24) as u8
        }
    };
    let points: Vec<u8> = (0..l * h).map(point).collect();
    let mut sortie = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut sortie, 60)
        .encode(&points, l, h, image::ExtendedColorType::L8)
        .expect("un JPEG");
    sortie
}

/// **Un JPEG dont presque rien n'est arrivé ne réserve pas ses points** ; entier, il se lit toujours, même d'une seule couleur, et
/// une photo coupée au milieu montre ce qu'elle a.
#[test]
fn memoire_405_un_jpeg_reduit_a_son_debut_ne_reserve_rien() {
    let taille = (2_048, 2_048);
    let porte = Admission::avec(|| None);
    let lit = |octets: &[u8]| super::super::decoder_les_octets(octets, &porte).is_ok();
    let (uni, photo) = (jpeg(taille, true), jpeg(taille, false));
    assert!(lit(&uni), "d'une seule couleur, entier");
    assert!(lit(&photo), "une photo, entière");
    assert!(lit(&photo[..photo.len() / 2]), "une photo coupée au milieu");
    let debut = &uni[..1_000];
    assert!(
        !porte_ses_carres(debut, taille),
        "huit mille bits, soixante-cinq mille carrés"
    );
    assert!(!lit(debut));
    let un_bit = vec![0; 8_192];
    assert!(porte_ses_carres(&un_bit, taille), "un bit par carré suffit");
    assert!(!porte_ses_carres(&un_bit[1..], taille));
    assert!(
        !porte_ses_carres(&un_bit, (2_049, 2_048)),
        "un carré entamé en est un"
    );
}

/// Le codage arithmétique tient plusieurs carrés dans un bit : il ne se juge pas ainsi.
#[test]
fn memoire_405_un_jpeg_arithmetique_ne_se_juge_pas_au_bit() {
    assert!(porte_ses_carres(
        &[0xFF, 0xD8, 0xFF, 0xC9, 0, 11],
        (4_096, 4_096)
    ));
    assert!(
        !porte_ses_carres(&[0xFF, 0xD8, 0xFF, 0xC4, 0, 11], (4_096, 4_096)),
        "une table n'en est pas un"
    );
}

/// **Au premier étage qui tient** dans la part d'un cache, cinq cents octets ici ; et ce qu'il
/// faudrait pour celui d'au-dessus : le double de ce qu'il demande.
#[test]
fn lignes_1_une_photo_commence_au_premier_etage_qui_tient() {
    let p = porte(mille);
    let lue = |pics: &[u64]| p.au_premier_etage(pics, |rang, manque| Some((rang, manque)));
    assert_eq!(lue(&[500, 125, 31]), Ok((0, None)));
    assert_eq!(lue(&[501, 125, 31]), Ok((1, Some(1_002))));
    assert_eq!(lue(&[8_000, 2_000, 500]), Ok((2, Some(4_000))));
    // Rien ne tient dans la part, le dernier tient dans ce qui reste.
    assert_eq!(lue(&[1_000]), Ok((0, None)));
    assert_eq!(lue(&[1_001]), Err(Refus::TropGrande(1_001)));
    assert_eq!(p.en_vol(), 0);
    let sans_mesure = porte(|| None);
    assert_eq!(
        sans_mesure.au_premier_etage(&[u64::MAX], |rang, _| Some(rang)),
        Ok(0)
    );
    assert_eq!(
        p.au_premier_etage(&[1], |_, _| None::<()>),
        Err(Refus::Illisible)
    );
}

/// **Un voisin qui se décode ne la fait pas lire en plus petit** : elle attend qu'il finisse.
#[test]
fn lignes_1_un_voisin_ne_la_reduit_pas() {
    let p = porte(mille);
    let voisin = decoder(p, 400);
    assert_eq!(voisin.entre.recv_timeout(ENTRER), Ok(400));
    let (dire, lue) = channel();
    let photo = std::thread::spawn(move || {
        let _ = dire.send(p.au_premier_etage(&[450, 112], |rang, _| Some(rang)));
    });
    assert!(lue.recv_timeout(RESTER_DEHORS).is_err(), "elle attend");
    voisin.finir();
    assert_eq!(lue.recv_timeout(ENTRER), Ok(Ok(0)), "en entier");
    photo.join().expect("finie");
}

/// **De bout en bout** : la même photo, sur une machine serrée, commence plus bas, garde sa taille
/// native et les mêmes points ; sur une machine pleine, elle le dit.
#[test]
fn lignes_1_sur_une_machine_serree_les_memes_points_en_moins() {
    // Une photo de 512 × 512 : 1,4 Mo de pyramide, dont un pour l'étage natif.
    fn serree() -> Option<Memoire> {
        Some(Memoire {
            totale: 100_000_000,
            disponible: 2_000_000,
        })
    }
    fn pleine() -> Option<Memoire> {
        Some(Memoire {
            disponible: 100_000,
            ..serree()?
        })
    }
    let octets = jpeg((512, 512), true);
    let lire = |machine| super::super::decoder_les_octets(&octets, &Admission::avec(machine));
    let (entiere, reduite) = (lire(|| None).expect("lue"), lire(serree).expect("lue"));
    assert!(entiere.entiere() && !reduite.entiere());
    assert_eq!(reduite.dimensions_natives(), (512, 512));
    assert!(reduite.native().is_none());
    let besoin = reduite.demande_pour(0).expect("son étage natif manque");
    assert!((2_000_001..4_000_000).contains(&besoin), "{besoin}");
    assert_eq!(reduite.demande_pour(1), None);
    assert_eq!(entiere.demande_pour(0), None);
    for facteur in [2, 4, 512] {
        let points = |p: &crate::renderer::photo::Pyramide| {
            p.niveau(facteur).map(|n| n.data().to_vec()).expect("tenu")
        };
        assert_eq!(points(&entiere), points(&reduite), "réduite {facteur} fois");
    }
    assert!(matches!(lire(pleine), Err(Refus::TropGrande(_))));
}
