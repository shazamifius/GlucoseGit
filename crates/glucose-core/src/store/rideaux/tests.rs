//! RIDEAU-1 — les rideaux d'une membrane (fiche 277).

use super::*;
use crate::types::Annotation;

fn moi() -> CurtainOwner {
    CurtainOwner {
        id: "lina".into(),
        name: "Lina".into(),
        color: "#ff0d4b".into(),
    }
}

/// Un tableau, une membrane « m » dedans.
fn avec_une_membrane() -> (Store, String) {
    let mut store = Store::new("P");
    let tableau = store.project.active_board_id.clone();
    store.add_annotation(&tableau, Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0));
    (store, tableau)
}

fn existe(store: &Store, tableau: &str) -> bool {
    store.project.boards.iter().any(|b| b.id == tableau)
}

fn onglets(store: &Store) -> Vec<String> {
    store.onglets().map(|(id, _, _)| id.to_string()).collect()
}

/// **Créer un rideau** : un tableau neuf, qui n'est pas un onglet, que la membrane porte et qui
/// dit sa membrane ; à Lina, privé ; un `Ctrl+Z` retire tout, `Ctrl+Maj+Z` rend tout.
#[test]
fn rideau_1_creer_un_rideau_hors_des_onglets_et_annulable() {
    let (mut store, tableau) = avec_une_membrane();
    let rideau = store
        .creer_un_rideau("m", moi(), 7)
        .expect("la membrane existe");
    assert!(existe(&store, &rideau), "son tableau existe");
    assert_eq!(onglets(&store), vec![tableau.clone()], "pas un onglet");
    let porte: Vec<_> = store
        .rideaux_de("m")
        .iter()
        .map(|c| c.board_id.clone())
        .collect();
    assert_eq!(porte, vec![Some(rideau.clone())]);
    assert_eq!(store.rideaux_de("m")[0].owner_name, "Lina");
    assert_eq!(
        store.membrane_du_rideau(&rideau),
        Some((tableau.as_str(), "m"))
    );

    assert!(store.undo());
    assert!(!existe(&store, &rideau), "défait : son tableau part");
    assert!(
        store.rideaux_de("m").is_empty(),
        "défait : la membrane ne le porte plus"
    );
    assert!(store.redo());
    assert!(existe(&store, &rideau), "refait");
    assert_eq!(store.rideaux_de("m").len(), 1);
    assert!(store.creer_un_rideau("absente", moi(), 8).is_err());
}

/// **Il vit tant que sa membrane vit** (BOARDS-1) : la retirer emporte son tableau dans le même
/// geste, et un seul `Ctrl+Z` les rend tous les deux ; une autre membrane retirée ne le touche pas.
#[test]
fn rideau_1_la_membrane_retiree_emporte_ses_rideaux() {
    let (mut store, tableau) = avec_une_membrane();
    let rideau = store
        .creer_un_rideau("m", moi(), 7)
        .expect("la membrane existe");
    let autre = Annotation::membrane("m2", 600.0, 0.0, 200.0, 200.0);
    store.add_annotation(&tableau, autre);
    store.remove_annotations(&tableau, &["m2"]);
    assert!(
        existe(&store, &rideau),
        "une autre membrane retirée ne l'emporte pas"
    );
    store.remove_annotations(&tableau, &["m"]);
    assert!(!existe(&store, &rideau), "parti avec sa membrane");
    assert!(store.undo());
    assert!(existe(&store, &rideau), "rendu par le même Ctrl+Z");
    assert_eq!(
        store.membrane_du_rideau(&rideau),
        Some((tableau.as_str(), "m"))
    );
    assert_eq!(onglets(&store), vec![tableau], "toujours pas un onglet");
}

/// **Il s'enregistre** : le document relu porte le rideau, son tableau, et le lien des deux.
#[test]
fn rideau_1_le_rideau_se_relit() {
    let (mut store, _) = avec_une_membrane();
    let rideau = store
        .creer_un_rideau("m", moi(), 7)
        .expect("la membrane existe");
    let (schema, octets) = crate::persist::encode_document_au_plus_petit(&store.project);
    let relu = crate::persist::decode_document_v(&octets, schema).expect("se relit");
    let mut lu = Store::new("Q");
    lu.load_project(relu);
    assert_eq!(lu.rideaux_de("m").len(), 1);
    assert!(lu.membrane_du_rideau(&rideau).is_some());
    assert!(!onglets(&lu).contains(&rideau));
}

