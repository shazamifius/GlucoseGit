//! **🐞 188 : une épaisseur absurde lue dans un fichier ne cache plus le tableau** (fiche
//! 425). Un fichier ne porte pas ce qu'aucun geste ne pose : l'épaisseur lue est
//! ramenée à la plus épaisse du réglage (5, celle de Tauri), Glucose le dit, le fichier n'est pas
//! réenregistré en silence, et les nœuds se voient.

use crate::app::GlucoseApp;
use crate::interactions::resize::tests::{render_frame, text_card};
use glucose_core::persist::histoire;
use glucose_core::types::{Annotation, Point2D};

/// Le document de la fiche 421 : un nœud d'accueil en (0, 0), et une flèche courbe d'épaisseur
/// 10¹², de (−10⁶, 400) à (10⁶, 400), creusée par (0, −5 × 10⁵) — `abimer_un_document … epaisse`.
fn le_document_de_la_fiche_421() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let b = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&b, text_card("accueil", 0.0, 0.0, 332.0, "Bienvenue"));
    let mut f = Annotation::arrow("epaisse", -1.0e6, 400.0, 1.0e6, 400.0);
    if let Annotation::Arrow {
        arrow_type,
        stroke_width,
        waypoints,
        ..
    } = &mut f
    {
        *arrow_type = Some("curved".into());
        *stroke_width = Some(1.0e12);
        waypoints.push(Point2D { x: 0.0, y: -5.0e5 });
    }
    // Par un geste : le fichier est l'histoire des gestes (la porte des IA, elle, refuserait).
    app.store.add_annotation(&b, f);
    app.store.remove_annotations(&b, &["welcome-card"]);
    if let Some(t) = app.store.active_board_mut() {
        (t.viewport.x, t.viewport.y, t.viewport.scale) = (720.0, 450.0, 1.0);
    }
    app
}

fn epaisseur(app: &GlucoseApp) -> Option<f64> {
    (app.store.active_board()?.annotations.iter()).find_map(|a| match a {
        Annotation::Arrow { stroke_width, .. } => *stroke_width,
        _ => None,
    })
}

/// Combien l'image tranche là où est le nœud d'accueil (à l'écran, de (720, 450) à (1052, 490)) : du plus sombre au plus clair. Ses lettres
/// y sont presque blanches sur noir ; sous un trait qui couvre l'écran, elles s'y noient.
fn contraste_de_l_accueil(app: &mut GlucoseApp) -> u8 {
    let image = render_frame(app);
    let largeur = image.width() as usize;
    let verts = (450..490)
        .flat_map(|y| (720..1052).map(move |x| y * largeur + x))
        .map(|i| image.pixels()[i].green());
    let (bas, haut) = verts.fold((u8::MAX, 0), |(bas, haut), v| (bas.min(v), haut.max(v)));
    haut - bas
}

#[test]
fn bug_188_l_epaisseur_absurde_est_ramenee_dite_et_les_noeuds_se_voient() {
    let mut app = le_document_de_la_fiche_421();
    let dossier = crate::epreuve::Dossier::nouveau("bug-188");
    let chemin = dossier.join("epaisse.glucose");
    // Le cas est exercé : posée par un geste, hors de toute lecture, son trait couvre l'accueil.
    assert_eq!(epaisseur(&app), Some(1.0e12));
    let couvert = contraste_de_l_accueil(&mut app);
    assert!(
        couvert < 40,
        "sans la borne, l'accueil est sous le trait : {couvert}"
    );
    app.save_to(chemin.clone());
    assert!(app.fermer_le_document());

    let mut rouvert = GlucoseApp::new();
    rouvert.open_from(chemin.clone());
    assert_eq!(
        epaisseur(&rouvert),
        Some(5.0),
        "ramenée à ce qu'un geste pose"
    );
    let phrase = glucose_core::monde::phrase_du_monde(&rouvert.store.ramenes_au_monde);
    assert_eq!(
        phrase.as_deref(),
        Some(
            "Une flèche avait une épaisseur de 10¹², qu'aucun geste ne pose : elle est dessinée \
             à 5. Le fichier la garde telle quelle tant que tu ne la changes pas."
        ),
        "Glucose le dit, avec ses mots"
    );
    assert_eq!(
        rouvert.saved_version, rouvert.store.version,
        "rien à réenregistrer : le fichier ne change pas en silence"
    );
    // Les nœuds se voient : le trait ne couvre plus l'écran.
    let vu = contraste_de_l_accueil(&mut rouvert);
    assert!(
        vu > 120,
        "le nœud d'accueil se voit, ses lettres sur son fond : {vu}"
    );
    assert!(rouvert.fermer_le_document());
    // Fermé, le fichier porte toujours l'épaisseur d'origine : la ramenée n'y est pas écrite en
    // silence (la fermeture y ajoute la vue, comme toujours).
    // La lecture la ramène (fiche 436) : c'est ce qu'elle dit avoir lu qui en témoigne.
    let mut relu = histoire::ouvrir(&mut std::fs::File::open(&chemin).expect("le fichier"))
        .expect("le fichier se relit");
    let ecrite = (relu.projet.ramener_au_monde().iter()).find_map(|r| match r {
        glucose_core::monde::Ramene::Epaisseur { avant, .. } => Some(*avant),
        _ => None,
    });
    assert_eq!(ecrite, Some(1.0e12), "le fichier n'a pas été récrit");
}
