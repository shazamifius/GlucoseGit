use super::Place;
use crate::geometry::Rect;
use crate::store::zones::ECART;
use crate::store::Store;
use crate::types::{Annotation, BoardImage};

/// Un tableau neuf : ces nœuds, puis deux images carrées de 200, posées en pile là où le
/// rangement les mettra — elles ne doivent pas se gêner elles-mêmes.
fn un_tableau(noeuds: Vec<Annotation>, membrane: Option<&str>) -> (Store, String) {
    let mut store = Store::new("ordonner");
    let board = store.project.active_board_id.clone();
    for n in noeuds {
        store.add_annotation(&board, n);
    }
    for id in ["a", "b"] {
        let mut img = BoardImage::new(id, 150.0, 150.0, 200.0, 200.0);
        img.membrane_id = membrane.map(str::to_string);
        store.add_image(&board, img);
    }
    store.journal.clear();
    (store, board)
}

/// Les deux images côte à côte, le coin du bloc en (0, 0).
fn en_ligne() -> Vec<Place> {
    vec![
        ("a".into(), 100.0, 100.0, 200.0, 200.0),
        ("b".into(), 310.0, 100.0, 200.0, 200.0),
    ]
}

fn boite(s: &Store, board: &str, id: &str) -> Rect {
    s.boite_d_un_noeud(board, id).expect("le nœud")
}

/// **Le bloc rangé ne recouvre plus un texte** : il glisse, d'un seul bloc (l'écart entre les
/// images reste), et `Ctrl+Z` le rend d'un coup.
#[test]
fn le_rangement_glisse_hors_d_un_texte() {
    let t = Annotation::text("t", 150.0, 50.0, "un texte au milieu");
    let (mut s, b) = un_tableau(vec![t], None);
    s.poser_le_rangement(&b, &en_ligne(), true);
    let (ra, rb, rt) = (boite(&s, &b, "a"), boite(&s, &b, "b"), boite(&s, &b, "t"));
    assert!(
        !ra.overlaps(rt) && !rb.overlaps(rt),
        "{ra:?} {rb:?} sur {rt:?}"
    );
    assert_eq!(
        (rb.left - ra.left, rb.top - ra.top),
        (210.0, 0.0),
        "un seul bloc"
    );
    assert_eq!(s.image(&b, "a").and_then(|i| i.membrane_id.clone()), None);
    assert!(s.undo());
    assert_eq!(boite(&s, &b, "b").left, 50.0, "défait d'un coup");
    assert!(!s.undo(), "une seule entrée");
}

/// **Libre, la place du rangement reste la sienne** ; les zones d'un gabarit ne cherchent pas.
#[test]
fn libre_ou_dans_ses_zones_il_reste_ou_on_le_pose() {
    for chercher in [true, false] {
        let (mut s, b) = un_tableau(vec![], None);
        s.poser_le_rangement(&b, &en_ligne(), chercher);
        assert_eq!(boite(&s, &b, "a"), Rect::new(0.0, 0.0, 200.0, 200.0));
    }
    let t = Annotation::text("t", 150.0, 50.0, "un texte au milieu");
    let (mut s, b) = un_tableau(vec![t], None);
    s.poser_le_rangement(&b, &en_ligne(), false);
    assert_eq!(
        boite(&s, &b, "a"),
        Rect::new(0.0, 0.0, 200.0, 200.0),
        "une zone est déjà sa place"
    );
}

/// **Des images d'une membrane y restent, et elle grandit pour elles** — rangées hors d'elle, elles
/// y reviennent pas : elles restent siennes, et son cadre les contient.
#[test]
fn ses_images_restent_dans_leur_membrane_qui_grandit() {
    let m = Annotation::membrane("m", -50.0, -50.0, 150.0, 150.0);
    let (mut s, b) = un_tableau(vec![m], Some("m"));
    s.poser_le_rangement(&b, &en_ligne(), true);
    let cadre = boite(&s, &b, "m");
    for id in ["a", "b"] {
        assert_eq!(
            s.image(&b, id)
                .and_then(|i| i.membrane_id.clone())
                .as_deref(),
            Some("m")
        );
        assert!(
            cadre.contains_rect(boite(&s, &b, id)),
            "{id} dans {cadre:?}"
        );
    }
    assert!(s.undo());
    assert_eq!(
        boite(&s, &b, "m"),
        Rect::new(-50.0, -50.0, 150.0, 150.0),
        "un seul geste"
    );
    assert_eq!(boite(&s, &b, "b").left, 50.0, "les images avec elle");
}

