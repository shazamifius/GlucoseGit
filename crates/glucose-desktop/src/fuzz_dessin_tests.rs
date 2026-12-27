//! **Le fuzz du dessin** (fiche 406) : les fuzz du noyau
//! prouvent qu'un document **se lit** ; celui-ci, qu'il **se sert**. Un document tiré au hasard —
//! des textes faits de Markdown, de LaTeX et de caractères de plusieurs octets, des boîtes nulles,
//! négatives, démesurées ou non finies, des couleurs forgées, des flèches et des membranes qui
//! visent n'importe qui, des identifiants en double — s'écrit, se relit comme un fichier, devient
//! le document courant par la porte de tous les chargements (`adopter_le_projet`), prend le focus
//! d'une de ses membranes, et se dessine sans écran, sous une vue au hasard. Un tour qui ne finit
//! pas en une minute est un gel, et tombe. Puis ce que
//! l'application garde se réécrit et se relit : ce qu'elle enregistrerait doit se rouvrir.
//!
//! Rejouable : la graine et le tour qui tombent sont dits. `FUZZ_GRAINE` et `FUZZ_TOURS` font de
//! la suite la nuit (`.github/workflows/fuzz.yml`). Un processus qui meurt (la mémoire) ne dit
//! rien : `FUZZ_TRACE` nomme un fichier où chaque tour s'écrit avant d'être joué (🐞 177).

use crate::app::GlucoseApp;
use crate::params::{Pointer, SceneOverlay};
use crate::persist::adopter::Memoire;
use crate::persist::miniature::du_projet;
use crate::persist::objets::Objets;
use crate::renderer::arrow::Fleche;
use crate::renderer::scale::WorldScale;
use glucose_core::arrow::{aspect, trace};
use glucose_core::persist;
use glucose_core::quadtree::SpatialHash;
use glucose_core::types::{
    Annotation, MembraneMode, Point2D, Project, StickyOperator, TextAnchor, TextSelection, Viewport,
};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use tiny_skia::Pixmap;

/// La graine : `fixe` dans la suite, mêlée la nuit à `FUZZ_GRAINE`.
fn graine(fixe: u64) -> u64 {
    let tiree = std::env::var("FUZZ_GRAINE")
        .ok()
        .and_then(|g| g.parse::<u64>().ok());
    tiree.map_or(fixe, |g| (fixe ^ g).max(1))
}

/// Le nombre de tours : `n` dans la suite, `n × FUZZ_TOURS` la nuit.
fn tours(n: usize) -> usize {
    let fois = std::env::var("FUZZ_TOURS")
        .ok()
        .and_then(|t| t.parse::<usize>().ok());
    n * fois.unwrap_or(1)
}

struct Hasard(u64);

impl Hasard {
    fn suivant(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn jusqu_a(&mut self, n: usize) -> usize {
        (self.suivant() % n.max(1) as u64) as usize
    }
    fn pile(&mut self) -> bool {
        self.suivant() & 1 == 0
    }
    fn parmi<'a>(&mut self, choix: &[&'a str]) -> &'a str {
        choix[self.jusqu_a(choix.len())]
    }
}

/// Un texte : du Markdown, du LaTeX, des caractères de plusieurs octets (un accent qui se
/// combine, un émoji, un joint, un renversement de sens), des fins de ligne, et parfois un mot
/// démesuré, qu'aucune ligne ne peut couper.
fn texte(h: &mut Hasard) -> String {
    const PIECES: &[&str] = &[
        "a",
        "mot ",
        "é",
        "\u{301}",
        "\u{1f3a8}",
        "\u{200d}",
        "\u{202e}",
        "\t",
        "\n",
        "\n\n",
        "# ",
        "**",
        "*",
        "`",
        "```",
        "- ",
        "1. ",
        "> ",
        "[",
        "](",
        ")",
        "$",
        "$$",
        "\\frac{",
        "}",
        "^",
        "_",
        "\\",
        "|",
        "€",
        "\u{65e5}\u{672c}",
        " ",
    ];
    let mut s: String = (0..h.jusqu_a(40)).map(|_| h.parmi(PIECES)).collect();
    if h.jusqu_a(8) == 0 {
        s.push_str(&"m".repeat(h.jusqu_a(3000)));
    }
    s
}

