//! **🐞 177 — une flèche démesurée se dessine dans ce que l'écran demande** ; une flèche vue en
//! entier, comme avant.

use super::*;
use crate::renderer::scale::WorldScale;
use glucose_core::arrow::trace::{aplatir, morceaux, quart_de_pixel};
use glucose_core::types::Viewport;

const ECRAN: (f32, f32) = (1200.0, 800.0);
const ECRAN_DU_CHEMIN: (f32, f32) = (640.0, 400.0);

/// Le cadre que le dessin regarde : l'écran grossi de la portée du trait.
fn cadre_de(f: &Fleche, z: f64, ecran: (f32, f32)) -> [f64; 4] {
    let p = f64::from(
        f.champ(&vue(z), WorldScale::new(z, 1.0), ecran)
            .expect("un champ")
            .portee(),
    );
    [-p, -p, f64::from(ecran.0) + p, f64::from(ecran.1) + p]
}

/// Le rayon où le trait couvre l'écran, comme le dessin le lit (🐞 183).
fn plein_de(f: &Fleche, z: f64) -> f32 {
    (f.champ(&vue(z), WorldScale::new(z, 1.0), ECRAN_DU_CHEMIN))
        .expect("un champ")
        .plein()
}

/// Une image entière de l'application, sans écran.
fn image(app: &mut crate::app::GlucoseApp, pixmap: &mut tiny_skia::Pixmap) {
    let overlay = crate::params::SceneOverlay::sans_rien(&app.active_guides);
    app.renderer.render(
        &mut pixmap.as_mut(),
        &app.store,
        &mut app.ui,
        overlay,
        crate::params::Pointer { x: 0.0, y: 0.0 },
        crate::renderer::Regard::immobile(),
    );
}

/// Un V courbe qui passe par l'origine, ses branches à `l` du centre.
fn v_courbe(l: f64) -> Fleche {
    Fleche {
        morceaux: morceaux(&[(-l, -l), (0.0, 0.0), (l, -l)], true),
        teintes: aspect::teintes((237, 94, 94), (94, 94, 237)),
        epaisseur: aspect::EPAISSEUR,
        selectionnee: false,
        en_lumiere: false,
        presence: 1.0,
        estompe: 1.0,
        double_sens: false,
    }
}

/// La vue sur l'origine, au milieu de l'écran, à l'échelle `z`.
fn vue(z: f64) -> Viewport {
    Viewport {
        x: f64::from(ECRAN.0) / 2.0,
        y: f64::from(ECRAN.1) / 2.0,
        scale: z,
    }
}

fn champ_de(f: &Fleche, z: f64) -> Champ {
    f.champ(&vue(z), WorldScale::new(z, 1.0), ECRAN)
        .expect("un champ")
}

/// **Une flèche vue en entier : la carte graphique reçoit exactement ce qu'elle recevait** — la
/// ligne brisée de toute la courbe, découpée au même cadre.
#[test]
fn test_177_une_fleche_vue_en_entier_se_dessine_comme_avant() {
    for z in [0.5, 1.0, 3.0] {
        let f = v_courbe(150.0);
        let champ = champ_de(&f, z);
        let vp = vue(z);
        let points: Vec<(f64, f64)> = aplatir(&f.morceaux, quart_de_pixel(z))
            .into_iter()
            .map(|p| vp.vers_l_ecran(p))
            .collect();
        let segments: Vec<[f64; 4]> = points
            .windows(2)
            .map(|w| [w[0].0, w[0].1, w[1].0, w[1].1])
            .collect();
        let p = f64::from(champ.portee());
        let cadre = [-p, -p, f64::from(ECRAN.0) + p, f64::from(ECRAN.1) + p];
        // Après le trait, sa pointe (🐞 607), si elle est dans le cadre.
        let le_trait = champ::decouper(&segments, cadre);
        assert!(champ.segments.starts_with(&le_trait), "à ×{z}");
        assert!(champ.segments.len() - le_trait.len() <= 2, "à ×{z}");
    }
}

