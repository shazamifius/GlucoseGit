//! Ce que la salissure promet — et surtout ce qu'elle promet de ne jamais faire.

use super::*;

fn rect(left: f64, top: f64, width: f64, height: f64) -> Rect {
    Rect {
        left,
        top,
        width,
        height,
    }
}

fn vue(x: f64, y: f64, scale: f64) -> Viewport {
    Viewport { x, y, scale }
}

#[test]
fn test_par_defaut_tout_est_sale() {
    // La règle de sûreté, et elle passe avant l'efficacité : un état neuf dont personne n'a
    // rien déclaré doit redessiner l'écran, pas le garder tel quel.
    assert_eq!(Salissure::default(), Salissure::Tout);
    assert!(!Salissure::default().est_propre());
}

#[test]
fn test_une_zone_precise_ne_reduit_jamais_une_salissure_existante() {
    // C'est la propriété qui rend l'ordre des déclarations indifférent : un geste qui salit
    // tout, suivi d'un geste qui salit un petit rectangle, doit toujours donner « tout ».
    // Sans elle, il suffirait qu'un appelant précis passe après un appelant vague pour qu'une
    // partie de l'écran reste périmée.
    let precis = rect(10.0, 10.0, 20.0, 20.0);
    assert_eq!(Salissure::Tout.avec(precis), Salissure::Tout);
    assert_eq!(
        Salissure::Tout.union(Salissure::Zones(vec![precis])),
        Salissure::Tout
    );
    assert_eq!(
        Salissure::Zones(vec![precis]).union(Salissure::Tout),
        Salissure::Tout
    );
}

#[test]
fn test_deux_zones_qui_se_recouvrent_n_en_font_qu_une() {
    // Le nœud glissé, d'un pas au suivant : l'englobant coûte moins que les deux à part.
    let a = rect(0.0, 0.0, 10.0, 10.0);
    let b = rect(2.0, 1.0, 10.0, 10.0);
    let Salissure::Zones(z) = Salissure::Rien.avec(a).avec(b) else {
        panic!("des zones");
    };
    assert_eq!(z, vec![rect(0.0, 0.0, 12.0, 11.0)]);
}

#[test]
fn test_deux_zones_eloignees_restent_a_part() {
    // 🐞 50 : le trait d'un guide qui traverse l'écran, et le nœud glissé loin de lui. Leur
    // englobant repeindrait l'écran ; à part, deux bandes.
    let noeud = rect(100.0, 100.0, 50.0, 20.0);
    let guide = rect(800.0, 0.0, 2.0, 900.0);
    let Salissure::Zones(z) = Salissure::Rien.avec(noeud).avec(guide) else {
        panic!("des zones");
    };
    assert_eq!(z, vec![noeud, guide]);
}

#[test]
fn test_une_zone_fondue_en_appelle_une_autre() {
    // a et c sont loin l'une de l'autre ; b les rejoint toutes deux. Fondue avec l'une, b
    // touche l'autre : la liste se refond jusqu'à ce que plus rien ne fonde.
    let a = rect(0.0, 0.0, 10.0, 10.0);
    let c = rect(20.0, 0.0, 10.0, 10.0);
    let b = rect(0.0, 0.0, 30.0, 10.0);
    let Salissure::Zones(z) = Salissure::Rien.avec(a).avec(c).avec(b) else {
        panic!("des zones");
    };
    assert_eq!(z, vec![rect(0.0, 0.0, 30.0, 10.0)]);
}

#[test]
fn test_rien_est_le_neutre_de_l_union() {
    let a = rect(5.0, 5.0, 5.0, 5.0);
    let za = || Salissure::Zones(vec![a]);
    assert_eq!(Salissure::Rien.union(za()), za());
    assert_eq!(za().union(Salissure::Rien), za());
    assert_eq!(Salissure::Rien.union(Salissure::Rien), Salissure::Rien);
    assert_eq!(Salissure::Rien.avec(a), za());
}

/// Les régions d'une salissure qui n'a qu'une zone.
fn une(s: Salissure, vp: Viewport, marge: f32) -> Option<Region> {
    let regions = s.regions(&vp, (1280, 800), marge)?;
    assert!(regions.len() <= 1, "{regions:?}");
    Some(regions.first().copied().unwrap_or(Region {
        x: 0,
        y: 0,
        largeur: 0,
        hauteur: 0,
    }))
}

