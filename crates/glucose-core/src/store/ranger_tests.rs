//! RANGER-1 : ranger des nœuds dans un dossier (fiche 134).

use super::Rangement;
use crate::store::agents::Refus;
use crate::store::Store;
use crate::types::{Annotation, Board, BoardImage, CanvasFolder, TextSelection};

/// Une flèche de `source` à `cible`.
fn fleche(id: &str, source: &str, cible: &str) -> Annotation {
    let mut a = Annotation::arrow(id, 0.0, 0.0, 1.0, 1.0);
    if let Annotation::Arrow {
        source_id,
        target_id,
        ..
    } = &mut a
    {
        *source_id = Some(source.into());
        *target_id = Some(cible.into());
    }
    a
}

/// Le dossier « archive », loin à gauche ; une note « n » et sa réponse « r » reliées par « f » ;
/// un texte « t » resté dehors, relié à la note par « g » (à un passage de la note) ; et sa flèche
/// « h » de la note vers l'archive. Rend le magasin, le tableau, celui du dossier.
fn scene() -> (Store, String, String) {
    let mut store = Store::new("ranger");
    let board = store.project.active_board_id.clone();
    let mut d = CanvasFolder::new("archive", "archive", "");
    d.x = -2000.0;
    store.create_folder(&board, d);
    let dest = store.active_board().expect("un tableau").folders[0]
        .child_board_id
        .clone();
    let mut g = fleche("g", "t", "n");
    if let Annotation::Arrow {
        target_text_sel, ..
    } = &mut g
    {
        *target_text_sel = Some(TextSelection::Legacy("un bogue".into()));
    }
    for a in [
        Annotation::text("n", 0.0, 0.0, "un bogue"),
        Annotation::text("r", 400.0, 30.0, "corrigé"),
        Annotation::text("t", 0.0, 600.0, "reste"),
        fleche("f", "n", "r"),
        g,
        fleche("h", "n", "archive"),
    ] {
        store.add_annotation(&board, a);
    }
    store.journal.clear();
    (store, board, dest)
}

fn tableau<'s>(store: &'s Store, id: &str) -> &'s Board {
    store
        .project
        .boards
        .iter()
        .find(|b| b.id == id)
        .expect("le tableau")
}

fn ids(b: &Board) -> Vec<&str> {
    let mut v: Vec<&str> = b.annotations.iter().map(Annotation::id).collect();
    v.extend(b.images.iter().map(|i| i.id.as_str()));
    v.extend(b.folders.iter().map(|f| f.id.as_str()));
    v.sort_unstable();
    v
}

fn noeud<'b>(b: &'b Board, id: &str) -> &'b Annotation {
    b.annotations
        .iter()
        .find(|a| a.id() == id)
        .expect("le nœud")
}

/// **La note et sa réponse partent, avec leur flèche** ; la flèche du texte resté dehors vise le
/// dossier ; sa flèche vers l'archive est arrivée. Un seul `Ctrl+Z` remet tout.
#[test]
fn test_ranger_1_la_note_et_sa_reponse_partent_et_ctrl_z_rend_tout() {
    let (mut store, board, dest) = scene();
    let avant = (
        tableau(&store, &board).clone(),
        tableau(&store, &dest).clone(),
    );
    let fait = store.ranger_dans_un_dossier(&board, "archive", &["n", "r"]);
    let attendu = Rangement {
        ouvre: dest.clone(),
        ranges: 3,
        vers_le_dossier: 1,
        arrivees: 1,
    };
    assert_eq!(fait, Ok(attendu));
    assert_eq!(ids(tableau(&store, &board)), ["archive", "g", "t"]);
    assert_eq!(ids(tableau(&store, &dest)), ["f", "n", "r"]);
    let (n, r) = (
        noeud(tableau(&store, &dest), "n"),
        noeud(tableau(&store, &dest), "r"),
    );
    assert_eq!(
        (r.x() - n.x(), r.y() - n.y()),
        (400.0, 30.0),
        "leur disposition"
    );
    match noeud(tableau(&store, &board), "g") {
        Annotation::Arrow {
            source_id,
            target_id,
            target_text_sel,
            ..
        } => {
            assert_eq!(source_id.as_deref(), Some("t"));
            assert_eq!(
                target_id.as_deref(),
                Some("archive"),
                "elle vise le dossier"
            );
            assert_eq!(
                *target_text_sel, None,
                "plus de passage : la note n'est plus là"
            );
        }
        _ => panic!("une flèche"),
    }
    assert!(store.undo(), "un seul geste");
    assert_eq!(
        (tableau(&store, &board), tableau(&store, &dest)),
        (&avant.0, &avant.1)
    );
    assert!(!store.undo(), "rien d'autre");
    assert!(store.redo());
    assert_eq!(ids(tableau(&store, &dest)), ["f", "n", "r"]);
}