/// **À toute taille du monde, ce que demande l'écran** : de 10³ à 10³⁰⁰, à l'échelle 12,5 (celle
/// du fuzz qui l'a trouvé), le V vu de près se calcule en au plus deux fois la formule de Wang
/// d'une courbe de la taille de l'écran (ses deux morceaux), plus un point par coupe — la
/// descente de la taille du monde à celle de l'écran. Ce sont les points **calculés**, pas
/// seulement ceux qu'on voit : à 10¹⁵, il en calculait des centaines de millions.
#[test]
fn test_177_a_toute_taille_du_monde_ce_que_demande_l_ecran() {
    let z = 12.5;
    let ecran = f64::from(ECRAN.0.max(ECRAN.1));
    let wang = (4.25 * ecran / 0.25_f64).sqrt().ceil() as usize;
    for l in [1e3, 1e6, 1e9, 1e15, 1e100, 1e300] {
        // Sur son fil, vingt secondes au plus : un gel tombe au lieu de geler la suite.
        let (envoi, fin) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let f = v_courbe(l);
            let champ = champ_de(&f, z);
            let p = f64::from(champ.portee());
            let cadre = [-p, -p, f64::from(ECRAN.0) + p, f64::from(ECRAN.1) + p];
            let _ = envoi.send((
                f.brisee(&vue(z), cadre, ECRAN, champ.plein()).len(),
                champ.segments.len(),
            ));
        });
        let (calcules, vus) = fin
            .recv_timeout(std::time::Duration::from_secs(20))
            .unwrap_or_else(|e| panic!("à {l} : pas de champ en vingt secondes ({e:?})"));
        let coupes = 2 * 2 * (l * z / ecran).log2().max(0.0).ceil() as usize;
        assert!(vus > 0, "à {l} : l'épreuve serait aveugle, rien de vu");
        assert!(
            calcules <= 2 * wang + coupes + 1,
            "à {l} : {calcules} points calculés, pour {wang} par morceau et {coupes} coupes"
        );
    }
}

/// **Le clic de l'application vise la ligne brisée que le dessin trace, à toute densité** : sur
/// une courbe dix fois plus grande que l'écran, la distance que l'arbitre donne au pointeur est
/// celle de la ligne brisée du dessin, au bit près, aux densités 1, 1,5 et 2. Le clic reçoit ce
/// que le dessin regarde (🐞 177) : sa fenêtre et son échelle, en pixels physiques (🐞 179).
#[test]
fn test_177_le_clic_de_l_application_vise_ce_que_le_dessin_trace() {
    let fautes: Vec<String> = [1.0, 1.5, 2.0]
        .into_iter()
        .filter_map(|d| viser_comme_le_dessin(d).err())
        .collect();
    assert!(fautes.is_empty(), "{}", fautes.join("\n"));
}

/// La distance de chaque clic près du tracé, comparée à celle du dessin, à cette densité.
fn viser_comme_le_dessin(densite: f32) -> Result<(), String> {
    use glucose_core::types::{Annotation, Point2D};
    let mut app = crate::app::GlucoseApp::new();
    app.ui.scale_factor = densite;
    let tableau = app.store.project.active_board_id.clone();
    let l = 1e4;
    let mut fleche = Annotation::arrow("v", -l, -l, l, -l);
    if let Annotation::Arrow {
        arrow_type,
        waypoints,
        ..
    } = &mut fleche
    {
        *arrow_type = Some("curved".to_string());
        waypoints.push(Point2D { x: 0.0, y: 0.0 });
    }
    app.store.add_annotation(&tableau, fleche.clone());
    let vp = Viewport {
        x: 720.0,
        y: 450.0,
        scale: 1.0,
    };
    app.store.set_viewport(&tableau, vp);
    // Une image, comme à l'écran : l'index des nœuds se synchronise.
    let mut pixmap = tiny_skia::Pixmap::new(64, 64).expect("pixmap");
    image(&mut app, &mut pixmap);
    let (w, h) = app.taille_de_la_fenetre();
    let morceaux = glucose_core::arrow::morceaux_with(&fleche, |_: &str| None).expect("tracé");
    let (g, hh) = vp.vers_le_monde((0.0, 0.0));
    let (d, b) = vp.vers_le_monde((f64::from(w), f64::from(h)));
    let ecran = glucose_core::arrow::trace::ecran_du_monde(f64::from(w.max(h)), vp.scale);
    // Ce que le dessin trace : sa tolérance, à son échelle (physique).
    let dessin = glucose_core::arrow::trace::aplatir_dans(
        &morceaux,
        quart_de_pixel(vp.scale),
        [g, hh, d, b],
        ecran,
    );
    let mut vises = 0;
    let a_l_ecran = |p: &(f64, f64)| (g..d).contains(&p.0) && (hh..b).contains(&p.1);
    let pointeurs: Vec<(f64, f64)> = dessin
        .windows(2)
        .filter(|s| a_l_ecran(&s[0]))
        .map(|s| ((s[0].0 + s[1].0) / 2.0 + 3.0, (s[0].1 + s[1].1) / 2.0 - 2.0))
        .collect();
    for p in pointeurs.into_iter().step_by(4) {
        let attendue = dessin
            .windows(2)
            .map(|s| glucose_core::geometry::distance_to_segment(p, s[0], s[1]))
            .fold(f64::INFINITY, f64::min);
        let vise = app
            .pick_candidates_at(p.0, p.1)
            .into_iter()
            .find(|c| c.id == "v")
            .expect("la flèche est visée");
        if vise.dist.to_bits() != attendue.to_bits() {
            return Err(format!(
                "densité {densite}, en {p:?} : {} visé, {attendue} tracé",
                vise.dist
            ));
        }
        vises += 1;
    }
    assert!(
        vises >= 3,
        "l'épreuve serait aveugle : {vises} clics à l'écran (densité {densite})"
    );
    Ok(())
}

