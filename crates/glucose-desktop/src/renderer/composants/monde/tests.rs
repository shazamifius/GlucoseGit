//! 🐞 53 : ce que la tuile relève, à l'échelle 1 et en unités locales, **est** ce que l'ancien chemin
//! relevait à l'écran — une fois multiplié par l'échelle et décalé : `écran = local × échelle +
//! (origine × échelle + vue)`. Sans la carte graphique : les nombres seuls.

use super::*;
use crate::present::formes_gpu::Genre;
use crate::renderer::card::vecteurs::carte_en_gris;
use crate::renderer::vectoriel::Releve;
use crate::renderer::Renderer;
use glucose_core::types::{Annotation, Viewport};

const TEXTE: &str = "Un texte assez long pour courir sur plusieurs lignes, dont une **grasse**, \
et un second paragraphe.\n\n- une puce\n- une autre puce\n\nFin.";

fn carte() -> Contenu {
    Contenu::Carte {
        origine: (3_217.0, 2_411.0),
        taille: (260.0, 120.0),
        corps: TEXTE.to_string(),
        teinte: (96, 165, 250),
        fond: crate::renderer::card::papier(&Renderer::new().kit().theme.clone()),
        eclaires: None,
        edition: None,
    }
}

/// Les arrondis d'un relevé : leurs cinq nombres, et leur couleur.
fn arrondis(ps: &[Primitive]) -> Vec<([f32; 5], [f32; 4])> {
    ps.iter()
        .filter_map(|p| match &p.genre {
            Genre::Arrondi { forme, .. } => Some((
                [
                    forme.gauche,
                    forme.haut,
                    forme.droite,
                    forme.bas,
                    forme.rayon,
                ],
                p.couleur,
            )),
            _ => None,
        })
        .collect()
}

fn releve_a(ctx: Pass<'_>, contenu: &Contenu, ecran: (f32, f32)) -> Vec<Primitive> {
    let mut releve = Releve::nouveau(ecran);
    carte_en_gris(&ctx, contenu.carte().expect("une carte"), &mut releve);
    releve.primitives
}

/// L'ancien chemin : la vue de l'écran, à l'échelle `e`.
fn ancien(kit: PaintKit<'_>, vp: Viewport, contenu: &Contenu) -> Vec<Primitive> {
    let echelle = WorldScale::new(vp.scale, 1.0);
    let ctx = Pass {
        vp,
        scale: echelle,
        clip: Clip::nouveau((1.0e7, 1.0e7), -1.0e7, echelle),
        ..passe_locale(kit, (0.0, 0.0))
    };
    releve_a(ctx, contenu, (1.0e7, 1.0e7))
}

/// **La tuile × l'échelle = l'ancien chemin**, à plusieurs échelles du gris et loin de l'origine, à
/// un quart de pixel près (mesuré : 0,19 au plus, sur le cadre de la carte, que l'ancien chemin
/// cale sur la grille des pixels).
#[test]
fn test_53_la_tuile_a_l_echelle_est_le_releve_a_l_ecran() {
    let contenu = carte();
    let origine = (3_000.0, 2_000.0);
    let renderer = Renderer::new();
    let kit = renderer.kit();
    let local = arrondis(&releve_a(
        passe_locale(kit, origine),
        &contenu,
        (SANS_BORNE, SANS_BORNE),
    ));
    assert!(
        local.len() > 3,
        "le témoin doit porter des formes : {}",
        local.len()
    );
    for e in [0.03, 0.08, 0.15, 0.3] {
        let vue = (20.5, 10.25);
        let ancien = arrondis(&ancien(
            kit,
            Viewport {
                scale: e,
                x: vue.0,
                y: vue.1,
            },
            &contenu,
        ));
        assert_eq!(ancien.len(), local.len(), "à {e} : même nombre de formes");
        let (dx, dy) = (origine.0 * e + vue.0, origine.1 * e + vue.1);
        for (i, ((l, cl), (a, ca))) in local.iter().zip(&ancien).enumerate() {
            let attendu = [
                (f64::from(l[0]) * e + dx) as f32,
                (f64::from(l[1]) * e + dy) as f32,
                (f64::from(l[2]) * e + dx) as f32,
                (f64::from(l[3]) * e + dy) as f32,
                (f64::from(l[4]) * e) as f32,
            ];
            for k in 0..5 {
                assert!(
                    (attendu[k] - a[k]).abs() <= 0.25,
                    "à {e}, forme {i}, champ {k} : tuile {} contre ancien {}",
                    attendu[k],
                    a[k]
                );
            }
            assert_eq!(cl, ca, "à {e}, forme {i} : la couleur");
        }
    }
}

