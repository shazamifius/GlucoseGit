//! **Chaque nombre lu a sa loi** (fiche 436) : un fichier, une histoire ou un pair peuvent porter
//! n'importe quel nombre ; rien n'en sort du monde, ni à l'ouverture, ni en défaisant, ni en
//! refaisant, et ce qui est ramené se dit.

use glucose_core::monde::{phrase_du_monde, GRAIN, MONDE, TAILLE_MAX};
use glucose_core::persist::histoire::{self, nature, Chaine, Geste};
use glucose_core::persist::{self, encode_document};
use glucose_core::store::journal::{Bouts, Edit, Slot, Transaction, Whole};
use glucose_core::store::Store;
use glucose_core::types::{
    Annotation, AssetStore, BoardImage, BoardZone, CanvasFolder, Domain, DomainAssignment, Grille,
    MembraneCurtain, Point2D, Project, Storyboard, StoryboardPanel, Viewport,
};

/// Tous les nombres des tableaux d'un document, lus dans leur écriture de débogage : aucun champ ne
/// s'oublie, même né après cette épreuve. La vue a son étendue à elle, plus large que le monde quand
/// on dézoome (`Viewport::normalized`) : elle se juge à part.
fn nombres(p: &Project) -> Vec<f64> {
    let mut tableaux = p.boards.clone();
    for b in &mut tableaux {
        b.viewport = Viewport::default();
        b.bookmarks.clear();
    }
    format!("{tableaux:?}")
        .split(|c: char| !(c.is_ascii_alphanumeric() || "+-._".contains(c)))
        .filter_map(|mot| mot.parse::<f64>().ok())
        .collect()
}

fn hors_du_monde(p: &Project) -> Vec<f64> {
    let mut n = nombres(p);
    n.retain(|v| v.is_nan() || v.abs() > TAILLE_MAX);
    n
}

/// Un document dont chaque nombre qui a une loi vaut `v`.
fn tout_a(v: f64) -> Project {
    let mut p = Project::new("tout");
    p.domains.push(Domain {
        id: "d".into(),
        name: "d".into(),
        color: "#ffffff".into(),
        icon: "d".into(),
        defini_a: 0,
    });
    let poids = || {
        vec![DomainAssignment {
            domain_id: "d".into(),
            weight: v,
        }]
    };
    let b = &mut p.boards[0];
    let mut photo = BoardImage::new("photo", v, v, v, v);
    (photo.rotation, photo.original_width) = (v, v);
    (photo.original_height, photo.domains) = (v, poids());
    b.images.push(photo);
    b.folders.push(CanvasFolder {
        x: v,
        y: v,
        width: v,
        height: v,
        ..CanvasFolder::new("dossier", "dossier", "autre")
    });
    b.panels
        .push(StoryboardPanel::new("case", "sb", 0, (v, v), (v, v)));
    b.zones.push(BoardZone::new("zone", v, v, v, v));
    b.storyboards.push(Storyboard::neuf(
        "sb",
        Grille {
            largeur: v,
            ecart: v,
            ..Grille::default()
        },
    ));
    for mut a in [
        Annotation::text("texte", v, v, "x"),
        Annotation::sticky("postit", v, v, "x"),
        Annotation::arrow("fleche", v, v, v, v),
        Annotation::membrane("bulle", v, v, v, v),
    ] {
        *a.domains_mut() = poids();
        match &mut a {
            Annotation::Text {
                width,
                height,
                font_size,
                ..
            }
            | Annotation::Sticky {
                width,
                height,
                font_size,
                ..
            } => (*width, *height, *font_size) = (Some(v), Some(v), Some(v)),
            Annotation::Arrow {
                font_size,
                stroke_width,
                waypoints,
                ..
            } => {
                (*font_size, *stroke_width) = (Some(v), Some(v));
                waypoints.push(Point2D { x: v, y: v });
            }
            Annotation::Membrane { curtains, .. } => curtains.push(MembraneCurtain {
                id: "rideau".into(),
                owner_id: String::new(),
                owner_name: String::new(),
                owner_color: String::new(),
                visibility: Default::default(),
                editable: Default::default(),
                collapsed_ratio: Some(v),
                expanded_ratio: Some(v),
                board_id: None,
                notes: Vec::new(),
                created_at: 0,
            }),
        }
        b.annotations.push(a);
    }
    let vue = Viewport {
        x: v,
        y: v,
        scale: v,
    };
    b.viewport = vue;
    b.bookmarks.insert("signet".into(), vue);
    p
}

