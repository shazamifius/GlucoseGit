use super::*;
use crate::params::{Pointer, SceneOverlay};
use crate::present::banc_gpu;
use crate::renderer::{Regard, Renderer};
use crate::ui::UiState;
use glucose_core::persist::histoire::Auteur;
use glucose_core::store::journal::Provenance;
use glucose_core::types::{Annotation, Viewport};
use tiny_skia::Pixmap;

const TAILLE: (u32, u32) = (900, 600);
const MOTS: &str = "Une phrase assez longue pour remplir sa ligne, puis une autre, et encore une autre, jusqu'à faire un paragraphe.";

/// Elle se tait tant qu'une lettre se reconnaît, dit tout quand Glucose n'en dessine plus, et ne saute jamais entre les deux.
#[test]
fn lumiere_675_elle_monte_sans_saut() {
    for muette in [8.0, 1.5, 1.0, 0.8, 0.5, PLUS_UNE_LETTRE, 0.0] {
        assert_eq!(parole(muette), 0.0, "à {muette}");
    }
    for pleine in [WorldScale::SIMPLIFIED_BELOW, 0.1, 0.01] {
        assert!(parole(pleine) > 0.999, "à {pleine}");
    }
    let mut avant = 0.0;
    for i in 0..=900 {
        let p = parole(1.0 - i as f32 / 1000.0);
        assert!(
            p >= avant && p - avant < 0.01,
            "saut à {i} : {avant} puis {p}"
        );
        avant = p;
    }
}

/// Deux textes, l'un écrit par quelqu'un, l'autre par une IA, vus à cette échelle.
fn deux_mains(echelle: f64) -> Store {
    let mut store = Store::new("lumière");
    let b = store.project.active_board_id.clone();
    let ecrits = store.journal.provenances.entry(b.to_string()).or_default();
    let ia = Auteur::d_un_agent("proteo");
    let elle = Provenance {
        par: ia.en_mots().into_iter().collect(),
        autres: vec![(ia, 1)],
        ..Default::default()
    };
    let lui = Provenance {
        par: vec!["humain".into()],
        ..Default::default()
    };
    ecrits.insert("lui".into(), lui);
    ecrits.insert("elle".into(), elle);
    for (id, x) in [("lui", 0.0), ("elle", 1400.0)] {
        let mut texte = Annotation::text(id, x, 0.0, MOTS);
        if let Annotation::Text { width, height, .. } = &mut texte {
            (*width, *height) = (Some(300.0), Some(160.0));
        }
        store.add_annotation(&b, texte);
    }
    store.clear_selection();
    let vue = Viewport {
        x: 200.0,
        y: 250.0,
        scale: echelle,
    };
    store.set_viewport(&b, vue);
    store
}

const JOUR: i64 = 86_400_000;

/// Ce texte a été écrit à cet instant.
fn dater(store: &mut Store, id: &str, le: i64) {
    let b = store.project.active_board_id.to_string();
    let ecrits = store.journal.provenances.entry(b).or_default();
    ecrits.entry(id.into()).or_default().le = le;
}

/// Ce que Glucose confie à la carte, et l'image qu'elle en fait.
fn rendre(store: &Store, allumee: bool) -> (Lumiere, Option<Pixmap>) {
    let guides = glucose_core::smart_align::SnapGuides::default();
    let neuf = || Pixmap::new(TAILLE.0, TAILLE.1).expect("un pixmap");
    let mut renderer = Renderer::new();
    renderer.theme.texte_nu = true;
    renderer.theme.lumiere_de_loin = allumee;
    let mut une_image = || {
        let (mut dessous, mut dessus) = (neuf(), neuf());
        let confie = renderer.rendre_les_couches(
            &mut dessous.as_mut(),
            &mut dessus.as_mut(),
            store,
            (&mut UiState::new(), Pointer { x: 0.0, y: 0.0 }),
            SceneOverlay::sans_rien(&guides),
            Regard::immobile(),
        );
        (dessous, dessus, confie)
    };
    // Une tuile au moins se relève par image : à la troisième, les deux sont prêtes.
    let _ = (une_image(), une_image());
    let (dessous, dessus, confie) = une_image();
    let image = banc_gpu::carte().and_then(|(peripherique, file)| {
        banc_gpu::composer_les_cinq_temps(
            (&peripherique, &file),
            TAILLE,
            &confie,
            (&dessous, &dessus),
            &|cle| confie.pixels(&renderer, cle),
        )
    });
    (confie.lumiere, image)
}

