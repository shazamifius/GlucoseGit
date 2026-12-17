//! 🐞 170 : le même document, par les trois chemins, devient le même document courant.

use crate::persist::adopter::Memoire;
use crate::persist::disque::tests::{application, dossier};
use glucose_core::types::{Board, Project};

/// Le témoin tel qu'un fichier le porte : des textes plus bas que leur texte (48 pour deux cents).
fn temoin() -> Project {
    glucose_core::synth::witness().project
}

/// Le contenu des tableaux, sans leur vue : un fichier écrit la sienne à part.
fn contenu(boards: &[Board]) -> Vec<Board> {
    let vue = glucose_core::types::Viewport::default();
    boards
        .iter()
        .map(|b| Board {
            viewport: vue,
            ..b.clone()
        })
        .collect()
}

/// Ce que l'ajustement en fait, mesuré à part.
fn ajuste(app: &crate::app::GlucoseApp) -> Vec<Board> {
    let mut boards = temoin().boards;
    let (typo, math) = (&app.renderer.typography, &app.renderer.math);
    crate::interactions::resize::ajuster_les_cartes(&mut boards, typo, math);
    contenu(&boards)
}

/// **Ouvert, importé, rejoint ou neuf : les textes sont ajustés, au bit près.** Le canevas
/// rejoint (la base reçue de celui qui partage) passe par la porte du document neuf ; avant, il
/// gardait les hauteurs du fichier, et un texte débordait de sa membrane.
#[test]
fn bug_170_les_trois_chemins_ajustent_les_textes_au_bit_pres() {
    let d = dossier("adopter-170");
    let attendu = ajuste(&application(&d));
    assert_ne!(
        attendu,
        contenu(&temoin().boards),
        "l'épreuve serait aveugle : l'ajustement doit changer le témoin"
    );

    // Ouvert : écrit tel quel sur le disque, puis rouvert dans une autre application.
    let chemin = d.join("temoin.glucose");
    let mut ecrivain = application(&d);
    // Le fichier naît de ce qu'on lui donne au départ : le témoin, sans ajustement.
    ecrivain.disque.depart = Some(temoin());
    ecrivain.save_to(chemin.clone());
    drop(ecrivain);
    let mut ouvert = application(&d);
    let (dit, alerte) = ouvert.ouvrir_et_dire(chemin.clone());
    assert!(
        !alerte && ouvert.project_path.as_deref() == Some(chemin.as_path()),
        "le témoin se rouvre : {dit}"
    );

    let mut importe = application(&d);
    importe.adopter_un_import(temoin());

    let mut rejoint = application(&d);
    rejoint.adopter_ce_projet(temoin());

    for (chemin, app) in [
        ("ouvert", &ouvert),
        ("importé", &importe),
        ("rejoint", &rejoint),
    ] {
        assert!(
            contenu(&app.store.project.boards) == attendu,
            "{chemin} : les tableaux doivent être ceux du témoin ajusté"
        );
    }
}

/// La mémoire d'une histoire arrive au journal, et rien d'elle ne survit au document suivant.
#[test]
fn bug_170_la_memoire_d_une_histoire_suit_son_document() {
    let mut app = application(&dossier("adopter-170-memoire"));
    let memoire = Memoire {
        des_agents: ["pose-par-une-ia".to_string()].into(),
        ..Memoire::default()
    };
    app.adopter_le_projet(temoin(), memoire);
    assert!(app.store.journal.des_agents.contains("pose-par-une-ia"));
    app.adopter_le_projet(temoin(), Memoire::default());
    assert!(app.store.journal.des_agents.is_empty());
}
