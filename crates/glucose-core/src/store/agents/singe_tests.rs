//! Le singe sur `agents.rs` (fiche 230 § 4) : ce que dit un refus, le tableau qui existe, le
//! texte d'un nœud qui n'en a pas, la place d'un titre de membrane.

use super::*;
use crate::types::BoardImage;

#[test]
fn test_chaque_refus_se_dit_avec_son_nom() {
    let refus = [
        (Refus::TableauInconnu("t1".into()), "t1"),
        (Refus::NoeudInconnu("n1".into()), "n1"),
        (
            Refus::AutreSorte {
                id: "a1".into(),
                est: "photo",
            },
            "photo",
        ),
        (Refus::Domaine("pas de domaine".into()), "pas de domaine"),
        (Refus::Pris("p1".into()), "p1"),
        (
            Refus::PassageAbsent {
                noeud: "n2".into(),
                passage: "mot".into(),
            },
            "mot",
        ),
        (Refus::GesteEnCours, "geste"),
        (
            Refus::PasUneMembrane {
                id: "m1".into(),
                est: "texte",
            },
            "m1",
        ),
        (
            Refus::Emboitement {
                membrane: "m2".into(),
                dans: "d2".into(),
            },
            "d2",
        ),
        (Refus::RienAGrouper, "flèche"),
        (Refus::NomVide, "vide"),
        (Refus::PasUnDossier("d3".into()), "d3"),
        (Refus::DansSoiMeme("d4".into()), "d4"),
        (Refus::SurSoiMeme("s1".into()), "s1"),
        (Refus::Verrouillee("v1".into()), "v1"),
    ];
    for (r, mot) in refus {
        let dit = r.to_string();
        assert!(dit.contains(mot), "{r:?} dit « {dit} »");
    }
}

#[test]
fn test_le_tableau_existe_ou_le_refus_le_nomme() {
    let s = Store::new("singe");
    let b = s.project.active_board_id.clone();
    assert_eq!(s.tableau_existe(&b), Ok(()));
    assert_eq!(
        s.tableau_existe("rien"),
        Err(Refus::TableauInconnu("rien".into()))
    );
}

#[test]
fn test_ecrire_dans_une_photo_ou_dans_rien_se_refuse_en_disant_pourquoi() {
    let mut s = Store::new("singe");
    let b = s.project.active_board_id.clone();
    s.add_image(&b, BoardImage::new("photo", 0.0, 0.0, 10.0, 10.0));
    assert_eq!(
        s.ecrire_pour_un_agent(&b, "photo", "x", false),
        Err(Refus::AutreSorte {
            id: "photo".into(),
            est: "photo"
        })
    );
    assert_eq!(
        s.ecrire_pour_un_agent(&b, "rien", "x", false),
        Err(Refus::NoeudInconnu("rien".into()))
    );
}

#[test]
fn test_le_titre_d_une_membrane_prend_son_ecart_et_sa_marge() {
    assert_eq!(
        TITRE_DE_MEMBRANE,
        super::super::zones::ECART + super::super::zones::MARGE
    );
    const { assert!(TITRE_DE_MEMBRANE > ECART) };
}

/// Le texte d'une flèche posée sur une flèche déjà là passe par la porte qui écrit (ses ancres
/// suivent) : l'entrée d'annulation en garde la trace.
#[test]
fn test_une_fleche_reposee_garde_son_texte() {
    let mut s = Store::new("singe");
    let b = s.project.active_board_id.clone();
    s.add_annotation(&b, Annotation::arrow("f", 0.0, 0.0, 10.0, 10.0));
    let mut neuve = Annotation::arrow("f", 0.0, 0.0, 10.0, 10.0);
    if let Annotation::Arrow { text, .. } = &mut neuve {
        *text = Some("parce que".into());
    }
    assert_eq!(texte_porte(&neuve).as_deref(), Some("parce que"));
    assert_eq!(
        texte_porte(&Annotation::arrow("g", 0.0, 0.0, 1.0, 1.0)),
        None
    );
    assert_eq!(
        texte_porte(&Annotation::text("t", 0.0, 0.0, "dit")).as_deref(),
        Some("dit")
    );
    s.geste_d_agent(|s| s.poser_pour_un_agent(&b, neuve, None))
        .expect("posée");
    match s.project.annotation(&b, "f") {
        Some(Annotation::Arrow { text, .. }) => assert_eq!(text.as_deref(), Some("parce que")),
        _ => panic!("la flèche"),
    }
}