/// **Un document dont chaque nombre est démesuré s'ouvre**, dans le monde, et le dit ; le relire ne
/// change plus un bit, et ne dit plus rien.
#[test]
fn nombre_436_chaque_champ_demesure_se_ramene() {
    for v in [1e300, -1e300, f64::MAX, f64::MIN] {
        let brut = tout_a(v);
        assert!(hors_du_monde(&brut).len() > 40, "le cas n'est pas exercé");
        let mut lu = persist::decode_document(&encode_document(&brut)).expect("il s'ouvre");
        assert_eq!(hors_du_monde(&lu), [0.0; 0], "à {v:e}");
        let b = &lu.boards[0];
        for vue in [b.viewport, b.bookmarks["signet"]] {
            assert_eq!(vue, vue.normalized(), "la vue, à {v:e}");
        }
        let dits = lu.ramener_au_monde();
        for id in [
            "photo", "dossier", "case", "zone", "sb", "texte", "postit", "fleche", "bulle",
        ] {
            assert!(dits.iter().any(|r| r.id() == id), "{id} ramené en silence");
        }
        let phrase = phrase_du_monde(&dits).expect("il le dit");
        assert!(phrase.contains("poids impossible"), "{phrase}");

        let octets = encode_document(&lu);
        let mut encore = persist::decode_document(&octets).expect("il se rouvre");
        assert!(encore.ramener_au_monde().is_empty(), "ramené deux fois");
        assert_eq!(encode_document(&encore), octets, "au bit près");
    }
}

/// **Une valeur permise ne bouge pas d'un bit** : les bords du monde, un zéro négatif, un angle
/// de plusieurs tours, une dimension inconnue.
#[test]
fn nombre_436_une_valeur_permise_ne_bouge_pas_d_un_bit() {
    let mut p = Project::new("permis");
    let mut i = BoardImage::new("i", -0.0, 1.0 / 3.0, 0.7, 0.1);
    (i.rotation, i.original_width) = (-37.5, 0.0);
    p.boards[0].images.push(i);
    let mut bord = Annotation::membrane("m", MONDE - 0.3, -MONDE, 0.3, 0.1);
    *bord.domains_mut() = vec![];
    p.boards[0].annotations.push(bord);
    let fleche = Annotation::arrow("f", MONDE, -MONDE, -0.0, 0.1);
    p.boards[0].annotations.push(fleche);
    let octets = encode_document(&p);
    let mut lu = persist::decode_document(&octets).expect("il s'ouvre");
    assert_eq!(encode_document(&lu), octets);
    assert!(lu.ramener_au_monde().is_empty(), "rien à dire");
}

/// Un fichier : ce document, puis ces gestes, écrits tels quels.
fn fichier(base: &Project, gestes: Vec<Vec<Edit>>) -> Vec<u8> {
    let mut octets = persist::encode(base, &AssetStore::new(), 0);
    let mut chaine = Chaine::de_la_base(&octets).expect("une base neuve a sa table");
    for edits in gestes {
        let g = Geste {
            instant: 1,
            auteur: 7,
            transaction: Transaction { edits },
        };
        let e = chaine.encadrer(nature::GESTE, &histoire::contenu_geste(&g));
        octets.extend_from_slice(&e);
    }
    octets
}

fn photo(x: f64) -> BoardImage {
    BoardImage::new("a", x, 0.0, 10.0, 10.0)
}

fn change(avant: f64, apres: f64) -> Vec<Edit> {
    vec![Edit::Image {
        board: "main".into(),
        slot: Slot::changed(0, photo(avant), photo(apres)),
    }]
}

