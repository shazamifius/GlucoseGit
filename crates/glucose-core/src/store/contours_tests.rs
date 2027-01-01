//! CONTOUR-1 : ce qu'un choix change, ce qu'un `Ctrl+Z` rend, ce qui part dans le fichier et dans une copie.

use super::super::importer::Reponses;
use super::super::journal::reserve::tests::champ;
use super::super::lot::Provenance;
use super::*;
use crate::persist::{decode_document_v, encode_document_au_plus_petit as octets};
use crate::types::{Reserve, Tour};

const T: &str = "main";

/// Deux textes et une membrane, tous choisis.
fn trois() -> Store {
    let mut s = Store::new("u");
    s.add_annotation(T, Annotation::text("a", 0.0, 0.0, "un"));
    s.add_annotation(T, Annotation::text("b", 900.0, 0.0, "deux"));
    s.add_annotation(T, Annotation::membrane("m", 0.0, 900.0, 300.0, 200.0));
    s.set_selected_annotation_ids(vec!["a".into(), "b".into(), "m".into()]);
    s
}

fn tour(s: &Store, id: &str) -> Tour {
    s.project.annotation(T, id).expect("le nœud").tour()
}

#[test]
fn contour_709_un_choix_est_un_geste_et_se_defait() {
    let mut s = trois();
    let depart = s.project.clone();
    let carre = Entourage::Contour(Contour::Carre);
    assert!(s.peut_entourer(carre) && !s.peut_entourer(Entourage::Libre));
    s.begin_live_edit();
    assert_eq!(
        s.entourer_la_selection(carre),
        2,
        "la membrane a sa forme à elle"
    );
    s.end_live_edit();
    assert_eq!(tour(&s, "a").contour, Contour::Carre);
    assert_eq!(tour(&s, "m"), Tour::default());
    assert!(!s.peut_entourer(carre), "ils l'ont déjà");
    assert!(s.undo());
    assert_eq!(s.project, depart);
}

/// **Nu, un texte n'a pas de halo à régler** ; éteint avant, il le reste pour le jour où il se rhabille.
#[test]
fn contour_709_un_texte_nu_n_offre_pas_de_halo() {
    let mut s = trois();
    s.entourer_la_selection(Entourage::Halo(false));
    s.entourer_la_selection(Entourage::Contour(Contour::Nu));
    assert!(!s.peut_entourer(Entourage::Halo(true)) && !s.peut_entourer(Entourage::Halo(false)));
    s.entourer_la_selection(Entourage::Contour(Contour::Rond));
    assert!(!tour(&s, "a").halo);
}

/// **Seul un document qui porte un choix passe au schéma 17** ; revenu à l'ordinaire, il redevient lisible par les versions d'avant.
#[test]
fn contour_709_le_schema_ne_monte_que_s_il_le_faut() {
    let mut s = trois();
    let (avant, _) = octets(&s.project);
    s.entourer_la_selection(Entourage::Contour(Contour::Pointille));
    assert_eq!((avant, octets(&s.project).0), (6, 17));
    s.entourer_la_selection(Entourage::Contour(Contour::Rond));
    assert_eq!(octets(&s.project).0, 17, "le rond qu'on a voulu s'écrit");
    s.entourer_la_selection(Entourage::Libre);
    assert_eq!(octets(&s.project).0, avant);
}

/// Récrire le texte, le déplacer, le colorer, le dupliquer : le contour suit.
#[test]
fn contour_709_rien_ne_le_retire_et_une_copie_l_emporte() {
    let mut s = trois();
    s.entourer_la_selection(Entourage::Contour(Contour::Carre));
    s.entourer_la_selection(Entourage::Halo(false));
    s.set_selected_annotation_ids(vec!["a".into()]);
    s.ecrire_le_texte(T, "a", "autre chose");
    s.move_selected(T, 40.0, 0.0);
    s.colorer_la_selection(Some("#f472b6"));
    let voulu = Tour {
        contour: Contour::Carre,
        halo: false,
        choisi: true,
    };
    assert_eq!(tour(&s, "a"), voulu);
    s.duplicate_selected(T);
    let b = s.active_board().expect("le tableau");
    let carres = b.annotations.iter().filter(|a| a.tour() == voulu).count();
    assert_eq!(carres, 3, "les deux, et la copie");
}