/// **Une membrane collée n'emporte pas ses rideaux** : leur tableau reste sous la membrane
/// d'origine, jamais sous deux (comme un dossier, qu'un lot n'apporte pas).
#[test]
fn rideau_1_une_membrane_collee_n_emporte_pas_ses_rideaux() {
    let (mut store, tableau) = avec_une_membrane();
    store
        .creer_un_rideau("m", moi(), 7)
        .expect("la membrane existe");
    store.select_annotation("m".to_string(), false);
    let lot = store
        .extraire_la_selection(&tableau)
        .expect("la membrane part dans le lot");
    let poses = store.coller_un_lot(
        &tableau,
        lot,
        (900.0, 900.0),
        super::super::lot::Provenance::CeDocument,
        &Default::default(),
    );
    let poses = poses.expect("rien à demander");
    let copie = (poses.iter())
        .find(|id| {
            store.project.boards.iter().any(|b| {
                b.annotation(id)
                    .is_some_and(|a| matches!(a, Annotation::Membrane { .. }))
            })
        })
        .expect("la copie de la membrane est posée");
    assert!(
        store.rideaux_de(copie).is_empty(),
        "la copie n'a pas de rideau"
    );
    assert_eq!(store.rideaux_de("m").len(), 1, "l'original garde le sien");
}

/// **Un rideau s'ouvre de sa membrane comme un dossier de son tableau** (RIDEAU-2) : dedans, le
/// fil dit « P › rideau de Lina · Idées », l'onglet allumé est celui de sa membrane, et le « où »
/// d'un agent le dit aussi ; remonter d'un cran ramène au tableau de la membrane.
#[test]
fn rideau_2_le_fil_d_ariane_suit_le_rideau() {
    let (mut store, tableau) = avec_une_membrane();
    if let Some(Annotation::Membrane { text, .. }) = store
        .project
        .boards
        .iter_mut()
        .find(|b| b.id == tableau)
        .and_then(|b| b.annotations.iter_mut().find(|a| a.id() == "m"))
    {
        *text = Some("Idées".into());
    }
    let rideau = store.creer_un_rideau("m", moi(), 7).expect("la membrane");
    store.set_active_board_id(&rideau);
    assert_eq!(store.folder_path(), ["P", "rideau de Lina · Idées"]);
    assert_eq!(store.racine_de(&rideau), tableau, "l'onglet de sa membrane");
    let allume: Vec<_> = store.onglets().filter(|o| o.2).map(|o| o.0).collect();
    assert_eq!(allume, [tableau.as_str()]);
    let onglet = store.board(&tableau).expect("le tableau").name.clone();
    assert_eq!(
        store.chemin_du_tableau(&rideau),
        [onglet.as_str(), "rideau de Lina · Idées"]
    );
    assert!(store.exit_to_depth(0));
    assert_eq!(store.active_board_id(), tableau);
    assert_eq!(store.folder_path(), ["P"]);
}

/// **Un `Ctrl+Z` dans un rideau tout juste créé ramène au tableau de sa membrane**, pas au premier
/// du document (RIDEAU-2).
#[test]
fn rideau_2_annuler_dans_le_rideau_ramene_a_sa_membrane() {
    let mut store = Store::new("P");
    let autre = store.add_board("autre");
    store.add_annotation(&autre, Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0));
    let rideau = store.creer_un_rideau("m", moi(), 7).expect("la membrane");
    store.set_active_board_id(&rideau);
    assert!(store.undo());
    assert!(!existe(&store, &rideau), "le rideau est annulé");
    assert_eq!(store.active_board_id(), autre, "le tableau de sa membrane");
}

/// La part que dit la fiche des rideaux de « m » : ce que tirer le bord écrivait jusqu'à la 2.0.4-beta.32.
fn dite_par_la_fiche(store: &mut Store, part: f64) {
    let b = store.project.active_board_id.clone();
    store.update_annotation(&b, "m", |a| {
        if let Annotation::Membrane { curtains, .. } = a {
            for c in curtains.iter_mut() {
                c.collapsed_ratio = Some(part);
            }
        }
    });
}

