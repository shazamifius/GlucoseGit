//! Le modèle du document, ce que seul le bureau exerçait (gardes du singe, cargo-mutants) : les
//! relations des flèches, la couleur propre, le déplacement d'un nœud, le zoom ancré, ce qu'un
//! tableau rend et ce qu'un rectangle prend.

use glucose_core::geometry::Rect;
use glucose_core::types::{
    Annotation, ArrowPredicate, AssetRef, AssetStore, Board, BoardImage, CanvasFolder, Format,
    Grille, Mesure, Numerotation, PlaceDuNumero, Plan, Planche, Point2D, Project, Recadrage,
    Remise, StickyOperator, StoryboardPanel, Viewport,
};

#[test]
fn test_chaque_relation_a_son_rang_et_ses_mots() {
    for (rang, p) in ArrowPredicate::ALL.into_iter().enumerate() {
        assert_eq!(p.rank(), rang);
    }
    let mots: Vec<&str> = ArrowPredicate::ALL.iter().map(|p| p.label()).collect();
    assert_eq!(
        mots,
        [
            "est précurseur de",
            "contredit",
            "hérite de",
            "inspire",
            "dépend de",
            "illustre"
        ]
    );
}

#[test]
fn test_un_pense_bete_operateur_n_a_pas_de_couleur_a_lui() {
    let mut p = Annotation::sticky("s", 0.0, 0.0, "x");
    if let Annotation::Sticky { bg_color, .. } = &mut p {
        *bg_color = Some("#ff0000".into());
    }
    assert_eq!(p.couleur_propre(), Some("#ff0000"));
    if let Annotation::Sticky { operator, .. } = &mut p {
        *operator = Some(glucose_core::types::StickyOperator::And);
    }
    assert_eq!(p.couleur_propre(), None);
}

#[test]
fn test_poser_l_origine_d_une_fleche_garde_son_vecteur_et_ses_coudes() {
    let mut f = Annotation::arrow("f", 10.0, 20.0, 40.0, 70.0);
    if let Annotation::Arrow { waypoints, .. } = &mut f {
        waypoints.push(Point2D { x: 15.0, y: 25.0 });
    }
    f.move_to(100.0, 200.0);
    let Annotation::Arrow {
        x,
        y,
        x2,
        y2,
        waypoints,
        ..
    } = &f
    else {
        panic!("une flèche");
    };
    assert_eq!((*x, *y, *x2, *y2), (100.0, 200.0, 130.0, 250.0));
    assert_eq!((waypoints[0].x, waypoints[0].y), (105.0, 205.0));
}

#[test]
fn test_le_zoom_garde_en_place_le_point_sous_le_curseur() {
    let mut v = Viewport {
        x: 10.0,
        y: 20.0,
        scale: 2.0,
    };
    v.zoom_at(1.5, 100.0, 200.0, (0.0, 100.0));
    assert_eq!((v.x, v.y, v.scale), (-35.0, -70.0, 3.0));
}

#[test]
fn test_un_tableau_rend_chaque_noeud_par_son_identifiant_et_ce_qu_un_rectangle_prend() {
    let mut b = Board::new("b", "plateau");
    b.images = vec![
        BoardImage::new("i0", 900.0, 900.0, 10.0, 10.0),
        BoardImage::new("i", 10.0, 10.0, 20.0, 20.0),
    ];
    b.folders = vec![
        CanvasFolder::new("d0", "loin", "c0"),
        CanvasFolder::new("d", "là", "c"),
    ];
    (b.folders[0].x, b.folders[0].y) = (900.0, 900.0);
    (b.folders[1].x, b.folders[1].y) = (40.0, 40.0);
    b.annotations = vec![
        Annotation::membrane("m", 0.0, 0.0, 800.0, 800.0),
        Annotation::text("t", 50.0, 50.0, "x"),
        Annotation::arrow("f", 900.0, 100.0, 950.0, 100.0),
    ];
    assert_eq!(b.image("i").map(|i| i.id.as_str()), Some("i"));
    assert_eq!(b.annotation("t").map(|a| a.id()), Some("t"));
    assert_eq!(b.dossier("d").map(|f| f.id.as_str()), Some("d"));
    assert_eq!(b.image("absent"), None);
    let fleches: Vec<&str> = b.fleches().map(|a| a.id()).collect();
    assert_eq!(fleches, ["f"]);
    // Tracé dans le vide de la membrane : elle n'est pas prise, ce qu'elle porte l'est.
    let pris = b.pris_par(
        Rect::new(5.0, 5.0, 100.0, 100.0),
        |_| true,
        None,
        &Default::default(),
        |a, r| glucose_core::arrow::touche_in(a, &b, r),
    );
    assert_eq!(pris.images, ["i"]);
    assert_eq!(pris.annotations, ["t"]);
    assert_eq!(pris.dossiers, ["d"]);
    // Tracé en débordant d'elle, il la prend aussi.
    let pris = b.pris_par(
        Rect::new(-50.0, -50.0, 150.0, 150.0),
        |_| true,
        None,
        &Default::default(),
        |a, r| glucose_core::arrow::touche_in(a, &b, r),
    );
    assert_eq!(pris.annotations, ["m", "t"]);
    // Un texte qui entoure le rectangle reste pris : seul le vide d'une membrane s'y soustrait.
    let pris = b.pris_par(
        Rect::new(52.0, 52.0, 2.0, 2.0),
        |id| id != "d",
        None,
        &Default::default(),
        |a, r| glucose_core::arrow::touche_in(a, &b, r),
    );
    assert_eq!(pris.annotations, ["t"]);
    assert!(pris.dossiers.is_empty());
}