/// Le mot que porte le contour de ce texte, tel qu'il est écrit.
fn mot_ecrit(s: &Store, id: &str) -> String {
    let texte = s.project.annotation(T, id).expect("le nœud");
    let mut champs = texte.reserve().champs().iter();
    let contour = champs.find(|c| c.nom == "contour");
    let contour = contour.expect("son contour");
    String::from_utf8(contour.valeur.clone()).expect("un mot")
}

/// Un texte entouré d'une forme que cette version ne connaît pas : une version suivante l'a écrit.
fn d_une_version_suivante() -> Store {
    let mut s = trois();
    s.update_annotation(T, "a", |a| {
        *a.reserve_mut() = Reserve::de(vec![champ("contour", 0, "une-forme-de-demain")]);
    });
    s.set_selected_annotation_ids(vec!["a".into()]);
    s
}

const DEMAIN: &str = "une-forme-de-demain";

/// **Une forme inconnue se dessine ronde et garde son mot**, quoi qu'on fasse au texte : c'est ce qui permettra d'en ajouter sans
/// refermer un seul canevas.
#[test]
fn contour_708_une_forme_inconnue_garde_son_mot() {
    type Geste = (&'static str, fn(&mut Store));
    let gestes: [Geste; 5] = [
        ("récrit", |s| s.ecrire_le_texte(T, "a", "autre chose")),
        ("déplacé", |s| s.move_selected(T, 40.0, 0.0)),
        ("coloré", |s| _ = s.colorer_la_selection(Some("#f472b6"))),
        ("sans halo", |s| {
            _ = s.entourer_la_selection(Entourage::Halo(false))
        }),
        ("récrit, puis annulé", |s| {
            s.ecrire_le_texte(T, "a", "autre chose");
            assert!(s.undo());
        }),
    ];
    for (quoi, geste) in gestes {
        let mut s = d_une_version_suivante();
        geste(&mut s);
        assert_eq!(mot_ecrit(&s, "a"), DEMAIN, "{quoi}");
        let t = tour(&s, "a");
        assert_eq!((t.contour, t.choisi), (Contour::Rond, true), "{quoi}");
    }
}

/// Le remplacer se défait : le mot revient.
#[test]
fn contour_708_une_forme_inconnue_remplacee_revient() {
    let mut s = d_une_version_suivante();
    s.begin_live_edit();
    s.entourer_la_selection(Entourage::Contour(Contour::Carre));
    s.end_live_edit();
    assert_eq!(mot_ecrit(&s, "a"), "carre");
    assert!(s.undo());
    assert_eq!(mot_ecrit(&s, "a"), DEMAIN);
}

/// Dupliquée, copiée vers un autre document, écrite sur le disque et relue : le mot suit, et rien ne se refuse.
#[test]
fn contour_708_une_forme_inconnue_traverse_les_copies_et_le_disque() {
    let mut s = d_une_version_suivante();
    let (version, ecrit) = octets(&s.project);
    let relu = decode_document_v(&ecrit, version).expect("il se rouvre");
    assert_eq!(relu, s.project);
    let lot = s.extraire_la_selection(T).expect("un lot");
    s.duplicate_selected(T);
    let copie = s.selected_annotation_ids.first().expect("la copie").clone();
    assert_ne!(copie, "a");
    assert_eq!(mot_ecrit(&s, &copie), DEMAIN);
    let mut ailleurs = Store::new("ailleurs");
    let poses = ailleurs.coller_un_lot(
        T,
        lot,
        (0.0, 0.0),
        Provenance::Ailleurs,
        &Reponses::default(),
    );
    let poses = poses.expect("rien ne s'y oppose");
    assert_eq!(mot_ecrit(&ailleurs, &poses[0]), DEMAIN);
}