/// Une couleur : ce qu'un document forgé peut porter à la place de `#rrggbb`.
fn couleur(h: &mut Hasard) -> Option<String> {
    const PIECES: &[&str] = &[
        "#",
        "a",
        "F",
        "0",
        "9",
        "g",
        " ",
        "é",
        "€",
        "\u{1f3a8}",
        "-",
    ];
    h.pile()
        .then(|| (0..h.jusqu_a(10)).map(|_| h.parmi(PIECES)).collect())
}

/// Un nombre : ordinaire, nul, négatif, minuscule, démesuré, ou non fini.
fn nombre(h: &mut Hasard) -> f64 {
    const N: &[f64] = &[
        0.0,
        -1.0,
        1e-9,
        12.5,
        300.0,
        -4000.0,
        1e6,
        1e12,
        -1e15,
        1e300,
        f64::NAN,
        f64::INFINITY,
    ];
    N[h.jusqu_a(N.len())]
}

/// Un identifiant pris dans un petit lot : les flèches et les membranes visent des nœuds qui
/// existent, qui manquent, ou elles-mêmes ; deux nœuds portent parfois le même.
fn ident(h: &mut Hasard) -> String {
    format!("n{}", h.jusqu_a(6))
}

fn peut_etre<T>(h: &mut Hasard, f: impl FnOnce(&mut Hasard) -> T) -> Option<T> {
    h.pile().then(|| f(h))
}

/// Un passage visé par une flèche : des bornes au hasard, au milieu d'un caractère comprises.
fn passage(h: &mut Hasard) -> TextSelection {
    if h.pile() {
        return TextSelection::Legacy(texte(h));
    }
    let ancre = |h: &mut Hasard| TextAnchor {
        start: h.jusqu_a(80) as i64 - 10,
        end: h.jusqu_a(80) as i64 - 10,
        quote: texte(h),
        prefix: peut_etre(h, texte),
        suffix: peut_etre(h, texte),
    };
    TextSelection::Anchors((0..h.jusqu_a(3)).map(|_| ancre(h)).collect())
}

/// Un nœud au hasard, d'une des quatre sortes.
fn noeud(h: &mut Hasard) -> Annotation {
    let (id, x, y) = (ident(h), nombre(h), nombre(h));
    let mut a = match h.jusqu_a(4) {
        0 => Annotation::text(id, x, y, texte(h)),
        1 => Annotation::sticky(id, x, y, texte(h)),
        2 => Annotation::arrow(id, x, y, nombre(h), nombre(h)),
        _ => Annotation::membrane(id, x, y, nombre(h), nombre(h)),
    };
    garnir(h, &mut a);
    a
}