/// **Des images sans membrane n'y tombent pas** en se rangeant : ranger n'est pas déposer.
#[test]
fn des_images_sans_membrane_n_y_tombent_pas() {
    let m = Annotation::membrane("m", -100.0, -100.0, 1000.0, 1000.0);
    let (mut s, b) = un_tableau(vec![m], None);
    // Posées dans son cadre, elles y sont tombées : les en sortir, elles restent posées là.
    for id in ["a", "b"] {
        s.update_image(&b, id, |i| i.membrane_id = None);
    }
    s.poser_le_rangement(&b, &en_ligne(), true);
    let cadre = boite(&s, &b, "m");
    for id in ["a", "b"] {
        assert_eq!(s.image(&b, id).and_then(|i| i.membrane_id.clone()), None);
        assert!(!cadre.overlaps(boite(&s, &b, id)), "{id} hors de {cadre:?}");
    }
}

/// Un texte de cette taille, posé par son coin haut gauche (un mur, pour forcer le bloc à glisser).
fn mur(id: &str, gauche: f64, haut: f64, largeur: f64, hauteur: f64) -> Annotation {
    let mut t = Annotation::text(id, gauche, haut, "mur");
    if let Annotation::Text { width, height, .. } = &mut t {
        (*width, *height) = (Some(largeur), Some(hauteur));
    }
    t
}

/// **Le bloc glisse dans chaque sens** : un mur haut le pousse de côté, un mur large le pousse
/// en hauteur, et le bloc, où qu'il soit, garde son écart et sa taille. Le jeu de départ n'est pas
/// à l'origine : la place trouvée se compte depuis le coin du bloc, pas depuis zéro.
#[test]
fn le_bloc_glisse_de_cote_comme_en_hauteur() {
    // (le mur, le décalage du bloc, où se posent les deux images : gauche et haut de « a »).
    let cas = [
        (
            mur("mur", -20.0, -5000.0, 460.0, 10000.0),
            (0.0, 0.0),
            (-460.0, 0.0),
        ),
        (
            mur("mur", -5000.0, -20.0, 10000.0, 240.0),
            (0.0, 0.0),
            (0.0, 250.0),
        ),
        (
            mur("mur", 480.0, 280.0, 460.0, 240.0),
            (500.0, 300.0),
            (500.0, 550.0),
        ),
    ];
    for (t, decal, (gauche, haut)) in cas {
        let (mut s, b) = un_tableau(vec![t], None);
        let places: Vec<Place> = en_ligne()
            .into_iter()
            .map(|(i, x, y, w, h)| (i, x + decal.0, y + decal.1, w, h))
            .collect();
        s.poser_le_rangement(&b, &places, true);
        let (ra, rb) = (boite(&s, &b, "a"), boite(&s, &b, "b"));
        assert_eq!((ra.left, ra.top), (gauche, haut), "{ra:?}");
        assert_eq!((rb.left - ra.left, rb.top - ra.top), (210.0, 0.0));
        assert_eq!((ra.width, ra.height), (200.0, 200.0));
        assert!(!ra.overlaps(boite(&s, &b, "mur")));
    }
}

/// **Une membrane qui grandit suit le bloc là où il glisse** : ses images y sont encore.
#[test]
fn la_membrane_grandit_pour_le_bloc_glisse() {
    let m = Annotation::membrane("m", -50.0, -50.0, 150.0, 150.0);
    let t = mur("mur", -20.0, -5000.0, 460.0, 10000.0);
    let (mut s, b) = un_tableau(vec![m, t], Some("m"));
    s.poser_le_rangement(&b, &en_ligne(), true);
    let cadre = boite(&s, &b, "m");
    for id in ["a", "b"] {
        let r = boite(&s, &b, id);
        assert!(cadre.contains_rect(r), "{id} {r:?} dans {cadre:?}");
    }
}