/// **Ils arrivent là où un agent poserait le prochain nœud** de ce tableau : à droite de ce que le
/// dossier porte déjà — une seule loi de placement.
#[test]
fn test_ranger_1_ils_arrivent_a_droite_de_ce_que_le_dossier_porte() {
    let (mut store, board, dest) = scene();
    store.add_annotation(&dest, Annotation::text("deja", 100.0, 50.0, "déjà rangé"));
    let place = store.place_pour_un_agent(&dest, None).expect("une place");
    assert!(place.0 > 100.0, "à droite de ce qu'il porte : {place:?}");
    store
        .ranger_dans_un_dossier(&board, "archive", &["r"])
        .expect("rangé");
    let r = noeud(tableau(&store, &dest), "r");
    assert_eq!((r.x(), r.y()), place);
}

/// **Une membrane emporte ses membres**, et les leurs ; un membre dont la membrane reste dehors
/// arrive sans membrane.
#[test]
fn test_ranger_1_une_membrane_emporte_ses_membres() {
    let (mut store, board, dest) = scene();
    let mut dedans = Annotation::text("dedans", 50.0, 1050.0, "membre");
    dedans.set_membrane_id(Some("m".into()));
    let mut sous = Annotation::membrane("sous", 40.0, 1100.0, 200.0, 100.0);
    sous.set_membrane_id(Some("m".into()));
    let mut profond = Annotation::text("profond", 60.0, 1120.0, "membre d'un membre");
    profond.set_membrane_id(Some("sous".into()));
    let mut photo = BoardImage::new("photo", 300.0, 1100.0, 100.0, 80.0);
    photo.membrane_id = Some("m".into());
    let mut seul = Annotation::text("seul", 900.0, 1050.0, "membre d'une autre");
    seul.set_membrane_id(Some("autre".into()));
    let b = store
        .project
        .boards
        .iter_mut()
        .find(|b| b.id == board)
        .expect("le tableau");
    b.annotations
        .push(Annotation::membrane("m", 0.0, 1000.0, 600.0, 300.0));
    b.annotations.extend([dedans, sous, profond, seul]);
    b.images.push(photo);
    store
        .ranger_dans_un_dossier(&board, "archive", &["m", "seul"])
        .expect("rangé");
    let d = tableau(&store, &dest);
    assert_eq!(ids(d), ["dedans", "m", "photo", "profond", "seul", "sous"]);
    assert_eq!(noeud(d, "profond").membrane_id(), Some("sous"));
    assert_eq!(d.images[0].membrane_id.as_deref(), Some("m"));
    assert_eq!(
        noeud(d, "seul").membrane_id(),
        None,
        "sa membrane est restée dehors"
    );
}

/// **Une flèche nommée dont les deux bouts restent ne part pas** : elle pendrait dans le vide.
#[test]
fn test_ranger_1_une_fleche_dont_les_bouts_restent_ne_part_pas() {
    let (mut store, board, dest) = scene();
    let fait = store.ranger_dans_un_dossier(&board, "archive", &["g"]);
    assert_eq!(fait.map(|f| f.ranges), Ok(0));
    assert!(ids(tableau(&store, &board)).contains(&"g"));
    assert!(ids(tableau(&store, &dest)).is_empty());
}

