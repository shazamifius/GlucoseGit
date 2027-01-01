//! **Une seule lampe, et la feuille derrière tout** (fiche 723), sur les deux voies : l'image entière, telle que l'écran la reçoit.

use super::lampe::Lampe;
use super::tests::{rendu_avec, tableau, texte, TAILLE};
use super::*;
use crate::app::GlucoseApp;
use crate::essais::trace::Trace;
use crate::essais::Essais;
use crate::present::banc_gpu;
use crate::renderer::Regard;
use tiny_skia::Pixmap;

/// L'image du processeur ; et celle de la carte graphique, s'il y en a une.
fn les_deux_voies(app: &mut GlucoseApp, essais: Essais, traces: &[Trace]) -> Vec<Pixmap> {
    let (l, h) = TAILLE;
    let neuf = || Pixmap::new(l, h).expect("un pixmap");
    let guides = Default::default();
    let overlay = crate::params::SceneOverlay {
        essais,
        traces,
        ..crate::params::SceneOverlay::sans_rien(&guides)
    };
    let pointeur = crate::params::Pointer { x: 0.0, y: 0.0 };
    let (mut image, mut dessous, mut dessus) = (neuf(), neuf(), neuf());
    let regard = Regard::immobile();
    let (rendu, ui) = (&mut app.renderer, &mut app.ui);
    let tampon = &mut image.as_mut();
    rendu.render(tampon, &app.store, ui, overlay, pointeur, regard);
    let couches = (&mut dessous.as_mut(), &mut dessus.as_mut());
    let chrome = (ui, pointeur);
    let confie =
        rendu.rendre_les_couches(couches.0, couches.1, &app.store, chrome, overlay, regard);
    let par_la_carte = banc_gpu::carte().and_then(|(peripherique, file)| {
        let source = |cle: &_| confie.pixels(rendu, cle);
        let couches = (&dessous, &dessus);
        let carte = (&peripherique, &file);
        banc_gpu::composer_les_cinq_temps(carte, TAILLE, &confie, couches, &source)
    });
    if par_la_carte.is_none() {
        banc_gpu::sans_carte();
    }
    std::iter::once(image).chain(par_la_carte).collect()
}

/// La clarté moyenne d'un rectangle, ses trois couleurs réunies.
fn clarte(p: &Pixmap, (x, y, l, h): (u32, u32, u32, u32)) -> f64 {
    let lignes = (y..y + h).flat_map(|j| (x..x + l).map(move |i| (i, j)));
    let somme: u32 = lignes
        .filter_map(|(i, j)| p.pixel(i, j))
        .map(|c| u32::from(c.red()) + u32::from(c.green()) + u32::from(c.blue()))
        .sum();
    f64::from(somme) / f64::from(l * h)
}

/// **La lueur du bloc allumé s'éteint, celle d'à côté baisse, une lointaine reste.**
#[test]
fn essais_723_la_lampe_eteint_la_sienne_et_baisse_ses_voisines() {
    let lampe = Lampe {
        carte: [100.0, 100.0, 300.0, 150.0],
        portee: 300.0,
    };
    assert_eq!(lampe.laisse([100.4, 99.7, 300.2, 150.0]), 0.0, "la sienne");
    let a_droite = |loin: f32| lampe.laisse([300.0 + loin, 90.0, 900.0, 400.0]);
    assert!((a_droite(0.0) - 0.3).abs() < 1e-6, "contre elle");
    assert!(a_droite(60.0) < a_droite(150.0) && a_droite(150.0) < 0.9);
    assert_eq!(a_droite(300.0), 1.0);
    assert_eq!(
        lampe.laisse([-600.0, 100.0, -200.0, 150.0]),
        1.0,
        "à gauche"
    );
}

/// **À l'écran** : le voisin de 150 unités garde moins de lueur du côté qui ne reçoit rien de la fenêtre ; les deux voies d'accord.
#[test]
fn essais_723_a_l_ecran_la_lueur_du_voisin_baisse() {
    let mut app = tableau();
    let ici = app.store.project.active_board_id.clone();
    let mut a_cote = texte("a-cote", 350.0, None, None);
    a_cote.translate(0.0, 180.0);
    app.store.add_annotation(&ici, a_cote);
    app.store.clear_selection();
    app.store.selected_annotation_ids.push("rouge".into());
    let fenetre = Essais::default().basculer(Essai::Fenetre);
    let sans = les_deux_voies(&mut app, Essais::default(), &[]);
    let avec = les_deux_voies(&mut app, fenetre, &[]);
    // À droite et sous lui, loin de la fenêtre.
    let sa_lueur = (565, 440, 30, 20);
    for (sans, avec) in sans.iter().zip(&avec) {
        let (avant, apres) = (clarte(sans, sa_lueur), clarte(avec, sa_lueur));
        let fond = 39.0;
        assert!(avant > fond + 6.0, "elle luisait : {avant}");
        assert!(apres < fond + 0.7 * (avant - fond), "{avant} puis {apres}");
    }
    if let [processeur, carte] = &avec[..] {
        let (a, b) = (clarte(processeur, sa_lueur), clarte(carte, sa_lueur));
        assert!((a - b).abs() < 2.0, "les deux voies : {a} et {b}");
    }
}