/// **De loin, on voit qui** : chaude sous celui de quelqu'un, froide et plus faible sous celui d'une IA. De près, ou réglage éteint,
/// rien ne part vers la carte.
#[test]
fn lumiere_675_de_loin_on_voit_qui_a_ecrit() {
    let lignes = |l: &Lumiere| {
        let tuiles: usize = l.monde.tuiles.iter().map(|t| t.elements.len()).sum();
        tuiles + l.encres.len()
    };
    let (pres, _) = rendre(&deux_mains(1.0), true);
    assert_eq!((pres.parole, lignes(&pres)), (0.0, 0), "à la taille réelle");
    let store = deux_mains(0.2);
    let (eteinte, sans) = rendre(&store, false);
    assert_eq!((eteinte.parole, lignes(&eteinte)), (0.0, 0), "éteinte");
    let (lumiere, avec) = rendre(&store, true);
    assert!(lumiere.parole > 0.999 && lignes(&lumiere) >= 4);
    let (Some(sans), Some(avec)) = (sans, avec) else {
        return crate::present::banc_gpu::sans_carte();
    };
    // Juste sous les mots de l'un, puis de l'autre : quatre ou cinq lignes de 3,9 pixels, sous une marge de trois.
    let y = 250 + 3 + 5 * 4 + 6;
    let sous = |image: &Pixmap, x: u32| {
        let p = image.pixel(x, y).expect("dans l'écran");
        [p.red(), p.green(), p.blue()].map(i32::from)
    };
    let (lui, elle) = (sous(&avec, 230), sous(&avec, 510));
    assert!(lui[0] > lui[2] + 8, "chaude : {lui:?}");
    assert!(elle[2] > elle[0] + 3, "froide : {elle:?}");
    assert!(
        lui[0] > elle[2],
        "la sienne est plus forte : {lui:?}, {elle:?}"
    );
    assert_ne!(sous(&sans, 230), lui, "aveugle : la lumière ne change rien");
}

/// **Un texte qu'on glisse garde sa lumière** : ce qu'il éclaire hors de sa tuile est ce qu'elle porterait.
#[test]
fn lumiere_675_hors_de_sa_tuile_la_meme_lumiere() {
    let (mut store, mut renderer) = (deux_mains(0.3), Renderer::new());
    (renderer.theme.texte_nu, renderer.theme.lumiere_de_loin) = (true, true);
    // Écrits à deux jours d'écart : la force doit être la même, elle aussi, dans la tuile et dehors.
    dater(&mut store, "elle", 2 * JOUR);
    let board = store.active_board().expect("un tableau");
    let mut index = glucose_core::quadtree::SpatialHash::new(1000.0);
    index.index_board(board);
    let rangs = glucose_core::quadtree::tous_les_rangs(board);
    let pass = ViewPass {
        board: Some(board),
        vp: store.viewport(),
        visibles: &rangs,
        vues: &[],
        index: &index,
        contournement: None,
        header_h: 0.0,
        densite: 1.0,
    };
    let (kit, mut pavage) = (renderer.kit(), Pavage::default());
    let ecran = [-1e6, -1e6, 1e6, 1e6];
    let temps = std::time::Duration::from_secs(60);
    let lecture = (&[][..], &[][..], None, (&[][..], None));
    pavage.avancer((kit, &store, pass), lecture, (temps, ecran));
    let monde = pavage.encres(&pass.vp, (900.0, 600.0), PORTEE);
    let ailleurs = hors_des_tuiles(&pavage, (&store, kit, pass), (&[], None), None);
    let mut des_tuiles = Vec::new();
    for t in &monde.tuiles {
        let e = monde.vue.echelle as f32;
        let dx = (t.origine.0 * monde.vue.echelle + monde.vue.decalage.0) as f32;
        let dy = (t.origine.1 * monde.vue.echelle + monde.vue.decalage.1) as f32;
        des_tuiles.extend(t.elements.iter().map(|l| {
            let [g, h, d, b] = l.boite;
            let boite = [g * e + dx, h * e + dy, d * e + dx, b * e + dy];
            (boite, l.lumiere)
        }));
    }
    let mut ailleurs: Vec<_> = ailleurs.iter().map(|l| (l.boite, l.lumiere)).collect();
    let rang = |a: &([f32; 4], [f32; 3]), b: &([f32; 4], [f32; 3])| {
        (a.0[0].total_cmp(&b.0[0])).then(a.0[1].total_cmp(&b.0[1]))
    };
    ailleurs.sort_by(rang);
    des_tuiles.sort_by(rang);
    assert!(ailleurs.len() >= 4, "aveugle : {}", ailleurs.len());
    assert_eq!(ailleurs.len(), des_tuiles.len());
    for (a, b) in ailleurs.iter().zip(&des_tuiles) {
        assert_eq!(a.1, b.1, "la même lumière");
        let ecart = (0..4).map(|i| (a.0[i] - b.0[i]).abs()).fold(0.0, f32::max);
        assert!(ecart < 0.01, "à la même place : {a:?}, {b:?}");
    }
}

