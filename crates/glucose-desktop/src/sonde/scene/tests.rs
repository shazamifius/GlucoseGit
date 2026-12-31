//! La sonde de la scène (fiche 281) : le cadre qui change dit tout ; un nœud changé, choisi,
//! retiré, ou une flèche dont un bout est choisi, salissent leur seule place.

use super::{SondeDeLaScene, Vue};
use crate::app::GlucoseApp;
use crate::params::SceneOverlay;
use crate::renderer::Regard;
use crate::salissure::Salissure;
use glucose_core::geometry::Rect;
use glucose_core::types::{Annotation, Viewport};

const FENETRE: (u32, u32) = (1440, 900);

/// Deux textes et une flèche de l'un à l'autre ; la vue sans décalage ni zoom, rien de choisi.
fn application() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    app.ui.current_toast = None;
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.viewport = Viewport {
            x: 0.0,
            y: 0.0,
            scale: 1.0,
        };
    }
    app.store
        .add_annotation(&board, Annotation::text("a", 100.0, 300.0, "un"));
    app.store
        .add_annotation(&board, Annotation::text("b", 900.0, 300.0, "deux"));
    let mut fleche = Annotation::arrow("f", 200.0, 320.0, 900.0, 320.0);
    if let Annotation::Arrow {
        source_id,
        target_id,
        ..
    } = &mut fleche
    {
        *source_id = Some("a".into());
        *target_id = Some("b".into());
    }
    app.store.add_annotation(&board, fleche);
    app.store.clear_selection();
    app
}

/// Ce que la sonde dit de cette image.
fn sonder(app: &mut GlucoseApp, sonde: &mut SondeDeLaScene) -> Salissure {
    let guides = app.active_guides.clone();
    let overlay = SceneOverlay::sans_rien(&guides);
    let vue = Vue::de((&app.store, &app.ui, &overlay), FENETRE, Regard::immobile());
    sonde.comparer(&mut app.renderer, vue)
}

/// La sonde a vu l'image telle qu'elle est : la suivante, sans geste, ne salit rien.
fn sonde_au_repos(app: &mut GlucoseApp) -> SondeDeLaScene {
    let mut sonde = SondeDeLaScene::default();
    assert_eq!(
        sonder(app, &mut sonde),
        Salissure::Tout,
        "la première image n'a rien à qui se comparer"
    );
    assert_eq!(sonder(app, &mut sonde), Salissure::Rien, "rien n'a changé");
    sonde
}

fn zones(s: Salissure) -> Vec<Rect> {
    match s {
        Salissure::Zones(z) => z,
        autre => panic!("des zones attendues : {autre:?}"),
    }
}

/// Une zone passe-t-elle à moins de 8 unités de `(x, y)` ? Le tracé d'une flèche droite n'a
/// pas d'épaisseur (son encre est un trait), et son routage le décale de quelques unités.
fn couvre(zones: &[Rect], (x, y): (f64, f64)) -> bool {
    let pres = |z: &&Rect| {
        let dx = (z.left - x).max(x - (z.left + z.width)).max(0.0);
        let dy = (z.top - y).max(y - (z.top + z.height)).max(0.0);
        dx.max(dy) < 8.0
    };
    zones.iter().any(|z| pres(&z))
}

#[test]
fn le_cadre_qui_change_repeint_tout() {
    let mut app = application();
    let mut sonde = sonde_au_repos(&mut app);
    let board = app.store.project.active_board_id.clone();
    // Une fraction de pixel : la phase de chaque nœud change (des pixels entiers se décalent, fiche
    // 282).
    let vp = Viewport {
        x: 40.5,
        y: 0.0,
        scale: 1.0,
    };
    app.store.set_viewport(&board, vp);
    assert_eq!(sonder(&mut app, &mut sonde), Salissure::Tout);
    assert_eq!(sonder(&mut app, &mut sonde), Salissure::Rien);
    // Un domaine recoloré teinte tout ce qui le porte : le cadre change.
    app.store.project.domains.push(glucose_core::types::Domain {
        id: "d".into(),
        name: "eau".into(),
        color: "#3080ff".into(),
        icon: String::new(),
        defini_a: 0,
    });
    assert_eq!(sonder(&mut app, &mut sonde), Salissure::Tout, "un domaine");
}