/// **La membrane grandit jusqu'au bloc glissé en hauteur**, et des images de membranes mêlées
/// tombent, rangées, dans celle qui couvre leur place.
#[test]
fn la_membrane_grandit_en_hauteur_et_les_membranes_melees_se_deposent() {
    let m = Annotation::membrane("m", -50.0, -50.0, 150.0, 150.0);
    let t = mur("mur", -5000.0, -20.0, 10000.0, 240.0);
    let (mut s, b) = un_tableau(vec![m, t], Some("m"));
    s.poser_le_rangement(&b, &en_ligne(), true);
    let marge = crate::membrane_space::MARGE_DE_MEMBRANE;
    assert_eq!(
        boite(&s, &b, "m"),
        Rect::new(-50.0, -50.0, 460.0 + marge, 500.0 + marge)
    );
    let m = Annotation::membrane("m", -50.0, -50.0, 800.0, 400.0);
    let (mut s, b) = un_tableau(vec![m], None);
    s.update_image(&b, "a", |i| i.membrane_id = Some("m".into()));
    s.update_image(&b, "b", |i| i.membrane_id = None);
    s.poser_le_rangement(&b, &en_ligne(), true);
    let membrane = |id: &str| s.image(&b, id).and_then(|i| i.membrane_id.clone());
    assert_eq!(membrane("a").as_deref(), Some("m"));
    assert_eq!(
        membrane("b").as_deref(),
        Some("m"),
        "déposée dans celle qui la couvre"
    );
}

/// **🐞 59 : « Ordonner » range des membranes** : chacune garde sa taille et son contenu la suit, un
/// seul `Ctrl+Z` remet tout.
#[test]
fn ordonner_range_des_membranes_avec_leur_contenu() {
    let mut s = Store::new("membranes");
    let b = s.project.active_board_id.clone();
    for m in [
        Annotation::membrane("m1", 0.0, 0.0, 200.0, 100.0),
        Annotation::membrane("m2", 500.0, 300.0, 200.0, 100.0),
        Annotation::membrane("m3", 50.0, 600.0, 100.0, 100.0),
    ] {
        s.add_annotation(&b, m);
    }
    s.add_annotation(&b, Annotation::text("t1", 20.0, 20.0, "dans m1"));
    s.add_annotation(&b, Annotation::text("t2", 520.0, 320.0, "dans m2"));
    s.journal.clear();
    s.selected_annotation_ids = vec!["m1".into(), "m2".into(), "m3".into()].into();
    let dedans = |s: &Store, t: &str, m: &str| {
        let (rt, rm) = (boite(s, &b, t), boite(s, &b, m));
        (rt.left - rm.left, rt.top - rm.top)
    };
    let avant = (dedans(&s, "t1", "m1"), dedans(&s, "t2", "m2"));
    let ids = s.membranes_a_ranger(&b);
    assert_eq!(ids.len(), 3);
    let taille = (boite(&s, &b, "m2").width, boite(&s, &b, "m2").height);
    assert_eq!(
        s.ranger_les_membranes(&b, &ids, 20.0, 2),
        2,
        "deux ont bougé"
    );
    let (m1, m2, m3) = (
        boite(&s, &b, "m1"),
        boite(&s, &b, "m2"),
        boite(&s, &b, "m3"),
    );
    assert!(
        !m1.overlaps(m2) && !m1.overlaps(m3) && !m2.overlaps(m3),
        "{m1:?} {m2:?} {m3:?}"
    );
    assert_eq!((m2.width, m2.height), taille, "la taille reste");
    assert_eq!(
        avant,
        (dedans(&s, "t1", "m1"), dedans(&s, "t2", "m2")),
        "le contenu a suivi"
    );
    assert!(s.undo());
    assert_eq!(boite(&s, &b, "m2").left, 500.0);
    assert_eq!(boite(&s, &b, "t2").left, 520.0, "le contenu revient aussi");
    assert!(!s.undo(), "une seule entrée");
}

/// Une membrane qu'une autre membrane choisie emporte déjà ne se range pas à part.
#[test]
fn ordonner_ne_range_pas_a_part_une_membrane_emportee() {
    let mut s = Store::new("imbriquees");
    let b = s.project.active_board_id.clone();
    s.add_annotation(&b, Annotation::membrane("grande", 0.0, 0.0, 400.0, 300.0));
    s.add_annotation(&b, Annotation::membrane("petite", 20.0, 20.0, 100.0, 100.0));
    s.selected_annotation_ids = vec!["grande".into(), "petite".into()].into();
    assert_eq!(s.membranes_a_ranger(&b), vec!["grande".to_string()]);
}

