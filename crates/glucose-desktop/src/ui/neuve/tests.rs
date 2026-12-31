//! L'interface neuve (fiche 708) : ses mesures sur sept écrans, ses coins à côté du reste, et l'ancienne intacte.

use super::coins::{self, Coin};
use super::rangee::{placer, sous, Geste, Rangee};
use super::*;
use crate::params::{Pointer, SceneOverlay};
use crate::renderer::{Regard, Renderer};
use crate::typography::Face;
use crate::ui::{layout_tabs, Synchro, TABS_HEIGHT};
use glucose_core::types::Viewport;
use tiny_skia::Pixmap;

/// Des écrans en points, et s'ils sont étroits : deux téléphones debout, un couché, des fenêtres de part et d'autre du seuil.
const ECRANS: [((f32, f32), bool); 7] = [
    ((360.0, 800.0), true),
    ((393.0, 873.0), true),
    ((850.0, 393.0), true),
    ((683.0, 900.0), true),
    ((684.0, 900.0), false),
    ((1_090.0, 700.0), false),
    ((1_920.0, 1_080.0), false),
];
const ECHELLES: [f32; 3] = [1.0, 1.5, 2.75];

/// L'interface neuve sur cet écran, en points, à cette échelle ; et l'écran en pixels.
fn allumee((l, h): (f32, f32), s: f32) -> (UiState, Store, Typography, (f32, f32)) {
    let (store, typo) = (Store::new("t"), Typography::new());
    let mut ui = UiState::new();
    ui.scale_factor = s;
    ui.neuve = Some(Neuve {
        nom: "Un week-end à la mer".into(),
        ..Default::default()
    });
    let ecran = (l * s, h * s);
    decider(&mut ui, &typo, &store, ecran);
    (ui, store, typo, ecran)
}

fn la_rangee(ui: &UiState, store: &Store, ecran: (f32, f32)) -> Rangee {
    placer(store, ui, ecran).expect("la rangée")
}

fn se_touchent(a: Boite, b: Boite) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

#[test]
fn neuve_708_six_cases_au_doigt_sur_sept_ecrans() {
    for (points, etroite) in ECRANS {
        for s in ECHELLES {
            let (ui, store, typo, ecran) = allumee(points, s);
            let r = la_rangee(&ui, &store, ecran);
            assert_eq!(r.etroite, etroite, "{points:?} à {s}");
            assert_eq!(r.cases.len(), 6);
            let (px, py, pw, ph) = r.plaque;
            assert!(px >= 0.0 && px + pw <= ecran.0 + 0.01 && py + ph <= ecran.1 + 0.01);
            for (i, c) in r.cases.iter().enumerate() {
                let (x, y, w, h) = c.boite;
                let doigt = crate::theme::CIBLE_DU_DOIGT * s;
                assert!(w >= doigt && h >= doigt, "{} : {w} × {h}", c.mot);
                let corps = if etroite { 11.0 } else { 15.0 } * s;
                let mot = typo.measure_text(c.mot, corps, Face::Regular).0;
                assert!(
                    (w - mot) / 2.0 >= 2.0 * s,
                    "« {} » touche ses bords, {points:?}",
                    c.mot
                );
                assert_eq!(sous(&r, (x + w / 2.0, y + h / 2.0)), Some(Some(i)));
                let apres = r.cases.get(i + 1).map_or(f32::MAX, |c| c.boite.0);
                assert!(x + w <= apres + 0.01);
            }
            assert_eq!(
                sous(&r, (ecran.0 / 2.0, py - 1.0)),
                None,
                "au-dessus, c'est la feuille"
            );
        }
    }
}