fn pousse(dx: f64) -> Vec<Edit> {
    vec![Edit::Translation {
        board: "main".into(),
        delta: (dx, 0.0),
        images: vec![0],
        annotations: vec![],
        folders: vec![],
        bouts: Vec::<(u32, Bouts)>::new(),
    }]
}

/// Ouvre ce fichier comme l'application : le Store, et ce que la porte dit.
fn ouvrir(octets: &[u8]) -> (Store, histoire::Ouvert) {
    let o = histoire::ouvrir(&mut std::io::Cursor::new(octets)).expect("il s'ouvre");
    assert_eq!(o.geste_en_echec, None, "tout se rejoue");
    let mut store = Store::new("ici");
    store.load_project(o.projet.clone());
    (store, o)
}

fn x(store: &Store) -> f64 {
    store.project.boards[0].images[0].x
}

/// Revient au geste `k` par la Time Machine, puis défait et refait : chaque état est dans le monde.
fn revenir_defaire_refaire(octets: &[u8], k: usize, la: f64, present: f64, dits: usize) {
    let (mut store, o) = ouvrir(octets);
    assert_eq!(x(&store), present, "à l'ouverture");
    store.ramenes_au_monde.clear();
    let (retour, ramenes) =
        histoire::retour_au_geste(&mut std::io::Cursor::new(octets), &o, k).expect("il se relit");
    assert!(store.appliquer_comme_un_geste(retour));
    store.laisser_a_dire(ramenes);
    assert_eq!(x(&store), la, "revenu au geste {k}");
    assert_eq!(store.ramenes_au_monde.len(), dits, "ce qu'il dit");
    for tour in 0..2 {
        assert!(store.undo());
        assert_eq!(x(&store), present, "défait, tour {tour}");
        assert!(store.redo());
        assert_eq!(x(&store), la, "refait, tour {tour}");
    }
    let passe = histoire::etat_au_geste(&mut std::io::Cursor::new(octets), &o, k);
    assert_eq!(passe.expect("il se montre").boards[0].images[0].x, la);
}

/// **Le vrai trou** : l'histoire du fichier porte un état hors du monde, corrigé depuis. L'ouverture
/// n'a rien à en dire ; y revenir, défaire et refaire restent dans le monde.
#[test]
fn nombre_436_un_etat_de_l_histoire_hors_du_monde_ne_revient_jamais() {
    let mut base = Project::new("base");
    base.boards[0].images.push(photo(0.0));
    let octets = fichier(&base, vec![change(0.0, 1e300), change(1e300, 50.0)]);
    let (store, _) = ouvrir(&octets);
    assert!(store.ramenes_au_monde.is_empty(), "corrigé depuis");
    revenir_defaire_refaire(&octets, 1, MONDE - 5.0, 50.0, 1);
}

/// **Le dernier état d'un nœud hors du monde se dit à l'ouverture** ; un nœud retiré depuis, non.
#[test]
fn nombre_436_l_ouverture_dit_ce_qui_reste() {
    let mut base = Project::new("base");
    base.boards[0].images.push(photo(0.0));
    let (store, _) = ouvrir(&fichier(&base, vec![change(0.0, 1e300)]));
    assert_eq!(x(&store), MONDE - 5.0);
    assert_eq!(store.ramenes_au_monde.len(), 1);
    let retire = vec![Edit::Image {
        board: "main".into(),
        slot: Slot::removed(0, photo(1e300)),
    }];
    let (store, _) = ouvrir(&fichier(&base, vec![change(0.0, 1e300), retire]));
    assert!(store.ramenes_au_monde.is_empty(), "plus personne à ramener");
}