/// **🐞 59, la poussée** : un nœud non choisi que le bloc rangé recouvre descend sous lui, et ce
/// qu'il recouvre à son tour descend aussi ; un seul `Ctrl+Z` remet tout.
#[test]
fn ordonner_pousse_ce_que_le_bloc_recouvre() {
    let mut s = Store::new("poussee");
    let b = s.project.active_board_id.clone();
    for m in [
        Annotation::membrane("m1", 0.0, 0.0, 200.0, 100.0),
        Annotation::membrane("m2", 500.0, 300.0, 200.0, 100.0),
        Annotation::membrane("m3", 50.0, 900.0, 100.0, 100.0),
    ] {
        s.add_annotation(&b, m);
    }
    s.add_annotation(&b, Annotation::text("gene", 30.0, 130.0, "sur la place"));
    s.add_annotation(&b, Annotation::text("bas", 30.0, 240.0, "juste dessous"));
    s.journal.clear();
    s.selected_annotation_ids = vec!["m1".into(), "m2".into(), "m3".into()].into();
    let (gene0, bas0) = (boite(&s, &b, "gene"), boite(&s, &b, "bas"));
    let ids = s.membranes_a_ranger(&b);
    s.ranger_les_membranes(&b, &ids, 20.0, 2);
    let (gene, bas) = (boite(&s, &b, "gene"), boite(&s, &b, "bas"));
    for m in ["m1", "m2", "m3"] {
        let r = boite(&s, &b, m);
        assert!(!r.overlaps(gene), "{m} {r:?} recouvre gene {gene:?}");
        assert!(!r.overlaps(bas), "{m} {r:?} recouvre bas {bas:?}");
    }
    assert!(!gene.overlaps(bas), "la cascade : {gene:?} {bas:?}");
    assert!(gene.top > gene0.top, "gene est descendu");
    assert_eq!(gene.left, gene0.left, "descendu tout droit");
    assert!(s.undo());
    assert_eq!(boite(&s, &b, "gene"), gene0);
    assert_eq!(boite(&s, &b, "bas"), bas0);
    assert!(!s.undo(), "une seule entrée");
}

/// **🐞 59, la poussée prend une membrane entière** : une membrane non choisie que le bloc
/// recouvre descend avec ce qu'elle contient, d'un même pas — le contenu reste dans sa membrane.
#[test]
fn ordonner_pousse_une_membrane_non_choisie_avec_son_contenu() {
    let mut s = Store::new("poussee-membrane");
    let b = s.project.active_board_id.clone();
    for m in [
        Annotation::membrane("m1", 0.0, 0.0, 200.0, 100.0),
        Annotation::membrane("m2", 500.0, 300.0, 200.0, 100.0),
        Annotation::membrane("m3", 50.0, 900.0, 100.0, 100.0),
        Annotation::membrane("autre", 30.0, 130.0, 150.0, 90.0),
    ] {
        s.add_annotation(&b, m);
    }
    s.add_annotation(&b, Annotation::text("dedans", 45.0, 160.0, "dans autre"));
    s.journal.clear();
    s.selected_annotation_ids = vec!["m1".into(), "m2".into(), "m3".into()].into();
    let (autre0, dedans0) = (boite(&s, &b, "autre"), boite(&s, &b, "dedans"));
    let ids = s.membranes_a_ranger(&b);
    assert!(
        !ids.contains(&"autre".to_string()),
        "elle n'est pas choisie"
    );
    s.ranger_les_membranes(&b, &ids, 20.0, 2);
    let (autre, dedans) = (boite(&s, &b, "autre"), boite(&s, &b, "dedans"));
    for m in ["m1", "m2", "m3"] {
        assert!(
            !boite(&s, &b, m).overlaps(autre),
            "{m} recouvre encore autre"
        );
    }
    let (da, dd) = (autre.top - autre0.top, dedans.top - dedans0.top);
    assert!(da > 0.0, "autre est descendue");
    assert_eq!(da, dd, "son contenu l'a suivie d'un même pas");
    assert_eq!(dedans.left - autre.left, dedans0.left - autre0.left);
    assert!(s.undo());
    assert_eq!(boite(&s, &b, "autre"), autre0);
    assert_eq!(boite(&s, &b, "dedans"), dedans0);
}

