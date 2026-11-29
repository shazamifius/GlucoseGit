//! Les épreuves de ce qu'une case dit pour la lecture (schéma 4, fiche 67) : un geste par
//! réglage, rien d'écrit quand rien ne change, la loi de la durée, et le champ retiré de
//! chaque case en même temps que son nom.

use super::super::{Grille, Plan, Storyboard};
use super::Texte;
use crate::store::Store;
use crate::types::{Champ, Numerotation, PlaceDuNumero, Planche, Reglage};

/// Un storyboard de huit cases, et l'identifiant de chacune dans l'ordre.
fn storyboard() -> (Store, String, Vec<String>) {
    let mut store = Store::new("Projet");
    let board = store.project.active_board_id.clone();
    store.poser_le_storyboard(&board, Grille::default(), (0.0, 0.0));
    let ids = store
        .cases(&board, &sb(&store, &board))
        .iter()
        .map(|c| c.id.clone())
        .collect();
    (store, board, ids)
}

/// Le storyboard du tableau — l'épreuve n'en pose qu'un.
fn sb(store: &Store, board: &str) -> String {
    store.storyboards(board)[0].id.clone()
}

/// **Un storyboard naît aux réglages de Storyboarder** : deux secondes par case, et ses trois
/// champs — Dialogue, Action, Notes.
#[test]
fn test_un_storyboard_nait_aux_reglages_de_naissance() {
    let (store, board, _) = storyboard();
    let s = store.storyboard(&board, &sb(&store, &board)).expect("posé");
    assert_eq!(s.duree_ms, 2000);
    assert_eq!(s.champs, ["Dialogue", "Action", "Notes"].map(Champ::nomme));
}

/// **La durée d'une case : la sienne, sinon celle du storyboard** — et régler celle du
/// storyboard change toutes les cases qui n'ont pas la leur, aucune autre.
#[test]
fn test_la_duree_d_une_case_est_la_sienne_sinon_celle_du_storyboard() {
    let (mut store, board, ids) = storyboard();
    store.regler_la_duree(&board, &ids[1], Some(750));
    store.regler_la_duree_du_storyboard((&board, &sb(&store, &board)), 4000);
    let s = store
        .storyboard(&board, &sb(&store, &board))
        .expect("posé")
        .clone();
    let cases = store.cases(&board, &sb(&store, &board));
    assert_eq!(
        s.duree(cases[0]),
        4000,
        "sans la sienne : celle du storyboard"
    );
    assert_eq!(s.duree(cases[1]), 750, "la sienne");

    store.regler_la_duree(&board, &ids[1], None);
    let cases = store.cases(&board, &sb(&store, &board));
    assert_eq!(s.duree(cases[1]), 4000, "rendue au storyboard");
}

/// **Une durée nulle ne montrerait pas la case** : elle vaut au moins une milliseconde, pour la
/// case comme pour le storyboard.
#[test]
fn test_une_duree_nulle_vaut_une_milliseconde() {
    let (mut store, board, ids) = storyboard();
    store.regler_la_duree(&board, &ids[0], Some(0));
    store.regler_la_duree_du_storyboard((&board, &sb(&store, &board)), 0);
    assert_eq!(
        store.cases(&board, &sb(&store, &board))[0].duree_ms,
        Some(1)
    );
    assert_eq!(
        store
            .storyboard(&board, &sb(&store, &board))
            .expect("posé")
            .duree_ms,
        1
    );
}

/// **Chaque réglage est un geste, et un réglage qui ne change rien n'en est pas un** : un
/// `Ctrl+Z` défait exactement le dernier.
#[test]
fn test_chaque_reglage_est_un_geste_et_rien_ne_s_ecrit_sans_changement() {
    let (mut store, board, ids) = storyboard();
    let depart = store.undo_depth();
    store.ecrire_dans_la_case(&board, &ids[2], Texte::Champ(1), "il court");
    store.choisir_le_plan(&board, &ids[2], Some(Plan::Gros));
    store.regler_la_duree(&board, &ids[2], Some(1200));
    store.nommer_le_champ((&board, &sb(&store, &board)), 0, "Réplique");
    assert_eq!(store.undo_depth(), depart + 4, "quatre gestes");

    store.ecrire_dans_la_case(&board, &ids[2], Texte::Champ(1), "il court");
    store.choisir_le_plan(&board, &ids[2], Some(Plan::Gros));
    store.regler_la_duree(&board, &ids[2], Some(1200));
    store.nommer_le_champ((&board, &sb(&store, &board)), 0, "Réplique");
    store.regler_la_duree_du_storyboard((&board, &sb(&store, &board)), 2000);
    assert_eq!(
        store.undo_depth(),
        depart + 4,
        "rien n'a changé : rien n'est écrit"
    );

    assert!(store.undo());
    assert_eq!(
        store
            .storyboard(&board, &sb(&store, &board))
            .expect("posé")
            .champs[0]
            .nom,
        "Dialogue"
    );
    assert_eq!(
        store.cases(&board, &sb(&store, &board))[2].duree_ms,
        Some(1200),
        "le reste tient"
    );
}

