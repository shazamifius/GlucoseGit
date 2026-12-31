//! Un texte coupé dit combien de lignes manquent, et son compte ne recouvre rien.

use super::*;
use tiny_skia::Color;

const STYLE: TextStyle = TextStyle {
    size: 10.0,
    color: Color::WHITE,
    face: Face::Regular,
};

fn coupees<'a>(typo: &Typography, texte: &'a str, largeur: f32) -> Vec<&'a str> {
    let avance = |_: usize, c: char| typo.advance(c, STYLE.size, STYLE.face);
    (wrap_paragraph(texte, largeur, avance).into_iter())
        .map(|(a, b)| &texte[a..b])
        .collect()
}

/// **Le compte est exact, et tient à côté de la dernière ligne**, à toute largeur et toute place : les lignes montrées en
/// entier et les lignes comptées font toutes les lignes.
#[test]
fn bug_536_une_coupe_dit_combien_de_lignes_manquent() {
    let typo = Typography::new();
    let texte = "la ville au loin sous la pluie et quelqu'un qui marche ".repeat(6);
    let mut comptees = 0;
    for largeur in [20.0_f32, 60.0, 90.0, 140.0, 240.0, 400.0] {
        let lignes = coupees(&typo, &texte, largeur);
        for places in 1..=lignes.len() {
            let m = tenir(&typo, lignes.clone(), (largeur, places), STYLE);
            assert_eq!(m.lignes.len(), places);
            let Some(c) = m.compte else {
                assert_eq!(places, lignes.len(), "coupé sans le dire");
                assert_eq!(m.lignes, lignes);
                continue;
            };
            let derniere = m.lignes[places - 1].trim_end();
            let large = typo.measure_text(derniere, STYLE.size, STYLE.face).0;
            assert!(
                large + c.largeur <= largeur.max(c.largeur) + 0.5,
                "{largeur} {places}"
            );
            let entieres = (m.lignes.iter().zip(&lignes))
                .filter(|(a, b)| a.trim_end() == b.trim_end())
                .count();
            if c.mots != "↓" {
                assert_eq!(c.mots, signe::texte(Cote::Bas, lignes.len() - entieres));
                comptees += 1;
            }
        }
    }
    assert!(comptees > 20, "le cas n'est pas exercé : {comptees}");
}

/// Ce qui tient ne change pas, et aucune place ne montre rien.
#[test]
fn bug_536_ce_qui_tient_ne_dit_rien() {
    let typo = Typography::new();
    let m = tenir(&typo, vec!["une ligne"], (200.0, 2), STYLE);
    assert!(m.compte.is_none() && m.lignes == ["une ligne"]);
    let m = tenir(&typo, vec!["une ligne"], (200.0, 0), STYLE);
    assert!(m.compte.is_none() && m.lignes.is_empty());
}