/// Remplit les champs propres à chaque sorte.
fn garnir(h: &mut Hasard, a: &mut Annotation) {
    match a {
        Annotation::Text {
            width,
            height,
            font_size,
            color,
            cursor_pos,
            membrane_id,
            libre,
            ..
        } => {
            (*width, *height) = (peut_etre(h, nombre), peut_etre(h, nombre));
            (*font_size, *color) = (peut_etre(h, nombre), couleur(h));
            *cursor_pos = peut_etre(h, |h| h.jusqu_a(4000));
            *membrane_id = peut_etre(h, ident);
            *libre = h.pile();
        }
        Annotation::Sticky {
            width,
            height,
            font_size,
            color,
            bg_color,
            cursor_pos,
            operator,
            membrane_id,
            ..
        } => {
            (*width, *height) = (peut_etre(h, nombre), peut_etre(h, nombre));
            (*font_size, *color, *bg_color) = (peut_etre(h, nombre), couleur(h), couleur(h));
            *cursor_pos = peut_etre(h, |h| h.jusqu_a(4000));
            const OPS: [StickyOperator; 4] = [
                StickyOperator::And,
                StickyOperator::Or,
                StickyOperator::But,
                StickyOperator::Because,
            ];
            *operator = peut_etre(h, |h| OPS[h.jusqu_a(4)]);
            *membrane_id = peut_etre(h, ident);
        }
        Annotation::Arrow {
            text,
            arrow_type,
            font_size,
            color,
            arrow_bidirectional,
            stroke_width,
            waypoints,
            source_id,
            target_id,
            source_text_sel,
            target_text_sel,
            membrane_id,
            ..
        } => {
            (*text, *font_size, *color) = (peut_etre(h, texte), peut_etre(h, nombre), couleur(h));
            *arrow_bidirectional = h.pile();
            // Courbe, la flèche s'aplatit : son travail se compte (la nuit, fiche 411).
            *arrow_type = peut_etre(h, |h| h.parmi(&["curved", "straight"]).to_string());
            *stroke_width = peut_etre(h, nombre);
            *waypoints = (0..h.jusqu_a(4))
                .map(|_| Point2D {
                    x: nombre(h),
                    y: nombre(h),
                })
                .collect();
            (*source_id, *target_id) = (peut_etre(h, ident), peut_etre(h, ident));
            (*source_text_sel, *target_text_sel) = (peut_etre(h, passage), peut_etre(h, passage));
            *membrane_id = peut_etre(h, ident);
        }
        Annotation::Membrane {
            color,
            text,
            mode,
            membrane_id,
            ..
        } => {
            (*color, *text) = (couleur(h), peut_etre(h, texte));
            const MODES: [MembraneMode; 3] = [
                MembraneMode::Classic,
                MembraneMode::Minimized,
                MembraneMode::Stretched,
            ];
            *mode = MODES[h.jusqu_a(3)];
            *membrane_id = peut_etre(h, ident);
        }
    }
}

/// Un document au hasard, d'un tableau.
fn document(h: &mut Hasard) -> Project {
    let mut projet = Project::new("fuzz");
    let noeuds: Vec<Annotation> = (0..h.jusqu_a(12)).map(|_| noeud(h)).collect();
    projet.boards[0].annotations = noeuds;
    projet
}

/// Dessine une image sans écran, comme `render_frame` des épreuves du redimensionnement.
fn dessiner(app: &mut GlucoseApp, pixmap: &mut Pixmap) {
    let overlay = SceneOverlay::sans_rien(&app.active_guides);
    app.renderer.render(
        &mut pixmap.as_mut(),
        &app.store,
        &mut app.ui,
        overlay,
        Pointer { x: 0.0, y: 0.0 },
        crate::renderer::Regard::immobile(),
    );
}

/// Un tour : le document s'écrit, se relit, devient le document courant, prend le focus de
/// `focus`, se dessine sous sa vue d'origine puis sous `vue`, posée par sa porte (comme celle
/// qu'un fichier porte, `histoire::vue` : bornée) ; puis ce que l'application garde se réécrit et
/// se relit.
fn tour(projet: &Project, focus: Option<&str>, vue: Viewport, app: &mut GlucoseApp) {
    let relu = persist::decode_document(&persist::encode_document(projet))
        .expect("un document écrit se relit");
    app.adopter_le_projet(relu, Memoire::default());
    app.renderer.regler_le_focus(&app.store, focus);
    let mut pixmap = Pixmap::new(ECRAN.0 as u32, ECRAN.1 as u32).expect("pixmap");
    dessiner(app, &mut pixmap);
    travail_tenu(app);
    let tableau = app.store.project.active_board_id.clone();
    app.store.set_viewport(&tableau, vue);
    dessiner(app, &mut pixmap);
    travail_tenu(app);
    persist::decode_document(&persist::encode_document(&app.store.project))
        .expect("ce que l'application garde se rouvre");
}

/// L'image du fuzz.
const ECRAN: (f32, f32) = (640.0, 400.0);

