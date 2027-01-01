//! Ce que les essais éclairent, et ce qu'ils n'ont pas le droit de toucher.

use super::*;
use crate::app::GlucoseApp;
use crate::essais::trace::Trace;
use crate::essais::Essais;
use crate::renderer::Regard;
use tiny_skia::Pixmap;

pub(super) const TAILLE: (u32, u32) = (900, 600);

/// Un texte de 200 sur 50, à cette abscisse.
pub(crate) fn texte(id: &str, x: f64, couleur: Option<&str>, dans: Option<&str>) -> Annotation {
    Annotation::Text {
        id: id.into(),
        x,
        y: 200.0,
        width: Some(200.0),
        height: Some(50.0),
        text: "un texte".into(),
        font_size: Some(14.0),
        color: couleur.map(str::to_owned),
        cursor_pos: None,
        source_file: None,
        membrane_id: dans.map(str::to_owned),
        domains: Vec::new(),
        mirror_of: None,
        temporal_anchor: None,
        libre: false,
        reserve: Default::default(),
    }
}

/// Un rouge, un voisin sans couleur, un autre dans une membrane, et un dernier très loin.
pub(super) fn tableau() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    // Sans la note de bienvenue, qui s'éclairerait aussi.
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
    }
    app.store.clear_selection();
    let board = app.store.project.active_board_id.clone();
    for t in [
        texte("rouge", 100.0, Some("#ff0d4b"), None),
        texte("voisin", 450.0, None, None),
        texte("ailleurs", 450.0, None, Some("M")),
        texte("loin", 9_000.0, None, None),
    ] {
        app.store.add_annotation(&board, t);
    }
    // Poser choisit ce qu'on pose.
    app.store.clear_selection();
    app
}

/// L'image du processeur, ces essais allumés, et les lumières que la carte graphique recevrait.
fn rendu(app: &mut GlucoseApp, essais: Essais) -> (Pixmap, Vec<Lumiere>) {
    rendu_avec(app, essais, &[])
}

pub(super) fn rendu_avec(
    app: &mut GlucoseApp,
    essais: Essais,
    traces: &[Trace],
) -> (Pixmap, Vec<Lumiere>) {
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
    rendu.render(
        &mut image.as_mut(),
        &app.store,
        ui,
        overlay,
        pointeur,
        regard,
    );
    let couches = (&mut dessous.as_mut(), &mut dessus.as_mut());
    let confie = rendu.rendre_les_couches(
        couches.0,
        couches.1,
        &app.store,
        (ui, pointeur),
        overlay,
        regard,
    );
    (image, confie.lumieres)
}

fn seul(essai: Essai) -> Essais {
    Essais::default().basculer(essai)
}

/// Combien de pixels changent, et si l'un d'eux est dans la boîte `(x, y, l, h)`.
fn ecart(a: &Pixmap, b: &Pixmap, (x, y, l, h): (u32, u32, u32, u32)) -> (usize, usize) {
    let mut dehors = 0;
    let mut dedans = 0;
    for (i, (p, q)) in a.pixels().iter().zip(b.pixels()).enumerate() {
        let (px, py) = (i as u32 % a.width(), i as u32 / a.width());
        if p != q {
            let la = px >= x && px < x + l && py >= y && py < y + h;
            *(if la { &mut dedans } else { &mut dehors }) += 1;
        }
    }
    (dehors, dedans)
}

/// **La fenêtre s'allume derrière le seul texte choisi**, sans toucher à son papier ni à ses lettres ; deux choisis, aucune.
#[test]
fn essais_715_la_fenetre_n_eclaire_que_le_texte_choisi() {
    let mut app = tableau();
    let fenetre = seul(Essai::Fenetre);
    assert!(rendu(&mut app, fenetre).1.is_empty(), "rien de choisi");
    app.store.selected_annotation_ids.push("voisin".into());
    let sans = rendu(&mut app, Essais::default()).0;
    let (avec, lumieres) = rendu(&mut app, fenetre);
    assert_eq!(lumieres.len(), 1);
    let c = lumieres[0].carte;
    let boite = (
        c.gauche.ceil() as u32 + 1,
        c.haut.ceil() as u32 + 1,
        (c.droite - c.gauche) as u32 - 3,
        (c.bas - c.haut) as u32 - 3,
    );
    let coins = c.rayon as u32;
    let papier = (boite.0 + coins, boite.1, boite.2 - 2 * coins, boite.3);
    let (dehors, dedans) = ecart(&sans, &avec, papier);
    assert!(dehors > 20_000, "elle éclaire autour : {dehors}");
    assert_eq!(dedans, 0, "ni le papier, ni les lettres");
    // Un texte sans papier la laisserait voir : elle s'arrête d'elle-même au bord de la carte.
    let milieu = ((c.gauche + c.droite) / 2.0, (c.haut + c.bas) / 2.0);
    assert_eq!(lumieres[0].en(milieu), [0.0; 4]);
    app.store.selected_annotation_ids.push("rouge".into());
    assert!(rendu(&mut app, fenetre).1.is_empty(), "une seule lampe");
}