/// **Écrire un champ garde la forme unique** : les rangs d'avant comblés de vide, aucun vide
/// au bout — une case qu'on vide redevient égale à une case neuve.
#[test]
fn test_ecrire_un_champ_garde_la_forme_unique() {
    let (mut store, board, ids) = storyboard();
    store.ecrire_dans_la_case(&board, &ids[0], Texte::Champ(2), "pluie");
    assert_eq!(
        store.cases(&board, &sb(&store, &board))[0].textes,
        ["", "", "pluie"]
    );
    store.ecrire_dans_la_case(&board, &ids[0], Texte::Champ(2), "");
    assert!(store.cases(&board, &sb(&store, &board))[0]
        .textes
        .is_empty());
    assert!(!store.cases(&board, &sb(&store, &board))[0].porte_quelque_chose());
}

/// **Retirer un champ retire son texte de chaque case, en un geste** — et les textes des champs
/// d'après glissent avec leur nom. `Ctrl+Z` rend le nom et chaque texte.
#[test]
fn test_retirer_un_champ_retire_son_texte_de_chaque_case_en_un_geste() {
    let (mut store, board, ids) = storyboard();
    store.ecrire_dans_la_case(&board, &ids[0], Texte::Champ(0), "« Halte ! »");
    store.ecrire_dans_la_case(&board, &ids[0], Texte::Champ(1), "il s'arrête");
    store.ecrire_dans_la_case(&board, &ids[3], Texte::Champ(1), "elle tombe");
    store.ecrire_dans_la_case(&board, &ids[3], Texte::Champ(2), "nuit");
    let avant = store.project.clone();
    let depart = store.undo_depth();

    store.retirer_le_champ((&board, &sb(&store, &board)), 1);
    assert_eq!(store.undo_depth(), depart + 1, "un geste");
    assert_eq!(
        store
            .storyboard(&board, &sb(&store, &board))
            .expect("posé")
            .champs,
        ["Dialogue", "Notes"].map(Champ::nomme)
    );
    let cases = store.cases(&board, &sb(&store, &board));
    assert_eq!(cases[0].textes, ["« Halte ! »"], "le vide au bout s'en va");
    assert_eq!(cases[3].textes, ["", "nuit"], "les Notes suivent leur nom");

    assert!(store.undo());
    assert_eq!(store.project, avant, "le nom et chaque texte reviennent");
}

/// **Ajouter un champ** : au bout, vide dans chaque case — aucune case ne change.
#[test]
fn test_ajouter_un_champ_ne_change_aucune_case() {
    let (mut store, board, _) = storyboard();
    let cases = store
        .cases(&board, &sb(&store, &board))
        .into_iter()
        .cloned()
        .collect::<Vec<_>>();
    assert_eq!(
        store.ajouter_un_champ((&board, &sb(&store, &board)), "Son"),
        Some(3)
    );
    assert_eq!(
        store
            .storyboard(&board, &sb(&store, &board))
            .expect("posé")
            .champs[3]
            .nom,
        "Son"
    );
    let apres: Vec<_> = store
        .cases(&board, &sb(&store, &board))
        .into_iter()
        .cloned()
        .collect();
    assert_eq!(apres, cases);
}

/// **Une case qui porte un plan, une durée ou un texte ne se retire jamais d'un tracé** — comme
/// celle qui porte une description ou une image (STORYBOARD-2). À l'envers : avant le schéma 4,
/// seules la description et les images comptaient, et la case partait avec son plan.
#[test]
fn test_un_trace_garde_la_case_qui_porte_un_plan_ou_un_texte() {
    for regler in [
        |s: &mut Store, b: &str, id: &str| s.choisir_le_plan(b, id, Some(Plan::Moyen)),
        |s: &mut Store, b: &str, id: &str| s.regler_la_duree(b, id, Some(500)),
        |s: &mut Store, b: &str, id: &str| s.ecrire_dans_la_case(b, id, Texte::Champ(2), "x"),
    ] {
        let (mut store, board, ids) = storyboard();
        regler(&mut store, &board, &ids[5]);
        assert_eq!(
            store.cases_a_garder(&board, Some(&sb(&store, &board))),
            6,
            "jusqu'à la sixième"
        );
        let d = store.disposition_du_trace(
            (&board, Some(&sb(&store, &board))),
            Grille::default(),
            ((0.0, 0.0), (1.0, 1.0)),
        );
        assert_eq!(d.nombre, 6, "le tracé d'une case en garde six");
    }
}