#[test]
fn test_le_point_de_la_source_d_une_photo_tournee_de_biais() {
    let mut i = BoardImage::new("i", 100.0, 50.0, 200.0, 100.0);
    i.rotation = std::f64::consts::FRAC_PI_6;
    // Le point (u 0,75 ; v 0,8) de la boîte, tourné de 30° autour du centre.
    let (lx, ly) = (50.0, 30.0);
    let (c, s) = (i.rotation.cos(), i.rotation.sin());
    let (u, v) = i
        .point_de_la_source(100.0 + lx * c - ly * s, 50.0 + lx * s + ly * c)
        .expect("dans la boîte");
    assert!((u - 0.75).abs() < 1e-9 && (v - 0.8).abs() < 1e-9, "{u} {v}");
    // Une boîte à l'envers sur un seul côté n'a aucun point.
    i.rotation = 0.0;
    i.width = -200.0;
    assert_eq!(i.point_de_la_source(100.0, 50.0), None);
}

#[test]
fn test_les_operateurs_ont_chacun_leur_nom_leur_mot_et_leur_largeur() {
    let dits: Vec<_> = StickyOperator::TOUS
        .iter()
        .map(|o| (o.id(), o.label(), o.default_width()))
        .collect();
    assert_eq!(
        dits,
        [
            ("et", "ET", 80.0),
            ("ou", "OU", 80.0),
            ("mais", "MAIS", 80.0),
            ("parce-que", "PARCE QUE", 130.0)
        ]
    );
    assert_eq!(StickyOperator::de_l_id("mais"), Some(StickyOperator::But));
    assert_eq!(StickyOperator::de_l_id("donc"), None);
}

#[test]
fn test_le_projet_parcourt_toutes_ses_images_et_retrouve_au_rang() {
    let mut p = Project::new("x");
    p.boards[0].images = vec![BoardImage::new("a", 0.0, 0.0, 1.0, 1.0)];
    let mut autre = Board::new("b", "autre");
    autre.images = vec![BoardImage::new("c", 0.0, 0.0, 1.0, 1.0)];
    autre.annotations = vec![
        Annotation::text("t", 0.0, 0.0, "x"),
        Annotation::text("u", 0.0, 0.0, "y"),
    ];
    p.boards.push(autre);
    let ids: Vec<&str> = p.toutes_les_images().map(|i| i.id.as_str()).collect();
    assert_eq!(ids, ["a", "c"]);
    assert_eq!(p.toutes_les_images_mut().count(), 2);
    assert_eq!(p.annotation_au_rang("b", 1).map(|a| a.id()), Some("u"));
    assert_eq!(p.annotation_au_rang("b", 2), None);
    assert_eq!(p.nombre_d_annotations(), 2);
    let mut objets = AssetStore::new();
    assert!(objets.is_empty());
    objets.insert("a", vec![1]);
    assert!(!objets.is_empty());
}

#[test]
fn test_une_reference_dit_si_elle_est_integree_ou_liee() {
    let integree = AssetRef::Embed {
        sha256: "a".into(),
        mime: "image/png".into(),
        size_bytes: None,
    };
    let liee = AssetRef::Link {
        href: "x".into(),
        sha256: None,
        size_bytes: None,
    };
    assert!(integree.is_embed() && !integree.is_link());
    assert!(liee.is_link() && !liee.is_embed());
}