#[test]
fn un_texte_change_salit_sa_seule_place() {
    let mut app = application();
    let mut sonde = sonde_au_repos(&mut app);
    if let Some(b) = app.store.active_board_mut() {
        for a in &mut b.annotations {
            if let Annotation::Text { id, text, .. } = a {
                if id == "b" {
                    *text = "deux, récrit".into();
                }
            }
        }
    }
    let z = zones(sonder(&mut app, &mut sonde));
    assert!(couvre(&z, (905.0, 305.0)), "le texte récrit : {z:?}");
    assert!(
        !couvre(&z, (105.0, 305.0)),
        "l'autre texte n'a pas changé : {z:?}"
    );
}

#[test]
fn choisir_un_texte_allume_sa_fleche() {
    // Le texte choisi change d'allure, et la flèche dont il est un bout s'allume (en_lumiere) :
    // les deux salissent leur place — l'autre texte, non.
    let mut app = application();
    let mut sonde = sonde_au_repos(&mut app);
    app.store.select_annotation("a".into(), false);
    let z = zones(sonder(&mut app, &mut sonde));
    assert!(couvre(&z, (105.0, 305.0)), "le texte choisi : {z:?}");
    assert!(
        couvre(&z, (550.0, 320.0)),
        "la flèche dont un bout est choisi : {z:?}"
    );
    assert!(
        !couvre(&z, (1000.0, 320.0)),
        "l'autre bout n'a pas changé : {z:?}"
    );
}

#[test]
fn un_texte_retire_salit_sa_place_d_avant() {
    let mut app = application();
    let mut sonde = sonde_au_repos(&mut app);
    let board = app.store.project.active_board_id.clone();
    app.store.remove_annotations(&board, &["b"]);
    let z = zones(sonder(&mut app, &mut sonde));
    assert!(
        couvre(&z, (905.0, 305.0)),
        "la place du texte retiré : {z:?}"
    );
}

#[test]
fn le_rectangle_elastique_salit_sa_place() {
    let mut app = application();
    let mut sonde = sonde_au_repos(&mut app);
    let guides = app.active_guides.clone();
    let overlay = SceneOverlay {
        selection_box: Some((400.0, 500.0, 600.0, 700.0)),
        ..SceneOverlay::sans_rien(&guides)
    };
    let vue = Vue::de((&app.store, &app.ui, &overlay), FENETRE, Regard::immobile());
    let z = zones(sonde.comparer(&mut app.renderer, vue));
    assert!(couvre(&z, (500.0, 600.0)), "le rectangle tracé : {z:?}");
    // Le rectangle lâché disparaît : sa place d'avant se salit.
    let z = zones(sonder(&mut app, &mut sonde));
    assert!(couvre(&z, (500.0, 600.0)), "le rectangle lâché : {z:?}");
}

/// **TITRE-1 — une membrane qui bouge salit aussi son nom**, posé au-dessus de son bord : la
/// place d'un nœud est son encre, pas sa boîte (fiche 281 ; l'épreuve du glisser d'avant la
/// fiche 281 lisait la salissure que le glisser déclarait).
#[test]
fn titre_1_une_membrane_qui_bouge_salit_son_titre() {
    let mut app = application();
    let board = app.store.project.active_board_id.clone();
    let mut m = Annotation::membrane("M", 300.0, 500.0, 600.0, 300.0);
    if let Annotation::Membrane { text, .. } = &mut m {
        *text = Some("Eau".to_string());
    }
    app.store.add_annotation(&board, m);
    let haut_du_titre = 500.0 - glucose_core::membrane_titre::elevation(600.0, 300.0);
    assert!(
        haut_du_titre < 495.0,
        "le titre dépasse le bord : {haut_du_titre}"
    );
    let mut sonde = sonde_au_repos(&mut app);
    app.store.select_annotation("M".into(), false);
    let _ = sonder(&mut app, &mut sonde);
    app.store.glisser_la_selection(&board, (10.0, 0.0));
    let z = zones(sonder(&mut app, &mut sonde));
    assert!(
        z.iter().any(|z| z.top <= haut_du_titre + 1e-9),
        "le titre est sali : {z:?}"
    );
}