/// **Le travail d'une image reste sous sa loi** (la nuit, fiche 411) :
/// compté, jamais chronométré — déterministe, sur toute machine. L'index ne parcourt jamais plus
/// de cases que la loi des grandes boîtes n'en admet (🐞 178) ; chaque flèche ne calcule jamais
/// plus de points que la loi du 177 n'en admet pour l'écran ([`trace::points_admis`]).
fn travail_tenu(app: &GlucoseApp) {
    let parcours = app.renderer.spatial_hash.plus_long_parcours();
    let admis = SpatialHash::PARCOURS_ADMIS;
    assert!(
        parcours <= admis,
        "un parcours de {parcours} cases : la loi des grandes boîtes en admet {admis} (bogue 178)"
    );
    let vue = app.store.viewport();
    let Some(tableau) = app.store.active_board() else {
        return;
    };
    for a in &tableau.annotations {
        let Some(morceaux) = glucose_core::arrow::morceaux_in(a, tableau) else {
            continue;
        };
        let f = Fleche {
            morceaux,
            teintes: aspect::teintes((0, 0, 0), (0, 0, 0)),
            epaisseur: aspect::EPAISSEUR,
            selectionnee: false,
            en_lumiere: false,
            presence: 1.0,
            estompe: 1.0,
            double_sens: false,
        };
        let Some(champ) = f.champ(&vue, WorldScale::new(vue.scale, 1.0), ECRAN) else {
            continue;
        };
        let p = f64::from(champ.portee());
        let cadre = [-p, -p, f64::from(ECRAN.0) + p, f64::from(ECRAN.1) + p];
        let calcules = f.brisee(&vue, cadre, ECRAN, champ.plein()).len();
        let tolerance = trace::quart_de_pixel(vue.scale);
        let cote = trace::ecran_du_monde(f64::from(ECRAN.0.max(ECRAN.1)), vue.scale);
        let admis = trace::points_admis(&f.morceaux, tolerance, cote);
        assert!(
            calcules <= admis,
            "la flèche « {} » calcule {calcules} points pour une image : la loi du 177 en admet \
             {admis}",
            a.id()
        );
    }
}

/// **Ce qu'un tour joue** : le document, le focus, la vue — tirés dans cet ordre.
fn tirer(h: &mut Hasard) -> (Project, Option<String>, Viewport) {
    let projet = document(h);
    let focus = peut_etre(h, ident);
    let vue = Viewport {
        x: nombre(h),
        y: nombre(h),
        scale: nombre(h),
    };
    (projet, focus, vue)
}

/// **Rejoue le tour `n` d'une partie**, seul, dans un Glucose neuf : les tours d'avant ne sont que
/// tirés, pas joués.
fn rejouer(depart: u64, n: usize) {
    let mut h = Hasard(depart);
    for _ in 0..n {
        tirer(&mut h);
    }
    let (projet, focus, vue) = tirer(&mut h);
    tour(&projet, focus.as_deref(), vue, &mut GlucoseApp::new());
}

/// **Le gel du 🐞 197, rejoué** (fiche 429) : le tour 3097 d'une partie de la nuit. Une flèche
/// dont tout est ramené au bord du monde se resserrait sans fin — le budget de `resserrer` ne
/// comptait pas la courbe refaite à chaque tour. Joué seul, dans un Glucose neuf ; comme dans la
/// partie, un tour qui ne finit pas en une minute est un gel, et tombe.
#[test]
fn test_197_le_tour_qui_gelait_se_joue() {
    let (envoi, fin) = channel();
    let fil = std::thread::spawn(move || {
        rejouer(15_868_594_494_887_505_408, 3097);
        let _ = envoi.send(());
    });
    match fin.recv_timeout(Duration::from_secs(60)) {
        Ok(()) => {}
        Err(RecvTimeoutError::Timeout) => {
            panic!("le tour 3097 ne finit pas en une minute : un gel")
        }
        Err(RecvTimeoutError::Disconnected) => {
            std::panic::resume_unwind(fil.join().expect_err("le fil est tombé"))
        }
    }
}