/// **La largeur d'un document d'avant se montre telle qu'il la dit**, et un rideau neuf la reprend.
#[test]
fn rideau_part_celle_de_la_fiche_sert_de_depart() {
    let (mut store, b) = avec_une_membrane();
    store.creer_un_rideau("m", moi(), 1).unwrap();
    store.set_active_board_id(&b);
    dite_par_la_fiche(&mut store, 0.2);
    let (schema, octets) = crate::persist::encode_document_au_plus_petit(&store.project);
    let relu = crate::persist::decode_document_v(&octets, schema).expect("se relit");
    let mut lu = Store::new("Q");
    lu.load_project(relu);
    assert_eq!(lu.part_des_rideaux("m"), 0.2, "relancé : la part dite");
    lu.creer_un_rideau("m", moi(), 3).unwrap();
    assert!((lu.rideaux_de("m").iter()).all(|c| c.collapsed_ratio == Some(0.2)));
}

/// **Tirer le bord est une façon de regarder** : 1/10 au départ, bornée ; la fiche ne change pas, rien n'entre au journal, et
/// `Ctrl+Z` défait le geste d'avant. Sans rideau, ou la même part à l'écran, rien n'est retenu.
#[test]
fn rideau_part_tiree_ici_sans_toucher_au_document() {
    let (mut store, _) = avec_une_membrane();
    assert!(!store.regler_la_part_des_rideaux("m", 0.3), "sans rideau");
    store.creer_un_rideau("m", moi(), 1).unwrap();
    assert_eq!(store.part_des_rideaux("m"), 0.1);
    let a_l_ecran = f64::from(0.1_f32);
    assert!(
        !store.regler_la_part_des_rideaux("m", a_l_ecran),
        "un clic sur le bord, sans tirer"
    );
    assert!(!store.regler_la_part_des_rideaux("m", f64::NAN));
    assert!(store.largeurs_des_rideaux.is_empty(), "rien n'est retenu");
    store.journal.prendre_les_ecrits();
    let avant = store.project.clone();
    for (tiree, retenue) in [(0.3, 0.3), (0.9, 0.5), (0.0, 0.05)] {
        assert!(store.regler_la_part_des_rideaux("m", tiree));
        assert_eq!(store.part_des_rideaux("m"), retenue);
        assert!(!store.regler_la_part_des_rideaux("m", tiree), "la même");
    }
    assert!(store.project == avant, "le document n'a pas bougé");
    assert!(store.journal.prendre_les_ecrits().is_empty(), "aucun geste");
    assert!(store.undo());
    assert!(store.rideaux_de("m").is_empty(), "le rideau se défait");
}

/// **Une membrane effacée puis rendue retrouve sa largeur**, un autre instant du même document aussi ; un autre document n'en
/// hérite pas.
#[test]
fn rideau_part_revient_avec_sa_membrane() {
    let (mut store, b) = avec_une_membrane();
    store.creer_un_rideau("m", moi(), 1).unwrap();
    assert!(store.regler_la_part_des_rideaux("m", 0.3));
    store.set_active_board_id(&b);
    store.select_annotation("m".into(), false);
    store.delete_selected(&b);
    assert!(store.rideaux_de("m").is_empty(), "effacée");
    assert!(store.undo());
    assert_eq!(store.part_des_rideaux("m"), 0.3, "rendue");
    let projet = store.project.clone();
    store.revoir(projet.clone());
    assert_eq!(store.part_des_rideaux("m"), 0.3, "un autre instant");
    store.load_project(projet);
    assert_eq!(store.part_des_rideaux("m"), 0.1, "un autre document");
}