/// **ANCRE-1 — une flèche se repeint là où on la voit**, pas là où le document garde sa copie : glissée avec un texte qui
/// n'est pas un de ses bouts, sa copie part au loin, et son tracé reste.
#[test]
fn ancre_1_une_fleche_se_repeint_la_ou_on_la_voit() {
    let mut app = application();
    let board = app.store.project.active_board_id.clone();
    let c = Annotation::text("c", 100.0, 700.0, "trois");
    app.store.add_annotation(&board, c);
    app.store.select_annotation("f".into(), false);
    app.store.select_annotation("c".into(), true);
    app.store.glisser_la_selection(&board, (0.0, 5000.0));
    app.store.clear_selection();
    let trace = (550.0, 320.0);
    let copie =
        (app.store.active_board()).and_then(|b| b.annotations.iter().find(|a| a.id() == "f"));
    let copie = copie.expect("la flèche").encre();
    assert!(!couvre(&[copie], trace), "la copie est partie : {copie:?}");
    let mut sonde = sonde_au_repos(&mut app);
    app.store.select_annotation("a".into(), false);
    let z = zones(sonder(&mut app, &mut sonde));
    assert!(couvre(&z, trace), "la flèche s'allume : {z:?}");
}

/// **LIEN-4 — la souris qui s'approche d'un lien le rallume** (fiche 281) : douze liens à l'écran
/// pâlissent ; la main près du premier, seul lui se repeint.
#[test]
fn lien_4_la_souris_qui_s_approche_salit_le_lien() {
    let mut app = application();
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
    }
    for i in 0..12 {
        let y = 60.0 + 60.0 * f64::from(i);
        let (a, b, f) = (format!("a{i}"), format!("b{i}"), format!("f{i}"));
        app.store
            .add_annotation(&board, Annotation::text(a.as_str(), 100.0, y, "un"));
        app.store
            .add_annotation(&board, Annotation::text(b.as_str(), 1000.0, y, "deux"));
        let mut fleche = Annotation::arrow(f.as_str(), 340.0, y + 20.0, 1000.0, y + 20.0);
        if let Annotation::Arrow {
            source_id,
            target_id,
            ..
        } = &mut fleche
        {
            (*source_id, *target_id) = (Some(a), Some(b));
        }
        app.store.add_annotation(&board, fleche);
    }
    let guides = app.active_guides.clone();
    let mut sonde = SondeDeLaScene::default();
    let mut avec = |app: &mut GlucoseApp, souris| {
        let overlay = SceneOverlay {
            souris,
            ..SceneOverlay::sans_rien(&guides)
        };
        let vue = Vue::de((&app.store, &app.ui, &overlay), FENETRE, Regard::immobile());
        sonde.comparer(&mut app.renderer, vue)
    };
    let loin = Some((1400.0, 880.0));
    let _ = avec(&mut app, loin);
    assert_eq!(avec(&mut app, loin), Salissure::Rien, "rien n'a changé");
    // La proximité se mesure aux nœuds que le lien relie : la main au bord du premier.
    let z = zones(avec(&mut app, Some((350.0, 75.0))));
    assert!(
        couvre(&z, (660.0, 80.0)),
        "le lien que la main approche : {z:?}"
    );
    assert!(
        !couvre(&z, (660.0, 740.0)),
        "un lien loin de la main : {z:?}"
    );
}