/// **Un dossier rangé dans un dossier garde ce qu'il contient**.
#[test]
fn test_ranger_1_un_dossier_range_garde_son_contenu() {
    let (mut store, board, dest) = scene();
    let note = Annotation::text("dans-b2", 0.0, 0.0, "au fond");
    let mut b2 = CanvasFolder::new("b2", "b2", "");
    b2.x = 3000.0;
    store.create_folder_with_content(&board, b2, vec![note]);
    let ouvre = tableau(&store, &board).folders[1].child_board_id.clone();
    store
        .ranger_dans_un_dossier(&board, "archive", &["b2"])
        .expect("rangé");
    assert_eq!(ids(tableau(&store, &dest)), ["b2"]);
    assert_eq!(
        ids(tableau(&store, &ouvre)),
        ["dans-b2"],
        "son tableau vit encore"
    );
}

/// **Ce qui est refusé ne touche à rien** : un dossier inconnu, un nœud inconnu, un dossier en
/// lui-même.
#[test]
fn test_ranger_1_les_refus_ne_touchent_a_rien() {
    let (mut store, board, _) = scene();
    let refus = [
        (("n", vec!["r"]), Refus::PasUnDossier("n".into())),
        (
            ("archive", vec!["inconnu"]),
            Refus::NoeudInconnu("inconnu".into()),
        ),
        (
            ("archive", vec!["n", "archive"]),
            Refus::DansSoiMeme("archive".into()),
        ),
    ];
    for ((dossier, liste), attendu) in refus {
        assert_eq!(
            store.ranger_dans_un_dossier(&board, dossier, &liste),
            Err(attendu)
        );
    }
    assert!(!store.undo(), "aucun geste");
}

/// **La sélection perd ce qui part**, et garde le reste.
#[test]
fn test_ranger_1_la_selection_perd_ce_qui_part() {
    let (mut store, board, _) = scene();
    store.set_selected_annotation_ids(vec!["n".into(), "t".into()]);
    store
        .ranger_dans_un_dossier(&board, "archive", &["n"])
        .expect("rangé");
    let choisis: Vec<&String> = store.selected_annotation_ids.iter().collect();
    assert_eq!(choisis, [&"t".to_string()]);
}

/// La graine 5629 : « f » part avec « n » (sa cible est libre), et « g » relie « n » à « f » :
/// elle part aussi, sinon elle viserait une flèche absente (fiche 230 § 4).
#[test]
fn test_ranger_une_fleche_qui_vise_une_fleche_partie_part_avec_elle() {
    let mut store = Store::new("chaine");
    let board = store.project.active_board_id.clone();
    let mut d = CanvasFolder::new("archive", "archive", "");
    d.x = -2000.0;
    store.create_folder(&board, d);
    let dest = store.active_board().expect("un tableau").folders[0]
        .child_board_id
        .clone();
    let mut libre = fleche("f", "n", "x");
    if let Annotation::Arrow { target_id, .. } = &mut libre {
        *target_id = None;
    }
    store.add_annotation(&board, Annotation::text("n", 0.0, 0.0, "a"));
    store.add_annotation(&board, libre);
    store.add_annotation(&board, fleche("g", "n", "f"));
    store
        .ranger_dans_un_dossier(&board, "archive", &["n"])
        .expect("rangé");
    let ids = |b: &str| -> Vec<String> {
        let b = store.project.boards.iter().find(|x| x.id == b).unwrap();
        b.annotations.iter().map(|a| a.id().to_string()).collect()
    };
    assert_eq!(ids(&dest), ["n", "f", "g"]);
    assert!(ids(&board).is_empty());
}