/// **La seule édition sans boîte, une translation**, s'arrête au bord en s'appliquant : rejouée,
/// défaite et refaite, elle ne sort jamais du monde.
#[test]
fn nombre_436_une_translation_demesuree_s_arrete_au_bord() {
    let mut base = Project::new("base");
    base.boards[0].images.push(photo(0.0));
    let octets = fichier(&base, vec![pousse(1e300), change(MONDE - 5.0, 50.0)]);
    // L'état d'après elle est déjà au bord : rien à en dire.
    revenir_defaire_refaire(&octets, 1, MONDE - 5.0, 50.0, 0);
    // Revenir avant elle : son opposée part du bord, et s'arrête à l'autre.
    let (mut store, o) = ouvrir(&octets);
    let retour = histoire::retour_au_geste(&mut std::io::Cursor::new(&octets), &o, 0);
    assert!(store.appliquer_comme_un_geste(retour.expect("il se relit").0));
    assert_eq!(x(&store), 5.0 - MONDE);
    assert_eq!(store.ramenes_au_monde.len(), 1, "et il le dit");
    store.ramenes_au_monde.clear();
    // Le geste ne garde que l'avant et l'après : le défaire rend la place exacte, et n'a rien à dire.
    assert!(store.undo());
    assert_eq!(x(&store), 50.0, "défait, à sa place");
    assert!(store.ramenes_au_monde.is_empty());
    assert!(store.redo());
    assert_eq!(x(&store), 5.0 - MONDE, "refait");
}

/// **Un document abîmé, où deux nœuds portent le même nom, n'a que le chemin pour revenir** (🐞 283) : ses translations se
/// défont et se refont, s'arrêtent au bord, et le disent.
#[test]
fn nombre_436_defaire_une_translation_au_bord_le_dit() {
    let mut base = Project::new("base");
    base.boards[0].images = vec![photo(0.0), photo(7.0)];
    let octets = fichier(&base, vec![pousse(1e300), change(MONDE - 5.0, 50.0)]);
    let (mut store, o) = ouvrir(&octets);
    let retour = histoire::retour_au_geste(&mut std::io::Cursor::new(&octets), &o, 0);
    assert!(store.appliquer_comme_un_geste(retour.expect("il se relit").0));
    assert_eq!(x(&store), 5.0 - MONDE);
    for pas in [Store::undo, Store::redo] {
        store.ramenes_au_monde.clear();
        assert!(pas(&mut store) && x(&store).abs() <= MONDE);
        assert_eq!(store.ramenes_au_monde.len(), 1, "il le dit");
    }
}

/// **Pousser contre le bord n'est pas en sortir** : un glisser d'ici s'y arrête à un arrondi près, et
/// ni le défaire ni la réouverture n'ont rien à dire.
#[test]
fn nombre_436_un_noeud_pousse_contre_le_bord_n_a_rien_a_dire() {
    let mut store = Store::new("bord");
    let b = store.project.active_board_id.clone();
    for (k, l) in [0.1, 1.0 / 3.0, 123.456, 7e-3].into_iter().enumerate() {
        let id = format!("m{k}");
        store.add_annotation(&b, Annotation::membrane(&id, 0.7 * k as f64, 0.3, l, l));
        store.clear_selection();
        store.select_annotation(id, false);
        store.move_selected(&b, 1e9, 1e9);
        store.move_selected(&b, -1e9, -1e9);
        assert!(store.undo() && store.undo() && store.redo() && store.redo());
    }
    // Une flèche dont le bout dépasse d'un arrondi : ses points suivent la même tolérance.
    let bout = MONDE + GRAIN / 4.0;
    assert!(bout > MONDE, "le cas est exercé");
    store.add_annotation(&b, Annotation::arrow("f", 0.0, 0.0, bout, 0.0));
    assert!(
        store.ramenes_au_monde.is_empty(),
        "{:?}",
        store.ramenes_au_monde
    );
    let avant = store.project.clone();
    let relu = persist::decode_document(&encode_document(&avant)).expect("il s'ouvre");
    assert_eq!(relu, avant, "au bit près");
}