/// **🐞 177, joué depuis ses portes** : un agent pose deux nœuds au bord du monde, de part et
/// d'autre de l'origine (le plus loin que sa porte admet depuis la fiche 409 ; 10¹⁵ avant) ; l'utilisateur rend la flèche courbe et y met un
/// coude (ses deux gestes) ; il la regarde de près, à l'échelle 12,5. Avant, l'image demandait
/// des centaines de millions de points, et Glucose mourait faute de mémoire.
#[test]
fn test_177_une_courbe_posee_au_bord_du_monde_se_dessine() {
    use crate::app::GlucoseApp;
    use glucose_core::types::Annotation;
    use std::sync::mpsc::{channel, RecvTimeoutError};
    use std::time::Duration;
    let (envoi, fin) = channel();
    let fil = std::thread::spawn(move || {
        let mut app = GlucoseApp::new();
        for pose in [
            r#"{"id":"haut","texte":"x","x":0,"y":-8388000}"#,
            r#"{"id":"bas","texte":"x","x":0,"y":8388000}"#,
        ] {
            let pose = crate::agents::json::Json::lire(pose).expect("JSON");
            app.executer_pour_un_agent("glucose_poser_texte", &pose)
                .expect("l'agent pose");
        }
        let lien = crate::agents::json::Json::lire(r#"{"source":"haut","cible":"bas"}"#);
        app.executer_pour_un_agent("glucose_relier", &lien.expect("JSON"))
            .expect("l'agent relie");
        let tableau = app.store.project.active_board_id.clone();
        let fleche = app
            .store
            .active_board()
            .expect("tableau")
            .annotations
            .iter()
            .find(|a| matches!(a, Annotation::Arrow { .. }))
            .expect("la flèche")
            .id()
            .to_string();
        let courbe = glucose_core::store::Reglage::Courbe(true);
        app.store
            .regler_les_fleches(&tableau, std::slice::from_ref(&fleche), courbe);
        app.store
            .insert_arrow_bend(&tableau, &fleche, 0, (8_388_000.0, 0.0));
        // La vue sur le départ de la courbe, au bord du nœud du haut.
        let b = app.store.active_board().expect("tableau");
        let f = b
            .annotations
            .iter()
            .find(|a| a.id() == fleche)
            .expect("la flèche");
        let morceaux = glucose_core::arrow::morceaux_in(f, b).expect("son tracé");
        let depart = morceaux[0].depart();
        let scale = 12.5;
        let vue = Viewport {
            x: 320.0 - depart.0 * scale,
            y: 200.0 - depart.1 * scale,
            scale,
        };
        app.store.set_viewport(&tableau, vue);
        // Ce que le dessin calcule pour elle : la ligne brisée entière, pas seulement ce qu'on voit.
        let f = Fleche {
            morceaux,
            ..v_courbe(1.0)
        };
        let calcules = f
            .brisee(
                &vue,
                cadre_de(&f, scale, ECRAN_DU_CHEMIN),
                ECRAN_DU_CHEMIN,
                plein_de(&f, scale),
            )
            .len();
        // Et l'image entière, comme à l'écran.
        let mut pixmap = tiny_skia::Pixmap::new(640, 400).expect("pixmap");
        image(&mut app, &mut pixmap);
        let b = app.store.active_board().expect("tableau");
        let _ = envoi.send((b.annotations.clone(), calcules));
    });
    let (noeuds, calcules) = match fin.recv_timeout(Duration::from_secs(60)) {
        Ok(fait) => fait,
        Err(RecvTimeoutError::Timeout) => panic!("l'image ne finit pas en une minute : un gel"),
        Err(RecvTimeoutError::Disconnected) => {
            std::panic::resume_unwind(fil.join().expect_err("le fil est tombé"))
        }
    };
    let courbe = noeuds.iter().find_map(|a| match a {
        Annotation::Arrow {
            arrow_type,
            waypoints,
            ..
        } => Some((arrow_type.clone(), waypoints.len())),
        _ => None,
    });
    assert_eq!(
        courbe,
        Some((Some("curved".to_string()), 1)),
        "l'épreuve serait aveugle : la flèche doit être courbe, avec son coude"
    );
    let ecran = f64::from(ECRAN_DU_CHEMIN.0.max(ECRAN_DU_CHEMIN.1));
    let wang = (4.25 * ecran / 0.25_f64).sqrt().ceil() as usize;
    let coupes = 2 * 2 * (2.0 * 8_388_000.0 * 12.5 / ecran).log2().ceil() as usize;
    assert!(
        calcules <= 2 * wang + coupes + 1,
        "{calcules} points calculés pour une image, pour {wang} par morceau et {coupes} coupes"
    );
}