/// La graine 51246 : « h » relie « n » à l'archive ; « k » relie « t » (resté dehors) à « h ». Ranger
/// « n » retire « h » (son bout arrive au dossier) : « k » ne vise plus rien et part, et `Ctrl+Z`
/// rend tout (fiche 230 § 4).
#[test]
fn test_ranger_une_fleche_qui_vise_une_fleche_arrivee_ne_reste_pas_orpheline() {
    let (mut store, board, _) = scene();
    store.add_annotation(&board, fleche("k", "t", "h"));
    store.journal.clear();
    store
        .ranger_dans_un_dossier(&board, "archive", &["n"])
        .expect("rangé");
    let dehors = ids(tableau(&store, &board));
    assert!(!dehors.contains(&"h"), "{dehors:?}");
    assert!(
        !dehors.contains(&"k"),
        "k viserait une flèche absente : {dehors:?}"
    );
    assert!(store.undo(), "un seul geste");
    let dehors = ids(tableau(&store, &board));
    assert!(dehors.contains(&"h") && dehors.contains(&"k"), "{dehors:?}");
}

/// **Ce qui arrive est décalé exactement, et compté, image et dossier compris** (singe du 06/12) :
/// une image, un dossier et une note partent ; la sélection les oublie tous ; chacun arrive
/// décalé du même vecteur, qui pose le coin du lot à la place que l'agent aurait eue.
#[test]
fn test_ranger_1_image_dossier_et_note_arrivent_decales_comptes_et_deselectionnes() {
    let (mut store, board, dest) = scene();
    store.add_image(&board, BoardImage::new("img", 300.0, 200.0, 40.0, 30.0));
    let mut f = CanvasFolder::new("sous", "sous", "");
    f.x = 700.0;
    f.y = 900.0;
    store.create_folder(&board, f);
    store.selected_image_ids = vec!["img".to_string()].into();
    store.selected_folder_ids = vec!["sous".to_string()].into();
    store.set_selected_annotation_ids(vec!["n".into()]);
    store.add_annotation(&dest, Annotation::text("deja", 100.0, 50.0, "déjà rangé"));
    let place = store.place_pour_un_agent(&dest, None).expect("une place");
    assert!(
        place.0 > 100.0 && place.1 != 0.0,
        "un décalage vrai : {place:?}"
    );
    let avant = {
        let b = tableau(&store, &board);
        let n = noeud(b, "n");
        let i = b.images.iter().find(|i| i.id == "img").expect("image");
        let d = b.folders.iter().find(|d| d.id == "sous").expect("dossier");
        ((n.x(), n.y()), (i.x, i.y), (d.x, d.y))
    };
    let fait = store
        .ranger_dans_un_dossier(&board, "archive", &["n", "img", "sous"])
        .expect("rangé");
    assert_eq!(fait.ranges, 3, "une note, une image, un dossier");
    let b = tableau(&store, &dest);
    let n = noeud(b, "n");
    let i = b.images.iter().find(|i| i.id == "img").expect("image");
    let d = b.folders.iter().find(|d| d.id == "sous").expect("dossier");
    let (dx, dy) = (n.x() - avant.0 .0, n.y() - avant.0 .1);
    assert_eq!((i.x - avant.1 .0, i.y - avant.1 .1), (dx, dy));
    assert_eq!((d.x - avant.2 .0, d.y - avant.2 .1), (dx, dy));
    // Le coin haut gauche du lot (la note, à l'origine) tombe à la place.
    assert_eq!((n.x(), n.y()), place);
    assert!(store.selected_image_ids.is_empty());
    assert!(store.selected_folder_ids.is_empty());
    assert!(!store.selected_annotation_ids.iter().any(|i| i == "n"));
}

