//! Les épreuves du tiroir ARBRE : la liste se relit quand le document change, la
//! hauteur est celle de la mise en page, un libellé trop long se coupe, un clic désigne sa ligne.

use super::paint::{libelle, tenir};
use super::*;
use glucose_core::store::arbre::SorteDeLigne;
use glucose_core::types::Annotation;

fn six(t: &str) -> f32 {
    6.0 * t.chars().count() as f32
}

fn ligne(id: &str, libelle: &str) -> LigneArbre {
    LigneArbre {
        id: id.into(),
        sorte: SorteDeLigne::Texte,
        profondeur: 0,
        libelle: libelle.into(),
        contient: false,
    }
}

fn ui_de(n: usize) -> ArbreUi {
    ArbreUi {
        lignes: (0..n).map(|k| ligne(&format!("t-{k}"), "x")).collect(),
        ..ArbreUi::default()
    }
}

#[test]
fn test_la_liste_se_relit_quand_le_document_change_et_pas_sinon() {
    let mut store = Store::new("arbre-ui");
    let b = store.project.active_board_id.clone();
    let mut ui = ArbreUi::default();
    assert!(ui.lire(&store, &Default::default()), "première lecture");
    assert!(
        !ui.lire(&store, &Default::default()),
        "rien n'a changé : pas de relecture"
    );
    store.add_annotation(&b, Annotation::text("t-1", 0.0, 0.0, "Bonjour. Suite."));
    assert!(ui.lire(&store, &Default::default()), "un nœud de plus");
    assert_eq!(ui.lignes.len(), 1);
    assert_eq!(ui.lignes[0].libelle, "Bonjour.");
}

#[test]
fn test_la_hauteur_suit_les_lignes_a_toute_echelle() {
    for s in [0.5, 1.0, 1.25, 3.0] {
        let haute = |n| hauteur_naturelle(&ui_de(n), LARGEUR * s, s);
        assert!((haute(5) - haute(1) - 4.0 * LIGNE * s).abs() < 1e-3, "{s}");
        // Vide, il garde la place de la ligne qui le dit : la poignée la couvrait.
        assert_eq!(haute(0), haute(1), "{s}");
    }
}

#[test]
fn test_au_dela_du_maximum_le_tiroir_dit_combien_il_en_tait() {
    let ui = ui_de(MAX_LIGNES + 7);
    assert_eq!(ui.montrees(), (MAX_LIGNES, 7));
    let cadre = ScaledRect {
        x: 0.0,
        y: 0.0,
        w: LARGEUR,
        h: 0.0,
        scale: 1.0,
    };
    assert_eq!(layout_arbre_panel(cadre, &ui).lignes.len(), MAX_LIGNES);
    // La hauteur compte la ligne qui le dit.
    let sans = hauteur_naturelle(&ui_de(MAX_LIGNES), LARGEUR, 1.0);
    let avec = hauteur_naturelle(&ui, LARGEUR, 1.0);
    assert!((avec - sans - LIGNE).abs() < 1e-3);
}

#[test]
fn test_un_libelle_trop_long_se_coupe_d_une_ellipse_et_tient() {
    assert_eq!(tenir("court", 60.0, &six), "court");
    let coupe = tenir("un libelle bien trop long", 60.0, &six);
    assert!(coupe.ends_with('…') && six(&coupe) <= 60.0, "{coupe}");
    // Aucune place : l'ellipse seule, sans boucle ni panique.
    assert_eq!(tenir("abc", 1.0, &six), "…");
    // Les caractères accentués ne se coupent pas en deux.
    assert_eq!(tenir("éééééééééé", 30.0, &six), "éééé…");
}

#[test]
fn test_une_membrane_sans_titre_se_lit_sans_titre() {
    assert_eq!(libelle(&ligne("m", "")), "(sans titre)");
    assert_eq!(libelle(&ligne("m", "Idées")), "Idées");
}

#[test]
fn test_un_clic_designe_sa_ligne() {
    let ui = ui_de(3);
    let cadre = ScaledRect {
        x: 100.0,
        y: 50.0,
        w: LARGEUR,
        h: 400.0,
        scale: 1.0,
    };
    let layout = layout_arbre_panel(cadre, &ui);
    let milieu = |r: &WidgetRect| Pointer {
        x: r.x + r.w / 2.0,
        y: r.y + r.h / 2.0,
    };
    for (k, r) in layout.lignes.iter().enumerate() {
        match click_arbre_panel(&ui, &layout, milieu(r)) {
            Some(ArbreIntent::Voir(l)) => assert_eq!(l.id, format!("t-{k}")),
            autre => panic!("ligne {k} : {autre:?}"),
        }
    }
    // Le titre, au-dessus de la première ligne, ne désigne rien.
    let haut = Pointer { x: 120.0, y: 60.0 };
    assert_eq!(click_arbre_panel(&ui, &layout, haut), None);
}

fn arbre_a_plier() -> ArbreUi {
    let mut m = ligne("m", "Idées");
    m.sorte = SorteDeLigne::Membrane;
    m.contient = true;
    let mut fils = ligne("f", "dedans");
    fils.profondeur = 1;
    let mut n = ligne("n", "sous-membrane");
    n.sorte = SorteDeLigne::Membrane;
    n.contient = true;
    n.profondeur = 1;
    let mut petit = ligne("p", "petit-fils");
    petit.profondeur = 2;
    let mut ui = ArbreUi {
        toutes: vec![m, fils, n, petit, ligne("c", "dehors")],
        ..ArbreUi::default()
    };
    ui.replier();
    ui
}

#[test]
fn test_plier_une_membrane_cache_tout_son_contenu_et_rien_d_autre() {
    let mut ui = arbre_a_plier();
    assert_eq!(ui.lignes.len(), 5);
    ui.basculer("m");
    let ids: Vec<_> = ui.lignes.iter().map(|l| l.id.as_str()).collect();
    assert_eq!(ids, ["m", "c"], "le contenu, petit-fils compris, est caché");
    ui.basculer("m");
    assert_eq!(ui.lignes.len(), 5, "déplier rend tout");
    // Une sous-membrane pliée ne cache que son contenu.
    ui.basculer("n");
    let ids: Vec<_> = ui.lignes.iter().map(|l| l.id.as_str()).collect();
    assert_eq!(ids, ["m", "f", "n", "c"]);
}

#[test]
fn test_le_signe_plie_et_le_libelle_choisit() {
    let ui = arbre_a_plier();
    let cadre = ScaledRect {
        x: 0.0,
        y: 0.0,
        w: LARGEUR,
        h: 400.0,
        scale: 1.0,
    };
    let layout = layout_arbre_panel(cadre, &ui);
    let r = &layout.lignes[0];
    let sur_signe = Pointer {
        x: r.x + 3.0,
        y: r.y + r.h / 2.0,
    };
    assert_eq!(
        click_arbre_panel(&ui, &layout, sur_signe),
        Some(ArbreIntent::Plier("m".into()))
    );
    let sur_libelle = Pointer {
        x: r.x + 60.0,
        y: r.y + r.h / 2.0,
    };
    assert!(matches!(
        click_arbre_panel(&ui, &layout, sur_libelle),
        Some(ArbreIntent::Voir(_))
    ));
    // Une ligne qui ne contient rien n'a pas de signe : son bord gauche la choisit.
    let r = &layout.lignes[4];
    let bord = Pointer {
        x: r.x + 3.0,
        y: r.y + r.h / 2.0,
    };
    assert!(matches!(
        click_arbre_panel(&ui, &layout, bord),
        Some(ArbreIntent::Voir(_))
    ));
}