#[test]
fn test_la_region_couvre_la_zone_marge_comprise() {
    // Un nœud de 100 × 50 posé à l'origine du monde, vue sans décalage ni zoom.
    let s = Salissure::Zones(vec![rect(100.0, 100.0, 100.0, 50.0)]);
    let region = une(s, vue(0.0, 0.0, 1.0), 30.0).expect("une zone petite donne une région");

    // La marge s'ajoute des quatre côtés : 70 = 100 − 30, et 230 = 100 + 100 + 30.
    assert_eq!((region.x, region.y), (70, 70));
    assert_eq!((region.largeur, region.hauteur), (160, 110));
}

#[test]
fn test_la_region_suit_la_vue() {
    let s = || Salissure::Zones(vec![rect(0.0, 0.0, 100.0, 100.0)]);

    // Déplacer la vue déplace la région d'autant : `world_to_screen` vaut monde × échelle + vp.
    let a = une(s(), vue(200.0, 150.0, 1.0), 0.0).expect("région");
    assert_eq!((a.x, a.y), (200, 150));
    assert_eq!((a.largeur, a.hauteur), (100, 100));

    // Zoomer la grandit dans la même proportion.
    let b = une(s(), vue(0.0, 0.0, 2.0), 0.0).expect("région");
    assert_eq!((b.largeur, b.hauteur), (200, 200));
}

#[test]
fn test_des_regions_trop_grandes_valent_toute_la_fenetre() {
    // Rendre à part puis reporter coûte l'aire deux fois : au-delà de la moitié de la
    // fenêtre, le détour coûte plus cher que le rendu complet qu'il remplace. Le seuil est le
    // point où les deux s'égalent, il n'est pas choisi — et il compte toutes les régions.
    let vp = vue(0.0, 0.0, 1.0);
    let grande = Salissure::Zones(vec![rect(0.0, 0.0, 1000.0, 700.0)]);
    assert!(grande.regions(&vp, (1280, 800), 0.0).is_none());

    let petite = Salissure::Zones(vec![rect(0.0, 0.0, 300.0, 300.0)]);
    assert!(petite.regions(&vp, (1280, 800), 0.0).is_some());

    // Deux bandes de 1280 × 150 et 1280 × 260, loin l'une de l'autre : chacune passe seule,
    // ensemble elles font plus de la moitié.
    let deux = Salissure::Zones(vec![
        rect(0.0, 0.0, 1280.0, 150.0),
        rect(0.0, 540.0, 1280.0, 260.0),
    ]);
    assert!(deux.regions(&vp, (1280, 800), 0.0).is_none());
}

#[test]
fn test_une_zone_hors_fenetre_ne_donne_rien_a_redessiner() {
    // Un nœud déplacé très loin de la vue : il a changé, mais aucun pixel de l'écran n'en
    // dépend. Redessiner « sa » région reviendrait à redessiner un rectangle vide.
    let loin = Salissure::Zones(vec![rect(-5000.0, -5000.0, 100.0, 100.0)]);
    let regions = loin.regions(&vue(0.0, 0.0, 1.0), (1280, 800), 30.0);
    assert_eq!(regions, Some(Vec::new()));
    assert_eq!(
        Salissure::Rien.regions(&vue(0.0, 0.0, 1.0), (1280, 800), 0.0),
        Some(Vec::new())
    );
}

#[test]
fn test_la_region_est_bornee_par_la_fenetre() {
    // Une zone à cheval sur le bord ne doit jamais produire de coordonnées hors du pixmap :
    // ce serait un débordement à l'écriture, pas un simple gaspillage.
    let a_cheval = Salissure::Zones(vec![rect(1200.0, 750.0, 200.0, 200.0)]);
    let region = une(a_cheval, vue(0.0, 0.0, 1.0), 30.0).expect("région");
    assert!(region.x + region.largeur <= 1280);
    assert!(region.y + region.hauteur <= 800);
}

#[test]
fn test_une_place_sale_deux_fois_ne_se_repeint_qu_une_fois() {
    // La chrome qui change donne sa place deux fois — la clé d'avant, la clé neuve.
    let r = Region {
        x: 10,
        y: 20,
        largeur: 30,
        hauteur: 40,
    };
    let loin = Region {
        x: 500,
        y: 20,
        largeur: 30,
        hauteur: 40,
    };
    assert_eq!(fondues([r, r, loin]), vec![r, loin]);
}