/// **Ce qui vient d'ailleurs** (fiche 281) : le curseur d'un participant et une image qui arrive
/// salissent leur place quand ils paraissent, bougent ou s'en vont — sans que personne le déclare.
#[test]
fn le_curseur_d_un_participant_et_une_arrivee_salissent_leur_place() {
    use crate::params::{Arrivage, CurseurDuPair};
    let mut app = application();
    let mut sonde = sonde_au_repos(&mut app);
    let guides = app.active_guides.clone();
    let curseur = |x| CurseurDuPair {
        monde: (x, 600.0),
        couleur: [200, 40, 40],
        nom: "Lina".into(),
    };
    let arrivage = Arrivage {
        numero: 1,
        monde: (300.0, 700.0),
        lien: None,
        hote: "exemple.org".into(),
    };
    let mut avec = |app: &mut GlucoseApp, curseurs: &[CurseurDuPair], arrivages: &[Arrivage]| {
        let overlay = SceneOverlay {
            curseurs,
            arrivages,
            ..SceneOverlay::sans_rien(&guides)
        };
        let vue = Vue::de((&app.store, &app.ui, &overlay), FENETRE, Regard::immobile());
        sonde.comparer(&mut app.renderer, vue)
    };
    let z = zones(avec(
        &mut app,
        &[curseur(700.0)],
        std::slice::from_ref(&arrivage),
    ));
    assert!(couvre(&z, (705.0, 605.0)), "le curseur paraît : {z:?}");
    assert!(couvre(&z, (300.0, 700.0)), "l'image qui arrive : {z:?}");
    let z = zones(avec(&mut app, &[curseur(760.0)], &[]));
    assert!(couvre(&z, (705.0, 605.0)), "sa place d'avant : {z:?}");
    assert!(couvre(&z, (765.0, 605.0)), "sa place nouvelle : {z:?}");
    assert!(couvre(&z, (300.0, 700.0)), "l'arrivée finie : {z:?}");
}

/// L'avis de l'IA sur le texte `a` : une teinte, et cette sûreté.
fn avis_sur_a(app: &mut GlucoseApp, surete: f32) {
    let avis = [(
        "a".to_string(),
        crate::parente::AvisDUnNoeud {
            famille: Some(0),
            teinte: Some(1.0),
            surete,
            parent: None,
        },
    )]
    .into_iter()
    .collect();
    app.renderer.sens_des_textes.poser(&avis);
}

/// **Un avis recalculé qui dérive d'un cheveu ne salit rien** (fiche 281) : la sonde compare la
/// lueur comme le halo la peint, en niveaux d'écran ; une sûreté qui change l'opacité, si.
#[test]
fn bug_50_un_avis_qui_derive_d_un_cheveu_ne_salit_rien() {
    let mut app = application();
    avis_sur_a(&mut app, 0.8);
    let mut sonde = sonde_au_repos(&mut app);
    avis_sur_a(&mut app, 0.8 + 1e-5);
    assert_eq!(sonder(&mut app, &mut sonde), Salissure::Rien, "un cheveu");
    avis_sur_a(&mut app, 0.3);
    let z = zones(sonder(&mut app, &mut sonde));
    assert!(couvre(&z, (105.0, 305.0)), "une lueur qui pâlit : {z:?}");
    assert!(!couvre(&z, (905.0, 305.0)), "l'autre texte : {z:?}");
}

/// **🐞 57 — la sonde voit un nœud où il se voit, pas où il est** : à chaque image d'une glissade,
/// la place d'avant et celle d'après sont sales ; l'image d'arrivée salit encore la dernière place
/// vue, que le document ne dit pas.
#[test]
fn une_glissade_salit_la_place_vue_d_avant_et_d_apres() {
    let mut app = application();
    let mut sonde = sonde_au_repos(&mut app);
    // « a » est vraiment en (100, 300) ; il se voyait en (100, 100).
    app.renderer
        .glissements
        .declarer("a", (100.0, 100.0), (100.0, 300.0), 0.0);
    app.renderer.horloge_ms = Some(0.0);
    let au_depart = zones(sonder(&mut app, &mut sonde));
    assert!(
        couvre(&au_depart, (110.0, 110.0)),
        "sa place vue, au départ"
    );
    assert!(
        couvre(&au_depart, (110.0, 310.0)),
        "sa place vraie, d'avant"
    );
    // Mi-course, puis l'arrivée : la place vue d'avant se salit chaque fois.
    app.renderer.horloge_ms = Some(100.0);
    let milieu = zones(sonder(&mut app, &mut sonde));
    assert!(couvre(&milieu, (110.0, 110.0)), "la place vue d'avant");
    app.renderer.glissements.demande_une_image(1000.0);
    app.renderer.horloge_ms = Some(1000.0);
    let arrivee = zones(sonder(&mut app, &mut sonde));
    assert!(
        couvre(&arrivee, (110.0, 310.0)),
        "sa place vraie, d'arrivée"
    );
    assert_eq!(sonder(&mut app, &mut sonde), Salissure::Rien);
}