#[test]
fn test_la_densite_la_boite_penchee_et_la_taille_d_origine_d_une_photo() {
    let mut i = BoardImage::new("i", 100.0, 50.0, 200.0, 100.0);
    i.original_width = 400.0;
    i.original_height = 200.0;
    assert_eq!(i.pixels_par_unite(), 2.0);
    i.width = 0.0;
    assert_eq!(i.pixels_par_unite(), 0.0, "sans largeur, rien à montrer");
    i.width = 200.0;
    i.rotation = std::f64::consts::FRAC_PI_6;
    let (c, s) = (i.rotation.cos(), i.rotation.sin());
    let (hx, hy) = ((200.0 * c + 100.0 * s) / 2.0, (200.0 * s + 100.0 * c) / 2.0);
    let b = i.bounds();
    let attendu = Rect::new(100.0 - hx, 50.0 - hy, 2.0 * hx, 2.0 * hy);
    for (a, e) in [
        (b.left, attendu.left),
        (b.top, attendu.top),
        (b.width, attendu.width),
        (b.height, attendu.height),
    ] {
        assert!((a - e).abs() < 1e-9, "{b:?} ≠ {attendu:?}");
    }
    // Un original dont une dimension est inconnue ne dit rien : la photo est déjà « à son origine ».
    for (ow, oh) in [(0.0, 100.0), (100.0, 0.0)] {
        let mut j = BoardImage::new("j", 0.0, 0.0, 50.0, 100.0);
        (j.original_width, j.original_height) = (ow, oh);
        assert!(j.est_remise(Remise::TailleEtAngle), "{ow} × {oh}");
    }
}

#[test]
fn test_chaque_orientation_exif_fait_suivre_a_chaque_marge_son_bord() {
    let cadre = Recadrage::depuis_les_marges(0.1, 0.2, 0.3, 0.4);
    // Gauche, haut, droite, bas, une fois l'orientation posée.
    let attendu = [
        (1, [0.1, 0.2, 0.3, 0.4]),
        (2, [0.3, 0.2, 0.1, 0.4]),
        (3, [0.3, 0.4, 0.1, 0.2]),
        (4, [0.1, 0.4, 0.3, 0.2]),
        (5, [0.2, 0.1, 0.4, 0.3]),
        (6, [0.4, 0.1, 0.2, 0.3]),
        (7, [0.4, 0.3, 0.2, 0.1]),
        (8, [0.2, 0.3, 0.4, 0.1]),
        (9, [0.1, 0.2, 0.3, 0.4]),
    ];
    for (exif, [g, h, d, b]) in attendu {
        let c = cadre.oriente(exif);
        let (mg, mh, md, mb) = c.marges();
        let (vu, voulu) = ([mg, mh, md, mb], [g, h, d, b]);
        assert!(
            vu.iter().zip(voulu).all(|(a, e)| (a - e).abs() < 1e-9),
            "exif {exif} : {vu:?} ≠ {voulu:?}"
        );
    }
}

#[test]
fn test_une_photo_penchee_de_biais_redressee_au_miroir_garde_son_miroir_a_egalite() {
    let mut i = BoardImage::new("i", 0.0, 0.0, 200.0, 100.0);
    (i.original_width, i.original_height) = (100.0, 200.0);
    i.rotation = std::f64::consts::FRAC_PI_4;
    i.miroir = true;
    assert!(i.redresser(7, (200, 100)));
    assert_eq!((i.width, i.height), (100.0, 200.0));
    assert!(i.miroir, "à égalité d'angle, le nœud ne change pas de côté");
}

#[test]
fn test_une_mesure_ne_se_dit_que_d_une_photo_qui_a_une_boite() {
    let mut i = BoardImage::new("i", 0.0, 0.0, 0.0, 10.0);
    assert_eq!(i.longueur(Mesure::Hauteur), None, "sans largeur");
    (i.width, i.height) = (10.0, 0.0);
    assert_eq!(i.longueur(Mesure::Largeur), None, "sans hauteur");
    (i.width, i.height) = (10.0, 20.0);
    assert_eq!(i.longueur(Mesure::Taille), Some(20.0));
    // Un original démesuré : un pixel couvre zéro unité, ce qui ne se mesure pas.
    (i.original_width, i.original_height) = (f64::INFINITY, f64::INFINITY);
    assert_eq!(i.longueur(Mesure::Echelle), None);
}