/// La minicarte garde son coin quand la plaque lui laisse la place, monte sinon, et n'est jamais dessous.
#[test]
fn neuve_708_la_minicarte_n_est_jamais_sous_la_rangee() {
    for (points, etroite) in ECRANS.into_iter().chain([((1_089.0, 700.0), false)]) {
        for s in ECHELLES {
            let (ui, store, _, ecran) = allumee(points, s);
            let r = la_rangee(&ui, &store, ecran);
            let carte = crate::ui::minimap::place(ui.ecran_visible(ecran), s).expect("la carte");
            let ombre = if etroite { 0.0 } else { rangee::OMBRE * s };
            let (x, y, w, h) = r.plaque;
            let lueur = (x - ombre, y, w + 2.0 * ombre, h);
            assert!(
                !se_touchent(lueur, carte),
                "{points:?} à {s} : {lueur:?} {carte:?}"
            );
            let en_bas = carte.1 + carte.3 > ecran.1 - 13.0 * s;
            assert_eq!(en_bas, points.0 >= 1_090.0, "{points:?} à {s}");
        }
    }
}

/// Ce qui se pose en bas se pose au-dessus d'elle ; la frise, dessous ; le clavier du téléphone la chasse.
#[test]
fn neuve_708_le_bas_de_l_ecran_commence_au_dessus_d_elle() {
    let (mut ui, store, _, ecran) = allumee((393.0, 873.0), 2.0);
    ui.marges.bas = 48.0;
    let r = la_rangee(&ui, &store, ecran);
    assert_eq!(ui.ecran_visible(ecran).h, r.plaque.1);
    assert_eq!(
        r.plaque.1 + r.plaque.3,
        ecran.1,
        "sa couleur descend sous la barre du système"
    );
    let c = r.cases[0].boite;
    assert_eq!(c.1 + c.3, ecran.1 - 48.0, "ses mots, non");
    ui.marges.clavier = 600.0;
    assert_eq!(placer(&store, &ui, ecran), None);
    ui.marges.clavier = 0.0;
    ui.zen = true;
    assert_eq!((placer(&store, &ui, ecran), ui.sous()), (None, 48.0));
}

/// Le nom, les onglets, la mise à jour, le témoin et « Partager » : rien ne se recouvre, sur aucun écran.
#[test]
fn neuve_708_les_coins_ne_couvrent_rien() {
    for (points, etroite) in ECRANS {
        for synchro in [None, Some(Synchro::Reliee), Some(Synchro::Coupee(12))] {
            for combien in [1, 2, 5] {
                let (mut ui, mut store, typo, ecran) = allumee(points, 2.0);
                for n in 1..combien {
                    store.add_board(format!("Un tableau de plus, le {n}"));
                }
                ui.synchro = synchro;
                let c = coins::placer(&ui, &typo, ecran.0).expect("les coins");
                let (nom, boite, _) = c.nom.clone().expect("le nom");
                assert!(
                    nom.chars().count() > 4,
                    "{points:?} {synchro:?} : « {nom} »"
                );
                let onglets = layout_tabs(&store, &ui, &typo, ecran.0);
                assert_eq!(onglets.is_empty(), etroite || combien == 1);
                let bord = crate::ui::onglets::bord_du_temoin(&store, &ui, &typo, ecran.0);
                assert!(
                    bord <= c.fin && boite.2 <= bord + 0.01,
                    "{points:?} {synchro:?}"
                );
                for o in &onglets {
                    assert!(o.x >= boite.2 && o.x + o.width <= bord + 0.01, "{o:?}");
                }
                assert_eq!(coins::sous(&c, (boite.2 / 2.0, 10.0)), Some(Coin::Nom));
                assert_eq!(coins::sous(&c, (c.fin + 5.0, 10.0)), Some(Coin::Partager));
                assert_eq!(coins::sous(&c, (boite.2 + 1.0, 10.0)), None);
            }
        }
    }
}