/// **🐞 191 : écrire contre le bord droit ne repeint pas tout à chaque lettre** (fiche 434). La
/// ligne qu'on écrit reste en vue (SUIVRE-1) : la vue glisse à chaque lettre qui passe le bord.
/// Si elle glisse d'une fraction de pixel, la phase de chaque nœud change, et tout se repeint ;
/// d'un nombre entier de pixels, l'image d'avant glisse et seule la bande découverte se repeint
/// (fiche 282).
#[test]
fn bug_191_ecrire_contre_le_bord_ne_repeint_pas_tout() {
    use crate::interactions::text_edit::keys::Command;
    let mut app = application();
    let board = app.store.project.active_board_id.clone();
    let mut t = Annotation::text("t", 1150.0, 500.0, "Un");
    if let Annotation::Text { width, height, .. } = &mut t {
        (*width, *height) = (Some(2000.0), Some(60.0));
    }
    app.store.add_annotation(&board, t);
    app.start_text_edit("t".into(), "Un".into());
    let mut sonde = sonde_au_repos(&mut app);
    let (mut glisse, mut tout) = (0, 0);
    for c in "une phrase qui passe le bord droit, lettre après lettre".chars() {
        let avant = app.store.active_board().expect("un tableau").viewport;
        app.apply_text_command(Command::Insert(c.to_string()), false);
        let apres = app.store.active_board().expect("un tableau").viewport;
        let s = sonder(&mut app, &mut sonde);
        if apres != avant {
            glisse += 1;
            tout += usize::from(s == Salissure::Tout);
        }
    }
    eprintln!("bogue 191 : la vue a glissé {glisse} fois, dont {tout} repeintes en entier");
    assert!(glisse > 10, "l'envers : la vue suit la ligne ({glisse})");
    assert_eq!(tout, 0, "{tout} lettres sur {glisse} ont tout repeint");
}

/// Le texte « a », long et serré au-dessus d'une photo verrouillée, et une flèche qui vise sa
/// dernière ligne : ce qu'il montre dépasse sa boîte enregistrée, et le reste défile.
fn application_au_texte_serre() -> GlucoseApp {
    let mut app = application();
    let board = app.store.project.active_board_id.clone();
    let corps: Vec<String> = (1..=30).map(|i| format!("ligne {i}")).collect();
    let texte = corps.join("\n\n");
    let debut = texte.find("ligne 30").expect("la dernière ligne");
    let ancre = glucose_core::text_anchors::create_anchor(&texte, debut, debut + 8);
    let b = app.store.active_board_mut().expect("un tableau");
    for ann in &mut b.annotations {
        match ann {
            Annotation::Text { id, text, .. } if id == "a" => text.clone_from(&texte),
            Annotation::Arrow {
                source_text_sel, ..
            } => {
                let ancres = ancre.iter().cloned().collect();
                *source_text_sel = Some(glucose_core::types::TextSelection::Anchors(ancres));
            }
            _ => {}
        }
    }
    let mut mur = glucose_core::types::BoardImage::new("bas", 200.0, 750.0, 400.0, 100.0);
    mur.locked = true;
    app.store.add_image(&board, mur);
    app.store.clear_selection();
    app
}