/// La partie, sur son fil : avant chaque tour, elle dit son numéro et ce qu'il joue — de quoi
/// nommer un tour qui ne finit plus. Un tour qui panique tombe avec sa graine et son document.
fn jouer(
    (depart, nombre): (u64, usize),
    battements: &Sender<(usize, String)>,
    mut un_tour: impl FnMut(&Project, Option<&str>, Viewport),
) {
    let mut h = Hasard(depart);
    let mut durees = Vec::with_capacity(nombre);
    for n in 0..nombre {
        let (projet, focus, vue) = tirer(&mut h);
        let noeuds = &projet.boards[0].annotations;
        let joue = format!("focus : {focus:?}\nvue : {vue:?}\ndocument : {noeuds:#?}");
        if let Ok(trace) = std::env::var("FUZZ_TRACE") {
            let _ = std::fs::write(trace, format!("tour {n} (graine {depart})\n{joue}"));
        }
        let _ = battements.send((n, joue.clone()));
        let debut = Instant::now();
        let issue = catch_unwind(AssertUnwindSafe(|| un_tour(&projet, focus.as_deref(), vue)));
        durees.push(debut.elapsed());
        if let Err(e) = issue {
            let msg = e
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default();
            panic!("tour {n} (graine {depart}) : {msg}\n{joue}");
        }
    }
    dire_le_plus_lent(depart, &durees);
}

/// **Le temps se signale, sans juger** (la nuit, fiche 411) : ce que rien ne compte encore, seul le
/// temps le voit (le 🐞 178 a été trouvé ainsi). Le tour le plus lent, sa graine, son numéro et
/// son rapport à la médiane s'écrivent dans `FUZZ_LENTEUR` — le résumé de la nuit — ; il n'y a ni
/// seuil ni chute : un rapport aberrant se lit au battement, et devient un 🐞 à rejouer.
fn dire_le_plus_lent(depart: u64, durees: &[Duration]) {
    let Ok(fichier) = std::env::var("FUZZ_LENTEUR") else {
        return;
    };
    let mut triees = durees.to_vec();
    triees.sort();
    let (Some(mediane), Some((n, lent))) = (
        triees.get(triees.len() / 2),
        durees.iter().enumerate().max_by_key(|(_, d)| **d),
    ) else {
        return;
    };
    let rapport = lent.as_secs_f64() / mediane.as_secs_f64().max(f64::MIN_POSITIVE);
    let ligne = format!(
        "Le tour le plus lent : tour {n} (partie {depart}), {:.0} ms, {rapport:.1} fois \
         la médiane ({:.1} ms), sur {} tours\n",
        lent.as_secs_f64() * 1e3,
        mediane.as_secs_f64() * 1e3,
        durees.len()
    );
    let _ = std::fs::write(fichier, ligne);
}

/// Joue cette partie, et tombe si un tour ne finit pas en une minute : un gel se dit, au lieu de geler la suite. `preparer` : ce
/// qui se construit une fois, sur son fil.
fn sans_gel<T: FnMut(&Project, Option<&str>, Viewport)>(
    partie: (u64, usize),
    preparer: impl FnOnce() -> T + Send + 'static,
) {
    let (envoi, battements) = channel();
    let fil = std::thread::spawn(move || jouer(partie, &envoi, preparer()));
    let mut dernier = (0, String::new());
    loop {
        match battements.recv_timeout(Duration::from_secs(60)) {
            Ok(battement) => dernier = battement,
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => panic!(
                "tour {} (graine {}) : ne finit pas en une minute, un gel\n{}",
                dernier.0, partie.0, dernier.1
            ),
        }
    }
    if let Err(chute) = fil.join() {
        std::panic::resume_unwind(chute);
    }
}