/// Chaque sorte d'édition qui porte un état, de ce tableau-là à celui-ci.
fn chaque_edition(de: &Project, a: &Project) -> Vec<(&'static str, Edit)> {
    let (d, a) = (&de.boards[0], &a.boards[0]);
    let board = || d.id.clone();
    let mut editions = vec![
        (
            "photo",
            Edit::Image {
                board: board(),
                slot: Slot::changed(0, d.images[0].clone(), a.images[0].clone()),
            },
        ),
        (
            "dossier",
            Edit::Folder {
                board: board(),
                slot: Slot::changed(0, d.folders[0].clone(), a.folders[0].clone()),
            },
        ),
        (
            "case",
            Edit::Panel {
                board: board(),
                slot: Slot::changed(0, d.panels[0].clone(), a.panels[0].clone()),
            },
        ),
        (
            "storyboard",
            Edit::Storyboard {
                board: board(),
                slot: Slot::changed(0, d.storyboards[0].clone(), a.storyboards[0].clone()),
            },
        ),
        (
            "zones",
            Edit::Zones {
                board: board(),
                whole: Whole {
                    before: d.zones.clone(),
                    after: a.zones.clone(),
                },
            },
        ),
        (
            "tableau",
            Edit::Board {
                slot: Slot::changed(0, d.clone(), a.clone()),
            },
        ),
    ];
    for (k, (d, a)) in d.annotations.iter().zip(&a.annotations).enumerate() {
        let slot = Slot::changed(k, d.clone(), a.clone());
        let board = board();
        editions.push(("annotation", Edit::Annotation { board, slot }));
    }
    editions
}

/// **Chaque sorte d'édition, l'avant comme l'après** : l'état rejoué est dans le monde ; revenir,
/// défaire et refaire aussi, et rendent chacun le même état.
#[test]
fn nombre_436_chaque_edition_ramene_ses_deux_etats() {
    let bon = tout_a(1.0);
    for v in [1e300, -1e300] {
        for (sorte, edition) in chaque_edition(&bon, &tout_a(v)) {
            let octets = fichier(&bon, vec![vec![edition]]);
            let (mut store, o) = ouvrir(&octets);
            assert_eq!(hors_du_monde(&o.projet), [0.0; 0], "{sorte} rejoué, {v:e}");
            let present = store.project.clone();
            let retour = histoire::retour_au_geste(&mut std::io::Cursor::new(&octets), &o, 0);
            assert!(store.appliquer_comme_un_geste(retour.expect("il se relit").0));
            let la = store.project.clone();
            assert_ne!(
                la.boards, present.boards,
                "{sorte} : le cas n'est pas exercé"
            );
            for _ in 0..2 {
                assert!(store.undo());
                assert_eq!(
                    store.project.boards, present.boards,
                    "{sorte} défait, {v:e}"
                );
                assert!(store.redo());
                assert_eq!(store.project.boards, la.boards, "{sorte} refait, {v:e}");
            }
        }
    }
}

/// **Une translation ramène tout ce qu'elle emporte** : photo, annotation, dossier, et chaque bout
/// d'une flèche.
#[test]
fn nombre_436_une_translation_ramene_chaque_sorte_emportee() {
    let bon = tout_a(1.0);
    let fleche = 2;
    let bout = |origine, cible| (fleche, Bouts { origine, cible });
    for d in [1e300, -1e300] {
        let pousse = |images: &[u32], annotations: &[u32], folders: &[u32], bouts| {
            vec![Edit::Translation {
                board: "main".into(),
                delta: (d, d),
                images: images.to_vec(),
                annotations: annotations.to_vec(),
                folders: folders.to_vec(),
                bouts,
            }]
        };
        for (sorte, geste) in [
            ("photo", pousse(&[0], &[], &[], vec![])),
            ("annotations", pousse(&[], &[0, 1, 2, 3], &[], vec![])),
            ("dossier", pousse(&[], &[], &[0], vec![])),
            ("origine", pousse(&[], &[], &[], vec![bout(true, false)])),
            ("cible", pousse(&[], &[], &[], vec![bout(false, true)])),
        ] {
            let (store, o) = ouvrir(&fichier(&bon, vec![geste]));
            assert_eq!(hors_du_monde(&o.projet), [0.0; 0], "{sorte}, {d:e}");
            assert!(!store.ramenes_au_monde.is_empty(), "{sorte} en silence");
        }
    }
}
