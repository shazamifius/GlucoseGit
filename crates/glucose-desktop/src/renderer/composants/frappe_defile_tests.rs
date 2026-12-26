//! 🐞 363 : la bande d'un texte qui défile dans sa page.

use super::*;
use crate::renderer::card::defile::Fenetre;

/// **Un texte qui défile dans sa page se repeint par bande** : à chaque endroit où il est défilé, une
/// lettre, une ligne de plus, une ligne de moins, au-dessus de ce qu'il montre, dedans, au-dessous,
/// ou qu'il cesse de tenir. La texture refaite est l'entière, au
/// pixel ; une lettre ne repeint qu'une ligne ou deux, et rien si sa ligne est cachée.
#[test]
fn bug_363_une_lettre_dans_un_texte_qui_defile_ne_repeint_que_sa_bande() {
    let mut renderer = Renderer::new();
    let corps = long(9_000);
    let mots: Vec<usize> = (corps.match_indices(" ordinaire").map(|(i, _)| i)).collect();
    let courte = long(1_200);
    let (mut etroites, mut vides, mut entieres) = (0, 0, 0);
    for echelle in [1.0, 1.37] {
        let vp = Viewport {
            scale: echelle,
            x: 20.3,
            y: 10.7,
        };
        let regime = Regime::de((vp, 1.0), Regard::immobile(), (1080, 9000), 0.0);
        for premiere in [0, 1, 40, 100_000] {
            let voulue = Fenetre {
                premiere,
                ..Fenetre::default()
            };
            renderer.defilement.montrer("c", Fenetre::default(), voulue);
            let kit = renderer.kit();
            let page = |t: &str| {
                let fin = glucose_core::text::Selection::at(t.len());
                carte_haute(&renderer, &regime, t, (fin, LARGEUR, 50.0))
            };
            let mut essais = vec![
                (courte.clone(), corps.clone()),
                (corps.clone(), courte.clone()),
            ];
            for &ou in mots.iter().step_by(6) {
                for ajout in ["x", "\n"] {
                    let mut change = corps.clone();
                    change.insert_str(ou, ajout);
                    essais.push((corps.clone(), change.clone()));
                    essais.push((change, corps.clone()));
                }
            }
            for (avant, apres) in &essais {
                let (ancien, neuf) = (page(avant), page(apres));
                let mut pixels = ancien.rendre(kit).expect("une texture");
                let Some(rangees) = bande(kit, &ancien, &neuf) else {
                    entieres += 1;
                    continue;
                };
                assert!(repeindre(kit, &ancien, &mut pixels, &neuf));
                let entiere = neuf.rendre(kit).expect("la texture entière");
                assert!(
                    pixels.data() == entiere.data(),
                    "défilé de {premiere}, échelle {echelle} : {rangees:?} ne suffit pas"
                );
                if avant.lines().count() == apres.lines().count() {
                    vides += usize::from(rangees.is_empty());
                    etroites += usize::from(!rangees.is_empty() && rangees.len() < 120);
                }
            }
        }
    }
    assert!(
        etroites > 20,
        "une lettre visible ne repeint que sa ligne : {etroites}"
    );
    assert!(vides > 20, "une lettre cachée ne repeint rien : {vides}");
    assert!(entieres > 0, "un texte qui défile se repeint entier");
}

/// **La boîte agrandie d'ailleurs pendant qu'on y écrit** : les mêmes lignes, une autre hauteur. Le cadre du bas se repeint avec
/// la ligne changée.
#[test]
fn bug_363_une_autre_hauteur_repeint_le_cadre_du_bas() {
    let renderer = Renderer::new();
    let kit = renderer.kit();
    let vp = Viewport {
        scale: 1.0,
        x: 20.0,
        y: 10.0,
    };
    let regime = Regime::de((vp, 1.0), Regard::immobile(), (1080, 9000), 0.0);
    let (a, b) = ("un\ndeux\ntrois", "uns\ndeux\ntrois");
    for (avant, apres) in [(200.0, 260.0), (260.0, 200.0)] {
        let fin = glucose_core::text::Selection::at(1);
        let ancien = carte_haute(&renderer, &regime, a, (fin, LARGEUR, avant));
        let neuf = carte_haute(&renderer, &regime, b, (fin, LARGEUR, apres));
        let mut pixels = ancien.rendre(kit).expect("une texture");
        assert!(repeindre(kit, &ancien, &mut pixels, &neuf));
        let entiere = neuf.rendre(kit).expect("la texture entière");
        assert!(pixels.data() == entiere.data(), "de {avant} à {apres}");
    }
}