/// Sous Windows, « Partager » laisse leur place aux boutons de la fenêtre, et les deux coins attendent un clic.
#[test]
fn neuve_708_les_coins_et_la_fenetre() {
    for (points, _) in ECRANS {
        let (mut ui, store, typo, ecran) = allumee(points, 1.0);
        ui.cadre_maison = true;
        let c = coins::placer(&ui, &typo, ecran.0).expect("les coins");
        for (bouton, [x, y, w, h]) in crate::ui::cadre::boutons(&ui, ecran.0) {
            assert!(!se_touchent(c.partager, (x, y, w, h)), "{bouton:?}");
        }
        let barre = crate::ui::bande::la_barre(ecran.0, &ui, &typo, 0);
        let onglets = layout_tabs(&store, &ui, &typo, ecran.0);
        let zones = crate::ui::bande::les_zones((&ui, &typo), ecran.0, &barre, (&onglets, None));
        assert_eq!(zones.bande, ui.header_height() as i32);
        for (x, _, w, _) in [c.nom.expect("le nom").1, c.partager] {
            let milieu = (x + w / 2.0) as i32;
            let tenu = |z: &&[i32; 4]| z[0] <= milieu && milieu < z[0] + z[2] && z[1] <= 10;
            assert!(zones.tenus.iter().find(tenu).is_some(), "{points:?}");
        }
    }
}

/// Étroite, un nom qu'on tape prend la place de celui du document.
#[test]
fn neuve_708_un_tableau_se_renomme_meme_sans_onglet() {
    for (points, etroite) in ECRANS {
        let (mut ui, store, typo, ecran) = allumee(points, 2.0);
        assert!(layout_tabs(&store, &ui, &typo, ecran.0).is_empty());
        let id = store.project.active_board_id.clone();
        ui.onglets.renomme = Some((id.clone(), Default::default()));
        let coins = coins::placer(&ui, &typo, ecran.0).expect("les coins");
        assert_eq!(coins.nom.is_none(), etroite);
        let onglets = layout_tabs(&store, &ui, &typo, ecran.0);
        assert_eq!(onglets[0].board_id, id);
        assert!(onglets[0].x >= coins.debut && onglets[0].x + onglets[0].width <= coins.fin);
    }
}

fn image(ui: &mut UiState, store: &Store, (l, h): (f32, f32)) -> Pixmap {
    let mut image = Pixmap::new(l as u32, h as u32).expect("une image");
    let guides = glucose_core::smart_align::SnapGuides::default();
    Renderer::new().render(
        &mut image.as_mut(),
        store,
        ui,
        SceneOverlay::sans_rien(&guides),
        Pointer { x: -1.0, y: -1.0 },
        Regard::immobile(),
    );
    image
}

/// **Éteinte, pas un pixel ne change** : l'ancienne, avant et après l'avoir allumée, avec les mêmes tampons gardés.
#[test]
fn neuve_708_eteinte_l_ancienne_est_intacte() {
    for (points, etroite) in [((900.0, 600.0), false), ((393.0, 700.0), true)] {
        let (neuve, store, _, ecran) = allumee(points, 1.0);
        let mut ui = UiState::new();
        ui.synchro = Some(Synchro::Reliee);
        let avant = image(&mut ui, &store, ecran);
        assert_eq!(ui.rail.actif, etroite);
        let haut = ui.header_height();
        ui.neuve = neuve.neuve;
        let pendant = image(&mut ui, &store, ecran);
        assert!(pendant.data() != avant.data(), "allumée, elle se voit");
        let attendu = if etroite { HAUT_ETROIT } else { TABS_HEIGHT };
        assert_eq!(ui.header_height(), attendu);
        ui.neuve = None;
        let apres = image(&mut ui, &store, ecran);
        assert_eq!(ui.header_height(), haut);
        assert!(
            apres.data() == avant.data(),
            "l'ancienne a changé, {points:?}"
        );
    }
}