#[test]
fn test_un_recadrage_par_le_haut_pose_la_source_et_la_boite_comme_par_la_gauche() {
    use glucose_core::resize::Handle;
    let haut = Recadrage::depuis_les_marges(0.0, 0.25, 0.0, 0.0);
    assert_eq!(
        haut.source_pour((10.0, 20.0, 200.0, 150.0)),
        (10.0, -30.0, 200.0, 200.0)
    );
    assert_eq!(
        Recadrage::ENTIER.boite_apres(haut, (10.0, 20.0, 200.0, 100.0)),
        (10.0, 45.0, 200.0, 75.0)
    );
    let tire =
        Recadrage::ENTIER.en_tirant_le_bord(Handle::Top, (0.0, 25.0), (0.0, 0.0, 200.0, 100.0));
    assert_eq!(tire.marges(), (0.0, 0.25, 0.0, 0.0));
}

#[test]
fn test_le_rapport_suit_la_hauteur_visible() {
    let moitie = Recadrage::depuis_les_marges(0.0, 0.5, 0.0, 0.0);
    assert_eq!(Recadrage::ENTIER.rapport(200.0, 100.0), 2.0);
    assert_eq!(moitie.rapport(200.0, 100.0), 4.0);
    let gauche = Recadrage::depuis_les_marges(0.5, 0.0, 0.0, 0.0);
    assert_eq!(gauche.rapport(200.0, 100.0), 1.0);
}

#[test]
fn test_les_selecteurs_du_storyboard_tournent_et_se_nomment() {
    assert_eq!(PlaceDuNumero::Bande.nom(), "Dans la bande");
    assert_eq!(PlaceDuNumero::Coin.nom(), "Dans le coin");
    assert_eq!(PlaceDuNumero::Bande.suivante(), PlaceDuNumero::Coin);
    assert_eq!(PlaceDuNumero::Coin.suivante(), PlaceDuNumero::Bande);
    assert_eq!(Planche::Claire.nom(), "Claires");
    assert_eq!(Planche::Sombre.nom(), "Sombres");
    assert_eq!(Planche::Claire.suivante(), Planche::Sombre);
    assert_eq!(Planche::Sombre.suivante(), Planche::Claire);
    assert_eq!(Numerotation::Seule.nom(2), "1, 2, 3");
    assert_eq!(Numerotation::Sequence.nom(2), "3.1, 3.2");
    assert_eq!(Numerotation::Seule.suivante(), Numerotation::Sequence);
    assert_eq!(Numerotation::Sequence.suivante(), Numerotation::Seule);
}

#[test]
fn test_les_plans_tournent_du_vide_au_plus_gros_puis_au_vide() {
    let mut p = None;
    let mut vus = Vec::new();
    for _ in 0..8 {
        p = Plan::suivant(p);
        vus.push(p.expect("un plan"));
    }
    assert_eq!(vus, Plan::TOUS);
    assert_eq!(Plan::suivant(p), None);
    let noms: Vec<_> = Plan::TOUS.iter().map(|p| p.noms()).collect();
    assert_eq!(noms[0], ("Plan général", "PG"));
    assert_eq!(noms[7], ("Très gros plan", "TGP"));
    assert!(noms.iter().all(|(n, s)| !n.is_empty() && !s.is_empty()));
}

#[test]
fn test_les_formats_ont_leur_rapport_et_la_grille_sa_hauteur() {
    let attendu = [16.0 / 9.0, 4.0 / 3.0, 2.35, 1.0, 9.0 / 16.0];
    for (f, a) in Format::TOUS.into_iter().zip(attendu) {
        assert!((f.rapport() - a).abs() < 1e-12, "{f:?}");
    }
    let g = Grille {
        format: Format::Classique,
        largeur: 400.0,
        colonnes: 2,
        ecart: 10.0,
    };
    assert!((g.hauteur() - 300.0).abs() < 1e-9);
}

#[test]
fn test_une_case_dit_son_texte_et_si_elle_porte_quelque_chose() {
    let mut c = StoryboardPanel::new("c", "s", 0, (0.0, 0.0), (10.0, 10.0));
    assert!(!c.porte_quelque_chose());
    assert_eq!(c.texte(3), "");
    c.ecrire(1, "dit");
    assert_eq!(c.texte(1), "dit");
    assert!(c.porte_quelque_chose());
    c.ecrire(1, "   ");
    assert!(!c.porte_quelque_chose(), "des blancs ne sont rien");
}