/// Un tableau de trois noeuds_vus de texte, un par cellule de mille unités, et un pense-bête.
fn le_tableau() -> glucose_core::store::Store {
    let mut store = glucose_core::store::Store::new("monde");
    let b = store.project.active_board_id.clone();
    for (id, x) in [("a", 0.0), ("b", 1500.0), ("c", 3000.0)] {
        store.add_annotation(&b, Annotation::text(id, x, 0.0, id));
    }
    store.add_annotation(&b, Annotation::sticky("p", 3100.0, 400.0, "p"));
    store
}

/// **Les tuiles se bâtissent sous un budget, les visibles d'abord ; ce qui n'est pas prêt se
/// dessine par l'ancien chemin** (🐞 53, fiche 304) : budget nul = une tuile par image ; l'image
/// n'attend jamais la reconstruction entière ; un nœud n'est jamais dessiné deux fois (tuile et
/// ancien chemin) ni zéro fois, et un pense-bête, qui n'a pas de tuile, l'est toujours.
#[test]
fn test_53_les_tuiles_se_batissent_sous_budget_et_le_retard_se_dessine_a_l_ancienne() {
    use crate::renderer::voies::recolte::a_dessiner;
    use glucose_core::quadtree::{tous_les_rangs, SpatialHash};
    let store = le_tableau();
    let board = store.active_board().expect("un tableau");
    let mut index = SpatialHash::new(1000.0);
    index.index_board(board);
    let rangs = tous_les_rangs(board);
    let renderer = Renderer::new();
    let kit = renderer.kit();
    // L'écran ne voit que la cellule de « c » (x = 3000) : de 2900 à 4800.
    let vp = Viewport {
        scale: 0.1,
        x: -290.0,
        y: 0.0,
    };
    let regime = Regime::de(
        (vp, 1.0),
        crate::renderer::Regard::immobile(),
        (190, 600),
        0.0,
    );
    let pass = crate::params::ViewPass {
        board: Some(board),
        vp,
        visibles: &rangs,
        vues: &[],
        index: &index,
        contournement: None,
        header_h: 0.0,
        densite: 1.0,
    };
    let ecran = ecran_du_monde(&regime);
    let mut pavage = Pavage::default();
    let a_l_ancienne = |p: &Pavage| {
        let retard = Some(p.perimees.clone());
        let mut v: Vec<String> = a_dessiner(board, pass, (None, retard.as_ref()))
            .map(|a| a.id().to_string())
            .collect();
        v.sort();
        v
    };
    let avancer = |p: &mut Pavage| {
        p.avancer(
            (kit, &store, pass),
            (&[], &[], None),
            (Duration::ZERO, ecran),
        );
    };
    // Première image : une seule tuile, celle que l'écran touche.
    avancer(&mut pavage);
    assert_eq!(
        pavage.tuiles.len(),
        1,
        "un budget nul bâtit une tuile par image"
    );
    assert!(
        pavage.tuiles.contains_key(&(3, 0)),
        "la tuile visible d'abord"
    );
    assert_eq!(pavage.a_poser(&regime).0.tuiles.len(), 1);
    assert_eq!(
        a_l_ancienne(&pavage),
        ["a", "b", "p"],
        "le retard et le pense-bête"
    );
    // Deux images de plus : tout est prêt, seul le pense-bête (sans tuile) reste à l'ancienne.
    avancer(&mut pavage);
    avancer(&mut pavage);
    assert_eq!(pavage.tuiles.len(), 3);
    assert!(pavage.perimees.is_empty());
    assert_eq!(a_l_ancienne(&pavage), ["p"]);
}

/// **Une tuile périmée n'est pas posée** (🐞 53, fiche 304) : un nœud neuf dans deux cellules, un
/// budget nul — une seule tuile se relève, l'autre garde ses formes d'avant, et **ne se pose pas**
/// (ses noeuds_vus se dessinent à l'ancienne) : l'image montrerait sinon un tableau qui n'est plus le sien.
#[test]
fn test_53_une_tuile_perimee_n_est_pas_posee() {
    use glucose_core::quadtree::{tous_les_rangs, SpatialHash};
    let mut store = le_tableau();
    let renderer = Renderer::new();
    let kit = renderer.kit();
    // L'écran voit tout le tableau (de 0 à 19 200 unités).
    let vp = Viewport {
        scale: 0.1,
        x: 0.0,
        y: 0.0,
    };
    let regime = Regime::de(
        (vp, 1.0),
        crate::renderer::Regard::immobile(),
        (1920, 600),
        0.0,
    );
    let ecran = ecran_du_monde(&regime);
    let mut pavage = Pavage::default();
    let avancer = |store: &glucose_core::store::Store, budget: Duration, p: &mut Pavage| {
        let board = store.active_board().expect("un tableau");
        let mut index = SpatialHash::new(1000.0);
        index.index_board(board);
        let rangs = tous_les_rangs(board);
        let pass = crate::params::ViewPass {
            board: Some(board),
            vp,
            visibles: &rangs,
            vues: &[],
            index: &index,
            contournement: None,
            header_h: 0.0,
            densite: 1.0,
        };
        p.avancer((kit, store, pass), (&[], &[], None), (budget, ecran));
    };
    avancer(&store, Duration::from_secs(60), &mut pavage);
    assert_eq!(pavage.tuiles.len(), 3);
    assert_eq!(
        pavage.a_poser(&regime).0.tuiles.len(),
        3,
        "tout est prêt : tout se pose"
    );
    // Deux cellules changent ; une seule se relève (budget nul : une tuile par image).
    let b = store.project.active_board_id.clone();
    store.add_annotation(&b, Annotation::text("d", 100.0, 0.0, "d"));
    store.add_annotation(&b, Annotation::text("e", 1600.0, 0.0, "e"));
    avancer(&store, Duration::ZERO, &mut pavage);
    assert_eq!(pavage.perimees.len(), 1, "une tuile reste à relever");
    assert_eq!(pavage.tuiles.len(), 3, "sa tuile d'avant existe encore");
    assert_eq!(
        pavage.a_poser(&regime).0.tuiles.len(),
        2,
        "la tuile périmée ne se pose pas"
    );
}