/// **Une flèche dont un bout est dedans et l'autre dehors vise le dossier** (singe du 06/12) :
/// « o » va de la note « n » (qui part) au texte « t » (qui reste) ; elle reste, sa source devient
/// le dossier ; elle n'est ni emportée ni retirée.
#[test]
fn test_ranger_1_une_fleche_de_la_note_vers_le_texte_reste_et_part_du_dossier() {
    let (mut store, board, dest) = scene();
    store.add_annotation(&board, fleche("o", "n", "t"));
    let fait = store
        .ranger_dans_un_dossier(&board, "archive", &["n"])
        .expect("rangé");
    assert_eq!(fait.arrivees, 1, "« h », de la scène, arrive ; « o » non");
    assert!(!ids(tableau(&store, &dest)).contains(&"o"));
    match noeud(tableau(&store, &board), "o") {
        Annotation::Arrow {
            source_id,
            target_id,
            ..
        } => {
            assert_eq!(source_id.as_deref(), Some("archive"));
            assert_eq!(target_id.as_deref(), Some("t"));
        }
        _ => panic!("une flèche"),
    }
}

/// **Une flèche à demi libre, membre d'une membrane qui part, dont l'autre bout reste dehors, reste
/// aussi** : elle pendrait dans le vide de l'autre côté.
#[test]
fn test_ranger_1_une_fleche_a_demi_libre_dont_l_autre_bout_reste_ne_part_pas() {
    let (mut store, board, dest) = scene();
    store.add_annotation(
        &board,
        Annotation::membrane("m", 5000.0, 5000.0, 300.0, 300.0),
    );
    let mut x = Annotation::arrow("x", 5010.0, 5010.0, 1.0, 1.0);
    if let Annotation::Arrow { target_id, .. } = &mut x {
        *target_id = Some("t".into());
    }
    x.set_membrane_id(Some("m".into()));
    store.add_annotation(&board, x);
    store
        .ranger_dans_un_dossier(&board, "archive", &["m"])
        .expect("rangé");
    assert!(ids(tableau(&store, &board)).contains(&"x"));
    assert!(!ids(tableau(&store, &dest)).contains(&"x"));
}

/// **RANGER-2 — un dossier neuf naît à leur place** (fiche 272) : nommé (sans ses blancs), au coin
/// de ce qui part, il reçoit la note et sa réponse ; la flèche restée dehors le vise ; un seul
/// `Ctrl+Z` efface le dossier et son tableau, et rend tout.
#[test]
fn test_ranger_2_un_dossier_neuf_nait_a_leur_place_et_un_ctrl_z_l_efface() {
    let (mut store, board, _) = scene();
    let avant = (tableau(&store, &board).clone(), store.project.boards.len());
    let (id, fait) = store
        .ranger_dans_un_dossier_neuf(&board, "  archives ", &["n", "r"])
        .expect("rangé");
    assert_eq!(fait.ranges, 3, "la note, sa réponse et leur flèche");
    let d = tableau(&store, &board)
        .folders
        .iter()
        .find(|f| f.id == id)
        .expect("le dossier neuf")
        .clone();
    assert_eq!(d.name, "archives");
    assert_eq!((d.x, d.y), (0.0, 0.0), "à la place de ce qui est parti");
    assert_eq!(fait.ouvre, d.child_board_id);
    assert_eq!(ids(tableau(&store, &d.child_board_id)), ["f", "n", "r"]);
    match noeud(tableau(&store, &board), "g") {
        Annotation::Arrow { target_id, .. } => {
            assert_eq!(
                target_id.as_deref(),
                Some(id.as_str()),
                "elle vise le dossier"
            );
        }
        _ => panic!("une flèche"),
    }
    assert!(store.undo(), "un seul geste");
    assert_eq!(
        (tableau(&store, &board), store.project.boards.len()),
        (&avant.0, avant.1)
    );
    assert!(!store.undo(), "rien d'autre");
}