/// **La feuille est derrière tout** : là où un titre a de l'encre, une trace n'y change rien ; et elle ne pose sous lui qu'un quart de
/// ce qu'elle pose dans le vide.
#[test]
fn essais_723_une_trace_passe_sous_un_titre_et_y_palit() {
    let mut app = tableau();
    let ici = app.store.project.active_board_id.clone();
    let mut membrane = Annotation::membrane("M", 100.0, 420.0, 300.0, 120.0);
    if let Annotation::Membrane { text, .. } = &mut membrane {
        *text = Some("Ce qui t'attend".into());
    }
    app.store.add_annotation(&ici, membrane);
    app.store.clear_selection();
    let trace = |left: f64, top: f64| Trace {
        tableau: ici.clone(),
        boite: glucose_core::geometry::Rect::new(left, top, 160.0, 40.0),
        force: 1.0,
        flou: 6.0,
    };
    let feuille = Essais::default().basculer(Essai::Feuille);
    // L'une sous le titre, au-dessus du bord ; l'autre seule.
    let traces = [trace(100.0, 392.0), trace(600.0, 392.0)];
    let sans = les_deux_voies(&mut app, feuille, &[]);
    let avec = les_deux_voies(&mut app, feuille, &traces);
    assert_eq!(sans.len(), avec.len());
    for (sans, avec) in sans.iter().zip(&avec) {
        let (mut encre, mut change) = (0, 0);
        for (p, q) in sans.pixels().iter().zip(avec.pixels()) {
            // Le blanc plein d'une lettre du titre.
            if p.red() > 200 && p.green() > 200 && p.blue() > 200 {
                encre += 1;
                change += usize::from(p.red().abs_diff(q.red()) > 6);
            }
        }
        assert!(encre > 20, "le titre s'écrit : {encre}");
        assert_eq!(change, 0, "rien ne couvre ses lettres");
        let ajoute = |zone| clarte(avec, zone) - clarte(sans, zone);
        let (dessous, seule) = (ajoute((220, 396, 30, 14)), ajoute((720, 396, 30, 14)));
        assert!(seule > 60.0, "pleine dans le vide : {seule}");
        assert!(dessous < 0.3 * seule, "{dessous} sous lui, {seule} seule");
    }
}

/// **Les seules traces de l'écran** : cinq cents ailleurs, une ici, une à demi dehors.
#[test]
fn essais_726_les_traces_hors_de_l_ecran_ne_coutent_rien() {
    let mut app = tableau();
    let tableau = app.store.project.active_board_id.clone();
    let trace = |left: f64| Trace {
        tableau: tableau.clone(),
        boite: glucose_core::geometry::Rect::new(left, 420.0, 100.0, 40.0),
        force: 1.0,
        flou: 6.0,
    };
    let ailleurs = (0..500).map(|i| 2_000.0 + 120.0 * f64::from(i));
    let traces: Vec<Trace> = ailleurs.chain([300.0, -60.0]).map(trace).collect();
    let feuille = Essais::default().basculer(Essai::Feuille);
    let (_, lumieres) = rendu_avec(&mut app, feuille, &traces);
    assert_eq!(lumieres.len(), 2);
}

/// **Un titre compte comme sa membrane** : une trace qui n'effleure que lui ne garde que le quart de sa force.
#[test]
fn essais_723_une_trace_palit_sous_un_titre_sans_toucher_sa_membrane() {
    let mut app = tableau();
    let ici = app.store.project.active_board_id.clone();
    let mut membrane = Annotation::membrane("M", 100.0, 420.0, 300.0, 120.0);
    let titre = glucose_core::membrane_titre::bande(membrane.bounds());
    if let Annotation::Membrane { text, .. } = &mut membrane {
        *text = Some("Ce qui t'attend".into());
    }
    app.store.add_annotation(&ici, membrane);
    app.store.clear_selection();
    let trace = Trace {
        tableau: ici,
        boite: glucose_core::geometry::Rect::new(100.0, titre.top - 39.0, 160.0, 40.0),
        force: 1.0,
        flou: 6.0,
    };
    let feuille = Essais::default().basculer(Essai::Feuille);
    let (_, lumieres) = rendu_avec(&mut app, feuille, &[trace]);
    let forces: Vec<f32> = (lumieres.iter())
        .filter_map(|l| match l.loi {
            Loi::Trace { force, .. } => Some(force),
            _ => None,
        })
        .collect();
    let prise = |force: f32| 1.0 - (-2.2 * force).exp();
    assert_eq!(forces.len(), 1);
    let garde = prise(forces[0]) / prise(1.0);
    assert!((garde - 0.25).abs() < 1e-4, "elle garde {garde}");
}