/// **La couleur franche** n'entoure que le texte dont on a choisi la couleur ; **la lampe** éclaire aussi son voisin, plus fort du
/// côté où elle est ; ni ce qui est trop loin, ni ce qui est dans une membrane.
#[test]
fn essais_715_la_lampe_eclaire_ses_voisins_de_son_cote() {
    let mut app = tableau();
    let forces = |l: &Lumiere| match &l.loi {
        Loi::Tube(coins) => coins.map(|c| c[3]),
        _ => panic!("un tube"),
    };
    let franche = rendu(&mut app, seul(Essai::Franche)).1;
    assert_eq!(franche.len(), 1);
    assert_eq!(forces(&franche[0]), [1.0; 4]);
    let lampe = rendu(&mut app, seul(Essai::Lampe)).1;
    assert_eq!(lampe.len(), 2, "lui et son voisin");
    let voisin = forces(&lampe[1]);
    assert!(voisin[0] > voisin[1] && voisin[1] > 0.0, "{voisin:?}");
}

/// **Sans aucun domaine, chaque texte prend la couleur de sa famille** ; celui dont l'IA ne dit rien reste comme il est.
#[test]
fn essais_715_sans_domaines_la_famille_donne_sa_couleur() {
    let mut app = tableau();
    let couleurs = seul(Essai::Couleurs);
    assert_eq!(rendu(&mut app, couleurs).1.len(), 1, "la couleur choisie");
    app.renderer.sens_des_textes = crate::renderer::sens::SensDesTextes::tous_surs(&app.store);
    let lumieres = rendu(&mut app, couleurs).1;
    assert_eq!(lumieres.len(), 3, "les trois textes de l'écran");
    assert!(rendu(&mut app, Essais::default()).1.is_empty());
    // L'IA n'est sûre de rien : la membrane donne la sienne, à ce qu'elle porte seulement.
    app.renderer.sens_des_textes = Default::default();
    let board = app.store.project.active_board_id.clone();
    let mut membrane = Annotation::membrane("M", 400.0, 150.0, 400.0, 200.0);
    if let Annotation::Membrane { color, .. } = &mut membrane {
        *color = Some("#2a8cf9".into());
    }
    app.store.add_annotation(&board, membrane);
    app.store.clear_selection();
    let lumieres = rendu(&mut app, couleurs).1;
    assert_eq!(lumieres.len(), 2, "le rouge, et celui de la membrane");
    assert!(lumieres
        .iter()
        .any(|l| matches!(l.loi, Loi::Tube(c) if (c[0][3] - 0.48).abs() < 1e-6)));
}

/// **La trace d'un texte effacé se voit sur la feuille**, à sa place ; celle d'un autre tableau, non ; et un texte posé dessus garde
/// son papier.
#[test]
fn essais_715_une_trace_se_voit_a_sa_place() {
    let mut app = tableau();
    let ici = app.store.project.active_board_id.clone();
    let trace = |tableau: &str, left: f64, top: f64| Trace {
        tableau: tableau.into(),
        boite: glucose_core::geometry::Rect::new(left, top, 200.0, 60.0),
        force: 1.0,
        flou: 10.0,
    };
    let sans = rendu(&mut app, seul(Essai::Feuille)).0;
    let traces = [trace(&ici, 200.0, 400.0), trace("autre", 600.0, 400.0)];
    let (avec, lumieres) = rendu_avec(&mut app, seul(Essai::Feuille), &traces);
    assert_eq!(lumieres.len(), 1);
    let (dehors, dedans) = ecart(&sans, &avec, (160, 360, 280, 140));
    assert!(
        dedans > 10_000 && dehors == 0,
        "{dedans} dedans, {dehors} dehors"
    );
    // Sous le voisin : son papier la couvre.
    let dessous = rendu_avec(&mut app, seul(Essai::Feuille), &[trace(&ici, 450.0, 200.0)]).0;
    let (_, papier) = ecart(&sans, &dessous, (490, 205, 120, 40));
    assert_eq!(papier, 0, "le papier d'un texte la couvre");
}

/// **La fenêtre a les couleurs de la planche choisie** (fiche 731), sans son grain : au bord vif, et plus loin, où sa traîne reste
/// teintée. Coupée à son opacité, elle y virait au gris.
#[test]
fn essais_731_la_fenetre_a_les_couleurs_de_sa_planche() {
    let fenetre = Fenetre::derriere((244.0, 52.0));
    let mut grain = grain::Reglage::pour(Default::default(), 4.0);
    (grain.saut, grain.force) = (0.0, 0.0);
    let fond = 13.0 / 255.0;
    for (ou, planche) in [
        ((42.0, -36.0), [85.0, 58.0, 81.0]),
        ((42.0, -21.0), [119.0, 114.0, 175.0]),
        ((-45.0, 34.0), [178.0, 130.0, 122.0]),
        ((-60.0, 20.0), [102.0, 55.0, 64.0]),
        ((120.0, 75.0), [205.0, 132.0, 69.0]),
        ((200.0, 66.0), [196.0, 100.0, 35.0]),
    ] {
        let [r, v, b, a] = fenetre.en(ou, 0.25, ((0.0, &grain), [fond; 3]));
        let vue = [r, v, b].map(|c| (c + fond * (1.0 - a)) * 255.0);
        for (c, voulue) in vue.iter().zip(planche) {
            assert!(
                (c - voulue).abs() < 22.0,
                "{ou:?} : {vue:?} pour {planche:?}"
            );
        }
    }
}