/// **RANGER-2 — un refus ne laisse rien** : un nom de blancs, un nœud inconnu, ou le dossier
/// neuf demandé sans rien à y mettre de connu ; ni dossier, ni tableau, ni geste.
#[test]
fn test_ranger_2_un_refus_ne_cree_ni_dossier_ni_geste() {
    let (mut store, board, _) = scene();
    let avant = (tableau(&store, &board).clone(), store.project.boards.len());
    assert_eq!(
        store.ranger_dans_un_dossier_neuf(&board, "  ", &["n"]),
        Err(Refus::NomVide)
    );
    assert_eq!(
        store.ranger_dans_un_dossier_neuf(&board, "archives", &["n", "fantome"]),
        Err(Refus::NoeudInconnu("fantome".into()))
    );
    assert_eq!(
        (tableau(&store, &board), store.project.boards.len()),
        (&avant.0, avant.1)
    );
    assert!(!store.undo(), "aucun geste");
}

/// **Un seul geste, ou rien** : un refus au milieu défait ce qui était déjà fait, et ne laisse
/// aucun geste ; ce qui réussit en laisse un seul.
#[test]
fn test_ranger_2_un_geste_ou_rien_defait_ce_qui_precede_un_refus() {
    let (mut store, board, _) = scene();
    let avant = tableau(&store, &board).clone();
    let r: Result<(), Refus> = store.en_un_geste_ou_rien(|s| {
        s.add_annotation(&board, Annotation::text("x", 900.0, 900.0, "à moitié"));
        Err(Refus::NomVide)
    });
    assert_eq!(r, Err(Refus::NomVide));
    assert_eq!(tableau(&store, &board), &avant, "rien de fait");
    assert!(!store.undo(), "aucun geste");
    let r: Result<(), Refus> = store.en_un_geste_ou_rien(|s| {
        s.add_annotation(&board, Annotation::text("x", 900.0, 900.0, "un"));
        s.add_annotation(&board, Annotation::text("y", 900.0, 990.0, "deux"));
        Ok(())
    });
    assert_eq!(r, Ok(()));
    assert!(store.undo(), "un geste");
    assert_eq!(
        tableau(&store, &board),
        &avant,
        "les deux défaits d'un coup"
    );
}

/// **🐞 505 : un dossier n'entre ni dans son miroir, ni dans ce qu'il contient**, à n'importe quelle profondeur ; et rien n'a bougé.
/// Un autre dossier, lui, entre dans le miroir.
#[test]
fn bug_505_un_dossier_ne_se_range_pas_dans_son_miroir() {
    let (mut store, board, dedans) = scene();
    let miroir = store.try_mirror_folder(&board, "archive", -3000.0, 0.0);
    let miroir = miroir.expect("un miroir");
    let refus = Err(Refus::DansSoiMeme("archive".into()));
    assert!(!store.se_range_dans(&board, &miroir, &["archive"]));
    let rangement = store.ranger_dans_un_dossier(&board, &miroir, &["n", "archive"]);
    assert_eq!(rangement, refus);

    // Un dossier au fond de l'archive, et son miroir remonté à côté d'elle : le même tour, deux étages plus bas.
    store.create_folder(&dedans, CanvasFolder::new("fond", "fond", ""));
    let fond = store.try_mirror_folder(&dedans, "fond", 0.0, 900.0);
    let fond = fond.expect("un miroir");
    let mut monte = store.board(&dedans).and_then(|b| b.dossier(&fond).cloned());
    if let (Some(f), Some(b)) = (monte.take(), store.active_board_mut()) {
        b.folders.push(f);
    }
    assert_eq!(
        store.ranger_dans_un_dossier(&board, &fond, &["archive"]),
        refus
    );

    // Loin : un dossier neuf prend ce qu'il couvre.
    let mut autre = CanvasFolder::new("autre", "autre", "");
    autre.x = 5000.0;
    store.create_folder(&board, autre);
    assert!(store.se_range_dans(&board, &miroir, &["autre", "n"]));
    let rangement = store.ranger_dans_un_dossier(&board, &miroir, &["autre"]);
    assert_eq!(rangement.map(|r| r.ranges), Ok(1));
}
