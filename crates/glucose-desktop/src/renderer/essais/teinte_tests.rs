//! **La couleur de la fenêtre allumée** (fiche 731) : une seule, et la bonne.

use super::tests::{rendu_avec, tableau, texte};
use super::*;
use crate::essais::teinte::Teinte;
use crate::essais::Essais;
use glucose_core::couleur::Oklch;
use glucose_core::types::{Domain, DomainAssignment};

/// La lumière du bloc choisi, sans son grain.
fn allumee(choisi: &str, teinte: Teinte) -> Lumiere {
    allumee_sur(choisi, teinte, None)
}

/// La même, chaque texte portant ce sujet-là, de cette couleur.
fn allumee_sur(choisi: &str, teinte: Teinte, sujet: Option<&str>) -> Lumiere {
    let mut app = tableau();
    let ici = app.store.project.active_board_id.clone();
    if let Some(couleur) = sujet {
        app.store.project.domains.push(Domain {
            id: "eau".into(),
            name: "eau".into(),
            color: couleur.into(),
            icon: "E".into(),
            defini_a: 1,
        });
        let textes = app.store.active_board_mut().expect("un tableau");
        for a in &mut textes.annotations {
            a.domains_mut().push(DomainAssignment {
                domain_id: "eau".into(),
                weight: 1.0,
            });
        }
    }
    let mut membrane = Annotation::membrane("verte", 90.0, 380.0, 400.0, 200.0);
    if let Annotation::Membrane { color, .. } = &mut membrane {
        *color = Some("#22c55e".into());
    }
    app.store.add_annotation(&ici, membrane);
    let mut dedans = texte("dedans", 120.0, None, Some("verte"));
    if let Annotation::Text { y, .. } = &mut dedans {
        *y = 420.0;
    }
    app.store.add_annotation(&ici, dedans);
    app.store.clear_selection();
    app.store.selected_annotation_ids.push(choisi.into());
    let mut essais = Essais::default().basculer(Essai::Fenetre);
    essais.teinte = teinte;
    let (_, lumieres) = rendu_avec(&mut app, essais, &[]);
    let mut lumiere = lumieres.into_iter().next().expect("la fenêtre");
    (lumiere.grain.saut, lumiere.grain.force) = (0.0, 0.0);
    lumiere
}

/// Ce qu'on en voit tout autour du bloc, sur la toile, là où une couleur se distingue du gris.
fn couleurs(l: &Lumiere) -> Vec<Oklch> {
    let c = &l.carte;
    let au_bord = |t: f32| {
        [
            (c.gauche + t * (c.droite - c.gauche), c.haut),
            (c.gauche + t * (c.droite - c.gauche), c.bas),
        ]
    };
    let points = (0..=10).flat_map(|k| au_bord(k as f32 / 10.0));
    let loin = [4.0, 12.0, 25.0, 45.0];
    let mut vues = Vec::new();
    for (x, y) in points {
        for d in loin {
            let y = if y > c.haut { y + d } else { y - d };
            let [r, v, b, a] = l.en((x, y));
            let octet = |p: f32, f: f32| ((p + f * (1.0 - a)) * 255.0).round() as u8;
            let vue = Oklch::des_octets((
                octet(r, l.fond[0]),
                octet(v, l.fond[1]),
                octet(b, l.fond[2]),
            ));
            vues.extend((vue.c > 0.03).then_some(vue));
        }
    }
    vues
}

/// De combien la nuance s'éloigne de celle-là, au plus, en radians.
fn s_eloigne(vues: &[Oklch], de: (u8, u8, u8)) -> f64 {
    let voulue = Oklch::des_octets(de).h;
    let ecart = |c: &Oklch| (c.h - voulue).sin().atan2((c.h - voulue).cos()).abs();
    vues.iter().map(ecart).fold(0.0, f64::max)
}

/// **Une couleur, tout autour** : celle qu'on a choisie pour ce texte, sinon celle de sa membrane, sinon le violet. Le prisme, lui, en
/// a plusieurs ; et la fenêtre presque blanche, aucune qui se remarque.
#[test]
fn essais_731_une_seule_couleur_et_la_bonne() {
    for (choisi, couleur) in [
        ("rouge", (0xff, 0x0d, 0x4b)),
        ("dedans", (0x22, 0xc5, 0x5e)),
    ] {
        let vues = couleurs(&allumee(choisi, Teinte::Une));
        assert!(vues.len() > 40, "{choisi} : {} points", vues.len());
        let loin = s_eloigne(&vues, couleur);
        assert!(loin < 0.35, "{choisi} : {loin}");
        let prisme = s_eloigne(&couleurs(&allumee(choisi, Teinte::Prisme)), couleur);
        assert!(prisme > 1.0, "{choisi}, au prisme : {prisme}");
    }
    // La couleur choisie l'emporte sur le sujet ; sans elle, le sujet donne la sienne.
    for (choisi, couleur) in [
        ("rouge", (0xff, 0x0d, 0x4b)),
        ("voisin", (0x2a, 0x8c, 0xf9)),
    ] {
        let loin = s_eloigne(
            &couleurs(&allumee_sur(choisi, Teinte::Une, Some("#2a8cf9"))),
            couleur,
        );
        assert!(loin < 0.35, "{choisi}, d'un sujet bleu : {loin}");
    }
    // Un texte qui n'a de couleur nulle part.
    let mut sans = allumee("voisin", Teinte::Une);
    let fenetre = Fenetre::derriere((200.0, 50.0)).de_teinte(Teinte::Une, || None);
    sans.loi = Loi::Fenetre(Box::new(fenetre));
    let loin = s_eloigne(&couleurs(&sans), (0xa7, 0x8b, 0xfa));
    assert!(loin < 0.35, "sinon le violet : {loin}");
    let pale = couleurs(&allumee("rouge", Teinte::Blanche));
    let vive = pale.iter().map(|c| c.c).fold(0.0, f64::max);
    assert!(vive < 0.08, "presque blanche : {vive}");
}

/// **Au plus vif, la lumière pâlit**, quelle que soit la couleur : un jaune ne reste pas moutarde.
#[test]
fn essais_731_le_coeur_palit_de_toutes_les_couleurs() {
    for couleur in [
        (251, 191, 36),
        (0, 0, 255),
        (255, 0, 0),
        (0, 255, 0),
        (0, 0, 0),
    ] {
        let fenetre = Fenetre::derriere((244.0, 52.0)).de_teinte(Teinte::Une, || Some(couleur));
        let grain = grain::Reglage::pour(Default::default(), 1.0);
        // Le coin en bas à gauche, où elle est la plus forte ; le grain n'y dit rien, à sa clarté moyenne.
        let [r, v, b, a] = fenetre.en((-6.0, 50.0), 1.0, ((0.0, &grain), [13.0 / 255.0; 3]));
        assert!(a > 0.7, "{couleur:?} : {a}");
        assert!(r.min(v).min(b) > 0.35, "{couleur:?} : {r} {v} {b}");
        // Elle pâlit vers elle-même, pas vers le lavande.
        match couleur {
            (251, 191, 36) => assert!(b < r && b < v, "{couleur:?} : {r} {v} {b}"),
            (0, 255, 0) => assert!(v > r && v > b, "{couleur:?} : {r} {v} {b}"),
            _ => {}
        }
    }
}