/// **Un document au hasard se sert sans faire paniquer ni geler Glucose** : il se charge, prend
/// le focus, se dessine, se réenregistre.
#[test]
fn fuzz_406_un_document_au_hasard_se_charge_se_dessine_et_se_reenregistre() {
    sans_gel((graine(0x0de5_5106), tours(80)), || {
        let mut app = GlucoseApp::new();
        move |projet: &Project, focus: Option<&str>, vue| tour(projet, focus, vue, &mut app)
    });
}

/// **Un document au hasard se montre en miniature dans l'explorateur de fichiers** (MINIATURE-2). À part : chaque miniature
/// construit un moteur entier, douze fois le prix d'un tour du dessin, et la nuit ne finissait plus.
#[test]
fn fuzz_518_un_document_au_hasard_se_montre_en_miniature() {
    sans_gel((graine(0x0518_0403), tours(8)), || {
        |projet: &Project, _: Option<&str>, _: Viewport| {
            let _ = du_projet(projet.clone(), &Objets::nouveau(), 64, Instant::now());
        }
    });
}

/// **Le gel, joué jusqu'à l'utilisateur** (fiche 406) : un agent posait un nœud à y = 10²⁰,
/// l'utilisateur y allait (un résultat de la recherche, `voler_vers_le_noeud`), et la grille n'en
/// finissait plus : Glucose gelait, sans rien dire. Depuis la borne du monde (fiche 409), la porte
/// des IA le refuse, la règle dans le refus ; le même nœud venu d'un fichier est ramené au bord du
/// monde, et c'est là qu'on va, et que l'image se dessine.
#[test]
fn test_406_un_noeud_a_1e20_est_refuse_ou_ramene_et_s_atteint() {
    let (envoi, fin) = channel();
    let fil = std::thread::spawn(move || {
        let mut app = GlucoseApp::new();
        let pose = r#"{"id":"loin","texte":"x","x":0,"y":100000000000000000000}"#;
        let pose = crate::agents::json::Json::lire(pose).expect("JSON");
        let refus = app
            .executer_pour_un_agent("glucose_poser_texte", &pose)
            .expect_err("la porte des IA refuse ce qui sort du monde");
        assert!(
            refus.contains("8388608"),
            "la règle dans le refus : {refus}"
        );
        let mut projet = app.store.project.clone();
        let loin = Annotation::text("loin", 0.0, 1e20, "x");
        projet.boards[0].annotations.push(loin);
        app.adopter_le_projet(projet, Memoire::default());
        assert_eq!(
            app.store.ramenes_au_monde.len(),
            1,
            "ramené, et laissé à dire"
        );
        assert!(app.voler_vers_le_noeud("loin"), "le nœud s'atteint");
        let ecran = glucose_core::membrane_focus::ScreenSize {
            width: 640.0,
            height: 400.0,
        };
        let tableau = app.store.project.active_board_id.clone();
        for _ in 0..10_000 {
            let vue = app.store.active_board().expect("tableau").viewport;
            let Some(suivante) = app.vol.avancer(vue, ecran, 1.0 / 60.0) else {
                break;
            };
            app.store.set_viewport(&tableau, suivante);
        }
        dessiner(&mut app, &mut Pixmap::new(640, 400).expect("pixmap"));
        let _ = envoi.send(app.store.active_board().expect("tableau").viewport);
    });
    let vue = match fin.recv_timeout(Duration::from_secs(60)) {
        Ok(vue) => vue,
        Err(RecvTimeoutError::Timeout) => {
            panic!("aller au nœud ne finit pas en une minute : un gel")
        }
        Err(RecvTimeoutError::Disconnected) => {
            std::panic::resume_unwind(fil.join().expect_err("le fil est tombé"))
        }
    };
    let (_, y) = vue.vers_le_monde((320.0, 200.0));
    let bord = glucose_core::monde::MONDE;
    assert!(
        y > bord - 1000.0 && vue.scale >= 0.07,
        "l'épreuve serait aveugle : la caméra doit être au bord du monde, la grille visible ({vue:?})"
    );
}