/// **🐞 59, une seule loi de poussée** : « Ordonner » pousse par celle de tout ce qui grandit
/// (`pousser_les_voisins`) — une photo que le bloc recouvre descend tout droit sous lui, une photo
/// verrouillée ne bouge jamais et ne pousse rien (🐞 78), ce qui est hors de sa largeur ne bouge pas.
#[test]
fn ordonner_pousse_par_la_loi_commune() {
    let mut s = Store::new("poussee-loi");
    let b = s.project.active_board_id.clone();
    for m in [
        Annotation::membrane("m1", 0.0, 0.0, 200.0, 100.0),
        Annotation::membrane("m2", 500.0, 300.0, 200.0, 100.0),
        Annotation::membrane("m3", 50.0, 900.0, 100.0, 100.0),
    ] {
        s.add_annotation(&b, m);
    }
    s.add_annotation(
        &b,
        Annotation::text("loin", 1000.0, 150.0, "hors de sa largeur"),
    );
    s.add_annotation(&b, Annotation::text("sous", 300.0, 260.0, "sous le mur"));
    s.add_image(&b, BoardImage::new("libre", 60.0, 160.0, 60.0, 40.0));
    let mut fixe = BoardImage::new("fixe", 300.0, 150.0, 60.0, 40.0);
    fixe.locked = true;
    s.add_image(&b, fixe);
    s.journal.clear();
    s.selected_annotation_ids = vec!["m1".into(), "m2".into(), "m3".into()].into();
    let avant = ["libre", "fixe", "loin", "sous"].map(|id| boite(&s, &b, id));
    let ids = s.membranes_a_ranger(&b);
    s.ranger_les_membranes(&b, &ids, 20.0, 2);
    let [libre, fixe, loin, sous] = ["libre", "fixe", "loin", "sous"].map(|id| boite(&s, &b, id));
    for m in ["m1", "m2", "m3"] {
        let r = boite(&s, &b, m);
        assert!(!r.overlaps(libre), "{m} {r:?} recouvre la photo {libre:?}");
    }
    let bas_du_bloc = boite(&s, &b, "m3").bottom();
    assert_eq!(
        libre.top,
        bas_du_bloc + ECART,
        "la photo, à l'écart sous le bloc"
    );
    assert_eq!(libre.left, avant[0].left, "tout droit");
    assert_eq!(fixe, avant[1], "la photo verrouillée n'a pas bougé");
    assert_eq!(loin, avant[2], "hors de sa largeur, rien ne bouge");
    assert_eq!(
        sous, avant[3],
        "hors d'atteinte du bloc, et le mur ne pousse pas"
    );
    assert!(s.undo());
    assert_eq!(boite(&s, &b, "libre"), avant[0]);
}

/// **🐞 167 : « Ordonner » pousse une membrane par son encre** — sa boîte et la bande de son titre.
/// Une grande membrane titrée sous le bloc rangé descend jusqu'à ce que son titre, pas seulement son
/// trait, soit à l'écart commun sous le bloc.
#[test]
fn ordonner_167_pousse_une_membrane_titree_par_son_encre() {
    let mut s = Store::new("poussee-encre");
    let b = s.project.active_board_id.clone();
    for m in [
        Annotation::membrane("m1", 0.0, 0.0, 200.0, 100.0),
        Annotation::membrane("m2", 2000.0, 300.0, 200.0, 100.0),
        Annotation::membrane("m3", 2050.0, 900.0, 100.0, 100.0),
    ] {
        s.add_annotation(&b, m);
    }
    let mut titree = Annotation::membrane("titree", 0.0, 0.0, 1600.0, 900.0);
    if let Annotation::Membrane { text, .. } = &mut titree {
        *text = Some("Une grande membrane".to_string());
    }
    let elevation = 0.0 - titree.encre().top;
    titree.translate(0.0, 160.0 + elevation);
    s.add_annotation(&b, titree);
    s.journal.clear();
    s.selected_annotation_ids = vec!["m1".into(), "m2".into(), "m3".into()].into();
    let ids = s.membranes_a_ranger(&b);
    s.ranger_les_membranes(&b, &ids, 20.0, 2);
    let encre = |id: &str| {
        s.project
            .annotation(&b, id)
            .map(Annotation::encre)
            .expect(id)
    };
    let bas_du_bloc = ["m1", "m2", "m3"]
        .map(|m| encre(m).bottom())
        .into_iter()
        .fold(f64::MIN, f64::max);
    assert!(
        elevation > ECART,
        "un titre plus haut que l'écart : le cas n'est pas exercé"
    );
    assert_eq!(
        encre("titree").top,
        bas_du_bloc + ECART,
        "le titre, à l'écart sous le bloc"
    );
}