/// **L'ordre de dessin du monde est celui du tableau** (🐞 53, fiche 305) : trois noeuds_vus dont le
/// premier du tableau est dans la dernière cellule — l'ordre des tuiles est donc l'inverse de celui
/// du tableau —, et un quatrième dans la cellule du milieu, posé après : formes et lueurs, une fois
/// fusionnées d'une tuile à l'autre, se suivent nœud par nœud dans l'ordre du tableau.
#[test]
fn test_305_l_ordre_de_dessin_du_monde_est_celui_du_tableau() {
    use crate::present::monde_gpu::fusionner;
    use glucose_core::quadtree::{tous_les_rangs, SpatialHash};
    let mut store = glucose_core::store::Store::new("ordre");
    let b = store.project.active_board_id.clone();
    for (id, x) in [
        ("n0", 2100.0),
        ("n1", 100.0),
        ("n2", 1100.0),
        ("n3", 1500.0),
    ] {
        store.add_annotation(&b, Annotation::text(id, x, 0.0, id));
    }
    let renderer = Renderer::new();
    let vp = Viewport {
        scale: 0.1,
        x: 0.0,
        y: 0.0,
    };
    let regime = Regime::de(
        (vp, 1.0),
        crate::renderer::Regard::immobile(),
        (1920, 600),
        0.0,
    );
    let board = store.active_board().expect("un tableau");
    let mut index = SpatialHash::new(1000.0);
    index.index_board(board);
    let rangs = tous_les_rangs(board);
    let pass = crate::params::ViewPass {
        board: Some(board),
        vp,
        visibles: &rangs,
        vues: &[],
        index: &index,
        contournement: None,
        header_h: 0.0,
        densite: 1.0,
    };
    let mut pavage = Pavage::default();
    pavage.avancer(
        (renderer.kit(), &store, pass),
        (&[], &[], None),
        (Duration::from_secs(60), ecran_du_monde(&regime)),
    );
    let (formes, lueurs) = pavage.a_poser(&regime);
    assert_eq!(formes.tuiles.len(), 3, "trois cellules, trois tuiles");
    // Les tuiles se suivent dans l'ordre de leurs cellules : n1, (n2, n3), n0 — pas celui du tableau.
    let ordre_des_tuiles: Vec<u32> = formes.tuiles.iter().map(|t| t.cles[0]).collect();
    assert_eq!(
        ordre_des_tuiles,
        [1, 2, 0],
        "l'ordre des tuiles n'est pas celui du tableau"
    );
    fn fusion<T>(tuiles: &[crate::present::monde_gpu::Tuile<T>]) -> Vec<u32> {
        let mut cles = Vec::new();
        let mut plages = Vec::new();
        for t in tuiles {
            let debut = cles.len() as u32;
            cles.extend(t.cles.iter());
            plages.push(debut..cles.len() as u32);
        }
        fusionner(&plages, &cles)
            .into_iter()
            .map(|e| cles[e as usize])
            .collect()
    }
    for (nom, fusionnees) in [
        ("formes", fusion(&formes.tuiles)),
        ("lueurs", fusion(&lueurs.tuiles)),
    ] {
        assert!(!fusionnees.is_empty(), "{nom} : rien à dessiner");
        assert!(
            fusionnees.windows(2).all(|w| w[0] <= w[1]),
            "{nom} : l'ordre du tableau n'est pas tenu : {fusionnees:?}"
        );
        let mut noeuds_vus = fusionnees.clone();
        noeuds_vus.dedup();
        assert_eq!(
            noeuds_vus,
            [0, 1, 2, 3],
            "{nom} : chaque nœud, une fois, dans l'ordre"
        );
    }
}
