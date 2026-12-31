//! CONTOUR-1 dans la réserve : ce qui s'écrit, ce qui se lit, ce qui se garde.

use super::*;

fn texte() -> Annotation {
    Annotation::text("t", 0.0, 0.0, "un texte")
}

fn champ(nom: &str, garde: u8, valeur: &[u8]) -> Inconnu {
    Inconnu {
        nom: nom.into(),
        garde,
        valeur: valeur.to_vec(),
    }
}

#[test]
fn contour_709_absent_veut_dire_que_personne_n_a_choisi() {
    let mut t = texte();
    assert_eq!(t.tour(), Tour::default());
    assert_eq!(t.contour_choisi(), None);
    for c in Contour::TOUS {
        t.poser_le_contour(Some(c));
        assert_eq!(t.contour_choisi(), Some(c));
        assert_eq!(
            t.tour(),
            Tour {
                contour: c,
                halo: true,
                choisi: true
            }
        );
    }
    t.poser_le_halo(false);
    assert!(!t.tour().halo);
    // Rendu au réglage, il ne porte plus rien : son document se rouvre partout.
    t.poser_le_contour(None);
    t.poser_le_halo(true);
    assert!(t.reserve().est_vide());
}

/// Les octets que `FORMAT.md` annonce, et la garde 0 : rien de ce qu'on fait au texte ne les retire.
#[test]
fn contour_709_les_octets_sont_ceux_du_format() {
    let mut t = texte();
    t.poser_le_contour(Some(Contour::Pointille));
    t.poser_le_halo(false);
    let attendu = [champ("contour", 0, b"pointille"), champ("halo", 0, b"0")];
    assert_eq!(t.reserve().champs(), attendu);
    assert!(!t.reserve().est_perissable());
}

/// Un nuage d'une version d'après se dessine rond, et se garde ; le halo change sans y toucher. Le rendre au réglage, c'est l'ôter.
#[test]
fn contour_709_un_mot_inconnu_se_dessine_rond_et_se_garde() {
    let mut t = texte();
    let (nuage, autre) = (
        champ("contour", 0, b"nuage"),
        champ("exemple.org/x", 2, b"?"),
    );
    *t.reserve_mut() = Reserve::de(vec![nuage.clone(), autre.clone()]);
    assert_eq!((t.tour().contour, t.tour().choisi), (Contour::Rond, true));
    assert_eq!(t.contour_choisi(), None);
    t.poser_le_halo(false);
    assert!(t.reserve().champs().contains(&nuage) && t.reserve().champs().contains(&autre));
    t.poser_le_contour(None);
    t.poser_le_halo(true);
    assert_eq!(t.reserve().champs(), [autre]);
}

#[test]
fn contour_709_seul_un_texte_en_a_un() {
    let mut m = Annotation::membrane("m", 0.0, 0.0, 10.0, 10.0);
    m.poser_le_contour(Some(Contour::Carre));
    assert_eq!(m.tour(), Tour::default());
}