/// **Un texte juste hors de l'écran éclaire son bord** : sa tuile part vers la carte, tant qu'il est à portée.
#[test]
fn lumiere_675_un_texte_juste_dehors_eclaire_le_bord() {
    let glisse = |x: f64| {
        let mut store = deux_mains(0.3);
        let b = store.project.active_board_id.clone();
        let vue = Viewport {
            x,
            y: 250.0,
            scale: 0.3,
        };
        store.set_viewport(&b, vue);
        store
    };
    // Le bloc de gauche finit à 90 pixels de son coin : le voici 60 pixels dehors, puis bien au-delà de la portée.
    let (proche, _) = rendre(&glisse(-150.0), true);
    let (loin, _) = rendre(&glisse(-600.0), true);
    let a_gauche = |l: &Lumiere| l.monde.tuiles.iter().any(|t| t.origine.0 < 1000.0);
    assert!(a_gauche(&proche), "sa tuile manque");
    assert!(!a_gauche(&loin), "aveugle : elle partirait de toute façon");
}

/// **La force dit quand** (fiche 681) : ce qu'on écrit un autre jour fait baisser ce qui est d'avant, jusque dans une tuile déjà
/// relevée ; un mot de plus le même jour n'en refait aucune.
#[test]
fn quand_681_un_jour_de_plus_refait_les_tuiles_un_mot_de_plus_non() {
    let (mut store, mut renderer) = (deux_mains(0.3), Renderer::new());
    (renderer.theme.texte_nu, renderer.theme.lumiere_de_loin) = (true, true);
    let b = store.project.active_board_id.clone();
    for id in ["lui", "elle"] {
        dater(&mut store, id, 10 * JOUR + JOUR / 2);
    }
    let mut pavage = Pavage::default();
    // La tuile de gauche : sa version, et la lumière de sa première ligne.
    let mut a_gauche = |store: &Store| {
        let board = store.active_board().expect("un tableau");
        let mut index = glucose_core::quadtree::SpatialHash::new(1000.0);
        index.index_board(board);
        let rangs = glucose_core::quadtree::tous_les_rangs(board);
        let pass = ViewPass {
            board: Some(board),
            vp: store.viewport(),
            visibles: &rangs,
            vues: &[],
            index: &index,
            contournement: None,
            header_h: 0.0,
            densite: 1.0,
        };
        let lecture = (&[][..], &[][..], None, (&[][..], None));
        let tout = (std::time::Duration::from_secs(60), [-1e6, -1e6, 1e6, 1e6]);
        pavage.avancer((renderer.kit(), store, pass), lecture, tout);
        let monde = pavage.encres(&pass.vp, (900.0, 600.0), PORTEE);
        let t = (monde.tuiles.iter()).find(|t| t.origine.0 == 0.0);
        let t = t.expect("sa tuile");
        (t.version, t.elements.first().expect("une ligne").lumiere[0])
    };
    let avant = a_gauche(&store);
    let ecrire = |store: &mut Store, id: &str, le: i64| {
        store.add_annotation(&b, Annotation::text(id, 5000.0, 0.0, "neuf"));
        dater(store, id, le);
    };
    ecrire(&mut store, "le meme jour", 10 * JOUR + JOUR / 2 + 1);
    assert_eq!(a_gauche(&store), avant, "la tuile se refait pour rien");
    ecrire(&mut store, "un autre jour", 300 * JOUR + JOUR / 2);
    let apres = a_gauche(&store);
    let part = apres.1 / avant.1;
    assert!((part - 0.75).abs() < 1e-4, "il garde {part} de sa lumière");
}