/// **Un texte serré qui défile salit tout ce qu'il montre, et la flèche qui vise sa ligne**
/// (🐞 214, fiche 450) : ni le document, ni la vue n'ont changé, sa fenêtre seule.
#[test]
fn bug_214_un_texte_qui_defile_se_repeint() {
    let mut app = application_au_texte_serre();
    let mut sonde = sonde_au_repos(&mut app);
    let ann = (app.store.active_board()).and_then(|b| b.annotation("a").cloned());
    let ann = ann.expect("le texte");
    let boite = ann.rect().expect("sa boîte");
    let f = (app.renderer.mise_en_place(&ann, None).expect("un texte")).fenetre;
    let bas = boite.top + 300.0;
    assert!(
        f.coupee() && bas > boite.bottom(),
        "le cas n'est pas exercé"
    );
    let trace = |app: &GlucoseApp| {
        let fleche = (app.store.active_board()).and_then(|b| b.annotation("f").cloned());
        let noeuds = (app.renderer).noeuds_du_rendu(app.store.active_board().expect("un tableau"));
        glucose_core::arrow::path_with(&fleche.expect("la flèche"), noeuds).expect("un chemin")
    };
    let avant = trace(&app);
    (app.renderer.defilement).montrer("a", f, f.defilee(f.lignes as isize));
    let apres = trace(&app);
    assert!(
        avant[0] != apres[0],
        "la flèche a suivi sa ligne : {avant:?}"
    );
    let zones = zones(sonder(&mut app, &mut sonde));
    assert!(
        couvre(&zones, (boite.left + 20.0, bas)),
        "le bas montré : {zones:?}"
    );
    assert!(
        couvre(&zones, avant[0]) && couvre(&zones, apres[0]),
        "{zones:?}"
    );
    assert_eq!(sonder(&mut app, &mut sonde), Salissure::Rien);
}

/// **Une photo qu'on glisse sous le bord d'un texte nu le repeint en entier** (fiche 676) : son papier revient partout, pas
/// seulement sous la photo.
#[test]
fn texte_nu_676_ce_qu_on_glisse_dessous_repeint_le_texte() {
    let mut app = application();
    let board = app.store.project.active_board_id.clone();
    let mut t = Annotation::text("t", 300.0, 500.0, "Un");
    if let Annotation::Text { width, height, .. } = &mut t {
        (*width, *height) = (Some(400.0), Some(100.0));
    }
    app.store.add_annotation(&board, t);
    let photo = glucose_core::types::BoardImage::new("p", 1200.0, 700.0, 100.0, 60.0);
    app.store.add_image(&board, photo);
    app.store.clear_selection();
    app.renderer.theme.texte_nu = true;
    let mut sonde = sonde_au_repos(&mut app);
    app.store
        .update_image(&board, "p", |i| (i.x, i.y) = (270.0, 550.0));
    let zones = zones(sonder(&mut app, &mut sonde));
    assert!(couvre(&zones, (690.0, 550.0)), "l'autre bout : {zones:?}");
    assert_eq!(sonder(&mut app, &mut sonde), Salissure::Rien);
}

/// **Un « + » qui paraît, puis s'en va, se repeint à sa place** (fiche 666), hors de la boîte du nœud choisi.
#[test]
fn plus_666_un_plus_salit_sa_place() {
    let mut app = application();
    let mut sonde = sonde_au_repos(&mut app);
    let bord = (500.0, 600.0);
    app.ui.plus = vec![glucose_core::plus::Plus {
        cote: glucose_core::plus::Cote::Droite,
        bord,
        centre: (536.0, 600.0),
    }];
    assert!(
        couvre(&zones(sonder(&mut app, &mut sonde)), (536.0, 600.0)),
        "il paraît"
    );
    assert_eq!(sonder(&mut app, &mut sonde), Salissure::Rien);
    app.ui.plus.clear();
    assert!(
        couvre(&zones(sonder(&mut app, &mut sonde)), (536.0, 600.0)),
        "il s'en va"
    );
}