/// **🐞 82 — changer de nom ou de couleur met à jour ses rideaux** : tous, dans tous les
/// tableaux, ceux des autres intacts ; rien à changer, rien d'enregistré. `Ctrl+Z` défait le geste
/// d'avant, jamais le nom.
#[test]
fn rideau_82_changer_de_nom_et_de_couleur_met_ses_rideaux_a_jour() {
    let (mut store, _) = avec_une_membrane();
    store.creer_un_rideau("m", moi(), 1).unwrap();
    store.creer_un_rideau("m", moi(), 2).unwrap();
    let autre = CurtainOwner {
        id: "luc".into(),
        name: "Luc".into(),
        color: "#0000ff".into(),
    };
    store.creer_un_rideau("m", autre, 3).unwrap();
    let nouveau = CurtainOwner {
        id: "UWU".into(),
        name: "UWU".into(),
        color: "#00ff00".into(),
    };
    assert_eq!(store.changer_le_proprietaire("lina", &nouveau), 2);
    let lus: Vec<_> = store
        .rideaux_de("m")
        .iter()
        .map(|c| (c.owner_name.clone(), c.owner_color.clone()))
        .collect();
    assert_eq!(lus[0], ("UWU".into(), "#00ff00".into()));
    assert_eq!(lus[1], ("UWU".into(), "#00ff00".into()));
    assert_eq!(
        lus[2],
        ("Luc".into(), "#0000ff".into()),
        "celui de Luc reste"
    );
    assert_eq!(
        store.changer_le_proprietaire("lina", &nouveau),
        0,
        "plus personne sous l'ancien nom"
    );
    assert_eq!(
        store.changer_le_proprietaire("UWU", &nouveau),
        0,
        "rien ne change"
    );
    store.undo();
    let lus = store.rideaux_de("m");
    assert_eq!(
        lus.len(),
        2,
        "le geste d'avant se défait : le rideau de Luc"
    );
    assert!(
        lus.iter()
            .all(|c| c.owner_name == "UWU" && c.owner_color == "#00ff00"),
        "l'ancien nom ne revient pas"
    );
}

/// Les noms des rideaux de « m ».
fn signes(store: &Store) -> Vec<String> {
    let rideaux = store.rideaux_de("m");
    rideaux.iter().map(|c| c.owner_name.clone()).collect()
}

fn nommee(nom: &str) -> CurtainOwner {
    CurtainOwner {
        id: nom.into(),
        name: nom.into(),
        color: "#00ff00".into(),
    }
}

/// **Un rideau défait puis refait après un changement de nom porte le nom neuf**, ce qu'on pouvait
/// refaire reste, et le changement suivant le retrouve. Le disque, lui, reçoit chaque changement.
fn le_nom_neuf_partout(store: &mut Store) {
    store.creer_un_rideau("m", moi(), 1).unwrap();
    store.creer_un_rideau("m", moi(), 2).unwrap();
    assert!(store.undo());
    let profondeurs = (store.undo_depth(), store.redo_depth());
    store.ecrits_a_consigner();
    assert_eq!(store.changer_le_proprietaire("lina", &nommee("UWU")), 1);
    assert_eq!(store.ecrits_a_consigner().len(), 1, "le changement s'écrit");
    let apres = (store.undo_depth(), store.redo_depth());
    assert_eq!(apres, profondeurs, "la pile n'a pas bougé");
    assert!(store.redo(), "ce qu'on pouvait refaire reste");
    assert_eq!(signes(store), ["UWU", "UWU"]);
    assert!(store.undo() && store.undo());
    assert!(signes(store).is_empty());
    // Plus aucun rideau au document : seule la pile les garde.
    assert_eq!(store.changer_le_proprietaire("UWU", &nommee("Rose")), 0);
    assert!(store.redo() && store.redo());
    assert_eq!(signes(store), ["Rose", "Rose"]);
}

#[test]
fn rideau_82_un_ctrl_z_ne_rend_jamais_l_ancien_nom() {
    le_nom_neuf_partout(&mut avec_une_membrane().0);
}

#[test]
fn rideau_82_un_ctrl_z_ne_rend_jamais_l_ancien_nom_dans_un_canevas_partage() {
    let (mut store, _) = avec_une_membrane();
    assert!(store.partager_ce_canevas("al1ce"));
    le_nom_neuf_partout(&mut store);
}

/// Un onglet retiré, puis rendu par `Ctrl+Z` après un changement de nom : ses rideaux portent le nom neuf.
#[test]
fn rideau_82_un_onglet_rendu_porte_le_nom_neuf() {
    let (mut store, _) = avec_une_membrane();
    let autre = store.add_board("Autre");
    store.add_annotation(&autre, Annotation::membrane("n", 0.0, 0.0, 400.0, 300.0));
    store.creer_un_rideau("n", moi(), 1).unwrap();
    store.try_remove_board(&autre).expect("un onglet de trop");
    assert_eq!(store.changer_le_proprietaire("lina", &nommee("UWU")), 0);
    assert!(store.undo());
    assert_eq!(store.rideaux_de("n")[0].owner_name, "UWU");
}