/// La rangée ne se redessine que si une case change : ni la vue ni une image de plus ne la refont.
#[test]
fn neuve_708_la_rangee_se_garde() {
    let (mut ui, mut store, _, ecran) = allumee((900.0, 600.0), 1.0);
    let dessins = |ui: &UiState| {
        let n = ui.neuve.as_ref().and_then(|n| n.cache.as_ref());
        n.expect("un dessin").dessins
    };
    let premiere = image(&mut ui, &store, ecran);
    let tableau = store.project.active_board_id.clone();
    let mut vue = store.viewport();
    vue.x += 30.0;
    store.set_viewport(&tableau, vue);
    image(&mut ui, &store, ecran);
    assert_eq!(dessins(&ui), 1);
    let change: [fn(&mut UiState); 3] = [
        |ui| ui.active_tool = crate::ui::ActiveTool::Text,
        |ui| ui.neuve.as_mut().expect("allumée").survol = Some(2),
        |ui| ui.neuve.as_mut().expect("allumée").defaire = true,
    ];
    for (i, geste) in change.into_iter().enumerate() {
        geste(&mut ui);
        let ici = image(&mut ui, &store, ecran);
        assert_eq!(dessins(&ui), i as u64 + 2);
        assert!(ici.data() != premiere.data());
    }
}

/// Qui ne fait que regarder voit pâlir les quatre du milieu ; chercher reste.
#[test]
fn neuve_708_un_lecteur_ne_peut_que_chercher() {
    let (mut ui, store, _, ecran) = allumee((900.0, 600.0), 1.0);
    let eteintes = |ui: &UiState| -> Vec<bool> {
        let r = la_rangee(ui, &store, ecran);
        r.cases.iter().map(|c| c.eteinte).collect()
    };
    assert_eq!(eteintes(&ui), [true, false, false, false, false, false]);
    ui.neuve.as_mut().expect("allumée").defaire = true;
    assert!(!eteintes(&ui)[0]);
    ui.synchro = Some(Synchro::Regarde);
    assert_eq!(eteintes(&ui), [false, true, true, true, true, false]);
    let r = la_rangee(&ui, &store, ecran);
    assert!(
        matches!(r.cases[4].geste, Geste::Barre(_)),
        "rien ne s'entoure"
    );
    (ui.synchro, ui.au_passe) = (None, true);
    assert_eq!(eteintes(&ui), [true, true, true, true, true, false]);
}

/// **Sur une feuille vide, la bande ne se voit pas** : hors de ses mots, ses pixels sont ceux de la feuille, à trois échelles et
/// à un quart de pixel de glissé.
#[test]
fn neuve_708_la_bande_est_la_feuille() {
    for (echelle, x, y) in [(1.0, 0.0, 0.0), (0.6, 13.25, 7.5), (2.3, -31.75, 5.25)] {
        let (mut ui, mut store, typo, ecran) = allumee((900.0, 600.0), 1.0);
        let tableau = store.project.active_board_id.clone();
        let vue = Viewport {
            x,
            y,
            scale: echelle,
        };
        store.set_viewport(&tableau, vue);
        let avec = image(&mut ui, &store, ecran);
        let coins = coins::placer(&ui, &typo, ecran.0).expect("les coins");
        ui.zen = true;
        let sans = image(&mut ui, &store, ecran);
        // Glissée d'un demi-pas, la bande gardée d'avant ne vaut plus rien.
        ui.zen = false;
        let glissee = Viewport {
            x: x + 11.0,
            y: y + 6.0,
            ..vue
        };
        store.set_viewport(&tableau, glissee);
        let suivante = image(&mut ui, &store, ecran);
        let neuve = image(&mut allumee((900.0, 600.0), 1.0).0, &store, ecran);
        assert!(suivante.data() == neuve.data(), "la grille reste sur place");
        let (gauche, droite) = (coins.debut.ceil() as u32, coins.fin as u32);
        let mut points = 0;
        for py in 0..60 {
            for px in gauche..droite.min(800) {
                let (a, b) = (avec.pixel(px, py), sans.pixel(px, py));
                assert_eq!(a, b, "({px}, {py}) à {echelle}");
                points += usize::from(a != avec.pixel(gauche, 0));
            }
        }
        assert!(points > 40, "la grille se voit : {points}");
    }
}
