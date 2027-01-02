//! **« L'ouverture a changé quelque chose » vaut `lu != affiché`** (fiche 740), un défaut à la fois, puis toutes leurs combinaisons. En
//! oublier un ferait revenir courte, à la réouverture, une membrane dont un texte était sorti (🐞 239). Chaque document que les
//! autres épreuves ouvrent le vérifie aussi (`persist/disque.rs`).

use crate::app::GlucoseApp;
use crate::persist::adopter::Memoire;
use glucose_core::curtain_model::{create_curtain, CurtainOwner};
use glucose_core::types::{
    Annotation, Board, DomainAssignment, Project, Viewport, DEFAULT_TEXT_CARD_WIDTH,
};

/// Une sorte de document qui demande d'être remis d'aplomb.
type Defaut = (&'static str, fn(&mut Project));

fn texte(p: &mut Project, refaire: fn(&mut Option<f64>, &mut Option<f64>)) {
    for a in &mut p.boards[0].annotations {
        if let Annotation::Text { width, height, .. } = a {
            refaire(width, height);
        }
    }
}

fn membrane(p: &mut Project) -> &mut Annotation {
    let mut notes = p.boards[0].annotations.iter_mut();
    notes.find(|a| a.id() == "m").expect("la membrane")
}

const DEFAUTS: [Defaut; 9] = [
    ("une largeur absente", |p| texte(p, |l, _| *l = None)),
    ("une hauteur absente", |p| texte(p, |_, h| *h = None)),
    ("un texte trop court", |p| texte(p, |_, h| *h = Some(1.0))),
    ("un sujet disparu", |p| {
        membrane(p).domains_mut().push(DomainAssignment {
            domain_id: "parti".into(),
            weight: 0.5,
        });
    }),
    ("un nœud hors du monde", |p| {
        if let Annotation::Membrane { x, .. } = membrane(p) {
            *x = 1e20;
        }
    }),
    ("une caméra hors du monde", |p| p.boards[0].viewport = LOIN),
    ("un signet hors du monde", |p| {
        p.boards[0].bookmarks.insert("1".into(), LOIN);
    }),
    ("un rideau enfermé", |p| {
        let elle = CurtainOwner {
            id: "Alice".into(),
            name: "Alice".into(),
            color: "#ff0000".into(),
        };
        let mut rideau = create_curtain("r", elle, 0);
        rideau.board_id = Some("board-7".into());
        let mut porte = Annotation::membrane("porte", 0.0, 0.0, 400.0, 300.0);
        if let Annotation::Membrane { curtains, .. } = &mut porte {
            curtains.push(rideau);
        }
        let mut enferme = Board::new("board-7", "Rideau");
        enferme.annotations.push(porte);
        p.boards.push(enferme);
    }),
    ("un tableau actif disparu", |p| {
        p.active_board_id = "parti".into();
    }),
];

const LOIN: Viewport = Viewport {
    x: 1e20,
    y: 0.0,
    scale: 1.0,
};

/// Un document où l'ouverture n'a rien à faire : trois textes, et leur membrane.
fn d_aplomb(app: &mut GlucoseApp) -> Project {
    let mut p = Project::new("x");
    let notes = &mut p.boards[0].annotations;
    notes.push(Annotation::membrane("m", -30.0, -40.0, 900.0, 90.0));
    for (i, dit) in ["un", "deux lignes\nou presque", "# trois"]
        .iter()
        .enumerate()
    {
        let mut t = Annotation::text(format!("t{i}"), 0.0, 200.0 * i as f64, *dit);
        if let Annotation::Text { width, .. } = &mut t {
            *width = Some(DEFAULT_TEXT_CARD_WIDTH);
        }
        notes.push(t);
    }
    app.adopter_le_projet(p, Memoire::default());
    app.store.project.clone()
}

/// Ce que l'adoption dit avoir changé est-il ce qu'elle a changé ? Rend sa réponse.
fn change(app: &mut GlucoseApp, lu: &Project, quoi: &str) -> bool {
    let dit = app.adopter_le_projet(lu.clone(), Memoire::default()).change;
    assert_eq!(dit, *lu != app.store.project, "{quoi}");
    dit
}

#[test]
fn copie_740_chaque_changement_se_dit() {
    let mut app = GlucoseApp::new();
    let sain = d_aplomb(&mut app);
    assert!(!change(&mut app, &sain, "rien"), "la prémisse");
    for (quoi, abimer) in DEFAUTS {
        let mut lu = sain.clone();
        abimer(&mut lu);
        assert!(change(&mut app, &lu, quoi), "{quoi} : il y a à faire");
    }
}

#[test]
fn copie_740_et_toutes_leurs_combinaisons() {
    let mut app = GlucoseApp::new();
    let sain = d_aplomb(&mut app);
    for lesquels in 0u32..1 << DEFAUTS.len() {
        let mut lu = sain.clone();
        for (i, (_, abimer)) in DEFAUTS.iter().enumerate() {
            if lesquels & (1 << i) != 0 {
                abimer(&mut lu);
            }
        }
        change(&mut app, &lu, &format!("{lesquels:b}"));
    }
}