/// **Ranger de nouveau la grille garde la durée et les champs du storyboard** : « Mettre à jour »
/// ne change que ce qui range les cases.
#[test]
fn test_ranger_garde_la_duree_et_les_champs() {
    let (mut store, board, _) = storyboard();
    store.regler_la_duree_du_storyboard((&board, &sb(&store, &board)), 900);
    store.nommer_le_champ((&board, &sb(&store, &board)), 2, "Son");
    let colonnes = Grille {
        colonnes: 2,
        ..Grille::default()
    };
    let cible = sb(&store, &board);
    let d = store.disposition_au_clic((&board, Some(&cible)), colonnes, (10.0, 10.0));
    store.disposer((&board, Some(&cible)), d);
    let s = store.storyboard(&board, &cible).expect("posé");
    assert_eq!(
        *s,
        Storyboard {
            id: cible.clone(),
            grille: colonnes,
            duree_ms: 900,
            champs: ["Dialogue", "Action", "Son"].map(Champ::nomme).to_vec(),
            planche: Planche::Claire,
            place_du_numero: PlaceDuNumero::Bande,
            numerotation: Numerotation::Seule,
        }
    );
}

/// **Le papier des planches** (fiche 205) : claires à la naissance, sombres d'un geste, que
/// `Ctrl+Z` rend.
#[test]
fn planche_205_le_papier_se_choisit_et_se_defait() {
    let (mut store, board, _) = storyboard();
    let cible = sb(&store, &board);
    let papier = |s: &Store| s.storyboard(&board, &cible).expect("posé").planche;
    assert_eq!(papier(&store), Planche::Claire, "claires à la naissance");
    store.regler_le_storyboard((&board, &cible), Reglage::Planche(Planche::Sombre));
    assert_eq!(papier(&store), Planche::Sombre);
    store.undo();
    assert_eq!(papier(&store), Planche::Claire, "Ctrl+Z rend le papier");
}

/// **Le numéro d'une case, une seule loi** (fiche 206) : « 3 » à la naissance ; en séquence, le
/// rang du storyboard puis celui de la case — « 2.3 » pour le second ; dans le coin d'un geste,
/// que `Ctrl+Z` rend à la bande.
#[test]
fn numero_206_le_numero_d_une_case_se_compte_et_se_place() {
    let (mut store, board, _) = storyboard();
    let premier = sb(&store, &board);
    let second = store
        .poser_le_storyboard(&board, Grille::default(), (0.0, 5_000.0))
        .expect("un second storyboard");
    let troisieme = store.cases(&board, &second)[2].clone();
    assert_eq!(store.numero_de_la_case(&board, &troisieme), "3");
    store.regler_le_storyboard(
        (&board, &second),
        Reglage::Numerotation(Numerotation::Sequence),
    );
    assert_eq!(store.numero_de_la_case(&board, &troisieme), "2.3");
    let du_premier = store.cases(&board, &premier)[0].clone();
    assert_eq!(
        store.numero_de_la_case(&board, &du_premier),
        "1",
        "chaque storyboard compte à sa façon"
    );
    let place = |s: &Store| s.storyboard(&board, &second).expect("posé").place_du_numero;
    assert_eq!(
        place(&store),
        PlaceDuNumero::Bande,
        "dans la bande à la naissance"
    );
    store.regler_le_storyboard((&board, &second), Reglage::Place(PlaceDuNumero::Coin));
    assert_eq!(place(&store), PlaceDuNumero::Coin);
    store.undo();
    assert_eq!(place(&store), PlaceDuNumero::Bande, "Ctrl+Z rend la bande");
}

/// **La bande compte une rangée par champ montré** (fiche 209) : la description seule à la
/// naissance ; chaque champ montré en ajoute une, dans l'ordre des champs, et le clic lit la
/// rangée sous la main.
#[test]
fn champs_209_la_bande_compte_une_rangee_par_champ_montre() {
    use crate::types::DESCRIPTION;
    let mut s = Storyboard::neuf("sb", Grille::default());
    assert_eq!(s.bande(), DESCRIPTION, "la bande de Tauri à la naissance");
    s.champs[2].sous_les_cases = true;
    s.champs[0].sous_les_cases = true;
    assert_eq!(s.bande(), 3.0 * DESCRIPTION);
    let textes: Vec<Texte> = s.textes_sous_les_cases().collect();
    assert_eq!(
        textes,
        [Texte::Description, Texte::Champ(0), Texte::Champ(2)],
        "dans l'ordre des champs, l'Action cachée sautée"
    );
    let sous = |dy: f64| s.texte_sous_le_cadre(dy);
    assert_eq!(sous(0.0), Some(Texte::Description));
    assert_eq!(sous(DESCRIPTION + 1.0), Some(Texte::Champ(0)));
    assert_eq!(
        sous(3.0 * DESCRIPTION),
        Some(Texte::Champ(2)),
        "le bas compris"
    );
    assert_eq!(sous(3.0 * DESCRIPTION + 1.0), None, "sous la bande");
    assert_eq!(sous(-1.0), None, "dans le cadre");
}

/// **Montrer un champ sous les cases les range, en un geste** (fiche 209) : la bande grandit
/// d'une rangée, la deuxième rangée de cases descend d'autant avec ses images, le cadrage du
/// contenu couvre la nouvelle bande ; `Ctrl+Z` rend tout.
#[test]
fn champs_209_montrer_un_champ_range_les_cases_en_un_geste() {
    use crate::types::{BoardImage, DESCRIPTION};
    let (mut store, board, ids) = storyboard();
    let sb = sb(&store, &board);
    let case = |s: &Store, i: usize| s.cases(&board, &sb)[i].clone();
    let (premiere, rangee_2) = (case(&store, 0), case(&store, 4));
    let centre = (
        rangee_2.x + rangee_2.width / 2.0,
        rangee_2.y + rangee_2.height / 2.0,
    );
    let mut photo = BoardImage::new("photo", centre.0, centre.1, 40.0, 40.0);
    (photo.original_width, photo.original_height) = (40.0, 40.0);
    store.add_image(&board, photo);
    let photo_y = |s: &Store| s.image(&board, "photo").expect("posée").y;
    let avant = (
        photo_y(&store),
        store.content_bounds(&board).expect("bornes"),
    );
    let depart = store.undo_depth();

    let montrer = Reglage::SousLesCases {
        champ: 1,
        montre: true,
    };
    store.regler_le_storyboard((&board, &sb), montrer);
    assert_eq!(store.undo_depth(), depart + 1, "un geste");
    assert!(store.storyboard(&board, &sb).expect("posé").champs[1].sous_les_cases);
    assert_eq!(case(&store, 0).y, premiere.y, "la première rangée reste");
    assert_eq!(case(&store, 4).id, ids[4]);
    assert_eq!(
        case(&store, 4).y,
        rangee_2.y + DESCRIPTION,
        "la deuxième descend"
    );
    assert_eq!(photo_y(&store), avant.0 + DESCRIPTION, "sa photo la suit");
    let bornes = store.content_bounds(&board).expect("bornes");
    assert_eq!(
        bornes.height,
        avant.1.height + 2.0 * DESCRIPTION,
        "deux rangées de cases, une rangée de bande de plus chacune"
    );

    store.undo();
    assert_eq!(case(&store, 4).y, rangee_2.y, "Ctrl+Z rend la place");
    assert_eq!(photo_y(&store), avant.0);
    assert!(!store.storyboard(&board, &sb).expect("posé").champs[1].sous_les_cases);
}

/// **Retirer un champ montré emporte sa rangée** (fiche 209) : les cases remontent, dans le même
/// geste que le champ et ses textes.
#[test]
fn champs_209_retirer_un_champ_montre_emporte_sa_rangee() {
    let (mut store, board, _) = storyboard();
    let sb = sb(&store, &board);
    let y = |s: &Store| s.cases(&board, &sb)[4].y;
    let depart_y = y(&store);
    let montrer = Reglage::SousLesCases {
        champ: 0,
        montre: true,
    };
    store.regler_le_storyboard((&board, &sb), montrer);
    let depart = store.undo_depth();
    store.retirer_le_champ((&board, &sb), 0);
    assert_eq!(store.undo_depth(), depart + 1, "un geste");
    assert_eq!(y(&store), depart_y, "les cases remontent");
    store.undo();
    assert_eq!(y(&store), depart_y + crate::types::DESCRIPTION);
}
