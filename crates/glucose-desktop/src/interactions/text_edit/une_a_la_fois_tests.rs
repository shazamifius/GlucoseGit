//! **Une seule saisie à la fois, et aucune ne se perd** (🐞 364) : on écrivait dans un nœud, on en ouvrait un autre, et ce
//! qu'on venait de taper partait sans un mot.

use crate::app::GlucoseApp;
use crate::commandes::Commande;
use crate::interactions::text_edit::keys::Command;
use crate::ui::ActiveTool;
use glucose_core::text::Selection;
use glucose_core::types::{Annotation, Viewport};
use winit::dpi::PhysicalPosition;
use winit::event::MouseButton;

const ECRAN: (f32, f32) = (1440.0, 900.0);

/// Deux textes, une membrane et une flèche qui part du premier texte ; rien d'autre.
fn tableau() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.images.clear();
        b.folders.clear();
    }
    let vue = Viewport {
        x: 0.0,
        y: 0.0,
        scale: 1.0,
    };
    app.store.set_viewport(&board, vue);
    let mut fleche = Annotation::arrow("f", 560.0, 330.0, 700.0, 330.0);
    if let Annotation::Arrow { source_id, .. } = &mut fleche {
        *source_id = Some("a".into());
    }
    for noeud in [
        Annotation::text("a", 400.0, 300.0, "le premier"),
        Annotation::text("b", 400.0, 500.0, "le second"),
        Annotation::membrane("m", 800.0, 300.0, 300.0, 200.0),
        fleche,
    ] {
        app.store.add_annotation(&board, noeud);
    }
    app.store.journal.clear();
    app
}

fn taper(app: &mut GlucoseApp, mots: &str) {
    app.apply_text_command(Command::Insert(mots.into()), false);
}

/// La saisie s'ouvre par la porte commune, le curseur à la fin.
fn ouvrir(app: &mut GlucoseApp, id: &str) {
    let texte = app.editable_text_of(id).expect("un nœud qui s'écrit");
    app.start_text_edit(id.into(), texte);
}

fn texte(app: &GlucoseApp, id: &str) -> Option<String> {
    app.editable_text_of(id)
}

fn ouverte(app: &GlucoseApp) -> Option<&str> {
    app.editing_session.as_ref().map(|s| s.ann_id.as_str())
}

fn toucher(app: &mut GlucoseApp, monde: (f64, f64)) {
    let (x, y) = app.store.viewport().vers_l_ecran(monde);
    app.handle_cursor_moved(PhysicalPosition::new(x, y));
    app.handle_mouse_down(MouseButton::Left, ECRAN.0, ECRAN.1);
    app.handle_mouse_up(MouseButton::Left);
}

const OUTILS: [ActiveTool; 5] = [
    ActiveTool::Text,
    ActiveTool::Sticky,
    ActiveTool::Arrow,
    ActiveTool::Membrane,
    ActiveTool::Folder,
];

/// **Sa scène** : il écrit, prend un outil sans fermer son texte, touche le canevas.
#[test]
fn saisie_364_poser_un_noeud_garde_ce_qu_on_tapait() {
    for outil in OUTILS {
        let mut app = tableau();
        ouvrir(&mut app, "a");
        taper(&mut app, ", et vingt-cinq lignes");
        app.ui.active_tool = outil;
        toucher(&mut app, (700.0, 700.0));
        let garde = texte(&app, "a");
        assert_eq!(
            garde.as_deref(),
            Some("le premier, et vingt-cinq lignes"),
            "{outil:?}"
        );
        assert_ne!(ouverte(&app), Some("a"), "{outil:?}");
    }
}

/// La membrane et le dossier se tracent aussi d'un glisser, qui ne passe pas par le clic.
#[test]
fn saisie_364_tracer_un_contenant_garde_ce_qu_on_tapait() {
    for outil in [ActiveTool::Membrane, ActiveTool::Folder] {
        let mut app = tableau();
        ouvrir(&mut app, "a");
        taper(&mut app, " tapé");
        app.ui.active_tool = outil;
        app.handle_cursor_moved(PhysicalPosition::new(300.0, 650.0));
        app.handle_mouse_down(MouseButton::Left, ECRAN.0, ECRAN.1);
        app.handle_cursor_moved(PhysicalPosition::new(700.0, 850.0));
        app.handle_mouse_up(MouseButton::Left);
        let garde = texte(&app, "a");
        assert_eq!(garde.as_deref(), Some("le premier tapé"), "{outil:?}");
        assert_ne!(ouverte(&app), Some("a"), "{outil:?}");
    }
}

/// Un autre nœud s'ouvre par la porte commune : le premier est gardé, et chacun a ses mots.
#[test]
fn saisie_364_ouvrir_un_autre_noeud_valide_le_premier() {
    let mut app = tableau();
    ouvrir(&mut app, "a");
    taper(&mut app, " tapé");
    ouvrir(&mut app, "b");
    taper(&mut app, " aussi");
    app.commit_editing();
    assert_eq!(texte(&app, "a").as_deref(), Some("le premier tapé"));
    assert_eq!(texte(&app, "b").as_deref(), Some("le second aussi"));
}

/// **Rouvrir le nœud où l'on écrit** ne rend pas le texte d'avant : la fermeture effacerait le neuf.
#[test]
fn saisie_364_rouvrir_le_meme_noeud_ne_rend_pas_l_ancien_texte() {
    let mut app = tableau();
    ouvrir(&mut app, "a");
    taper(&mut app, " tapé");
    ouvrir(&mut app, "a");
    taper(&mut app, " encore");
    app.commit_editing();
    assert_eq!(texte(&app, "a").as_deref(), Some("le premier tapé encore"));
}

/// **Vidée, la carte s'en va avec sa flèche** : l'étiquette de cette flèche ne s'ouvre pas dans le vide.
#[test]
fn saisie_364_rien_ne_s_ouvre_sur_un_noeud_parti_avec_la_carte_videe() {
    let mut app = tableau();
    ouvrir(&mut app, "a");
    if let Some(s) = app.editing_session.as_mut() {
        s.selection = Selection::all("le premier");
    }
    taper(&mut app, " ");
    ouvrir(&mut app, "f");
    assert_eq!(texte(&app, "a"), None, "la carte vidée est partie");
    let reste = texte(&app, "f").is_some();
    assert_eq!(ouverte(&app), reste.then_some("f"));
}

/// **`Ctrl+Z` dans l'ordre** : la pose du nœud neuf et ses mots d'un coup, puis la saisie d'avant.
#[test]
fn saisie_364_ctrl_z_defait_le_neuf_puis_la_saisie_d_avant() {
    type Pose = fn(&mut GlucoseApp);
    let poses: [(&str, Pose); 2] = [
        ("l'outil Texte", |app| {
            app.ui.active_tool = ActiveTool::Text;
            toucher(app, (700.0, 700.0));
        }),
        ("Répondre", |app| {
            app.store.set_selected_annotation_ids(vec!["a".into()]);
            app.repondre_au_noeud_choisi();
        }),
    ];
    for (nom, pose) in poses {
        let mut app = tableau();
        let noeuds = |app: &GlucoseApp| app.store.active_board().map(|b| b.annotations.len());
        let avant = noeuds(&app);
        ouvrir(&mut app, "a");
        taper(&mut app, "\ntapé\nsur\ntrois lignes");
        pose(&mut app);
        assert_ne!(ouverte(&app), Some("a"), "{nom}");
        taper(&mut app, "le neuf");
        app.commit_editing();
        assert_ne!(noeuds(&app), avant, "{nom}");
        app.annuler();
        assert_eq!(noeuds(&app), avant, "{nom} : la pose et ses mots d'un coup");
        let garde = texte(&app, "a");
        let voulu = "le premier\ntapé\nsur\ntrois lignes";
        assert_eq!(garde.as_deref(), Some(voulu), "{nom}");
        app.annuler();
        assert_eq!(texte(&app, "a").as_deref(), Some("le premier"), "{nom}");
        assert_eq!(noeuds(&app), avant, "{nom}");
    }
}

/// Un hasard qui se rejoue (xorshift).
struct Hasard(u64);

impl Hasard {
    fn sous(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 11) % n as u64) as usize
    }
}

/// Les gestes qui ne retirent aucun mot.
const GESTES: [Commande; 14] = [
    Commande::Repondre,
    Commande::NouvelOnglet,
    Commande::Grouper,
    Commande::Dupliquer,
    Commande::Echap,
    Commande::ToutChoisir,
    Commande::Empiler,
    Commande::PremierPlan,
    Commande::ToutCadrer,
    Commande::ModeZen,
    Commande::EntrerDansLaMembrane,
    Commande::SortirDeLaMembrane,
    Commande::VuePrecedente,
    Commande::CadrerLaSelection,
];

/// Au milieu de l'écran, loin des barres : leurs boutons ouvrent des fenêtres qui ne sont pas à l'épreuve.
fn sur_le_canevas(app: &GlucoseApp, monde: (f64, f64)) -> bool {
    let (x, y) = app.store.viewport().vers_l_ecran(monde);
    (200.0..1200.0).contains(&x) && (120.0..720.0).contains(&y)
}

fn un_geste(app: &mut GlucoseApp, h: &mut Hasard) -> String {
    let a_l_ecran = (200 + h.sous(1000), 120 + h.sous(600));
    let point = (app.store.viewport()).vers_le_monde((a_l_ecran.0 as f64, a_l_ecran.1 as f64));
    let ids: Vec<String> = (app.store.active_board().into_iter())
        .flat_map(|b| b.annotations.iter().map(|a| a.id().to_string()))
        .collect();
    match h.sous(6) {
        0 => {
            app.ui.active_tool = OUTILS[h.sous(OUTILS.len())];
            let outil = app.ui.active_tool;
            toucher(app, point);
            format!("{outil:?} en {point:?}")
        }
        1 if !ids.is_empty() => {
            let id = ids[h.sous(ids.len())].clone();
            ouvrir(app, &id);
            format!("ouvrir {id}")
        }
        2 if !ids.is_empty() => {
            let id = ids[h.sous(ids.len())].clone();
            let ici = app.store.project.active_board_id.clone();
            let boite = app.store.project.annotation(&ici, &id);
            if let Some(r) = boite.and_then(Annotation::rect) {
                let milieu = (r.left + r.width / 2.0, r.top + r.height / 2.0);
                if sur_le_canevas(app, milieu) {
                    toucher(app, milieu);
                    toucher(app, milieu);
                }
            }
            format!("deux touchers sur {id}")
        }
        3 => {
            toucher(app, point);
            format!("toucher {point:?}")
        }
        4 if !ids.is_empty() => {
            let id = ids[h.sous(ids.len())].clone();
            app.store.set_selected_annotation_ids(vec![id.clone()]);
            app.ecrire_sur_la_fleche();
            format!("choisir {id}, écrire sur la flèche")
        }
        _ => {
            let commande = GESTES[h.sous(GESTES.len())];
            app.executer(commande);
            format!("{commande:?}")
        }
    }
}

/// Tout ce qui se lit : le document entier, et la saisie ouverte.
fn tout_ce_qui_se_lit(app: &GlucoseApp) -> String {
    let mut tout: String = (app.store.project.boards.iter())
        .flat_map(|b| &b.annotations)
        .filter_map(|a| match a {
            Annotation::Arrow { text, .. } => text.clone(),
            autre => autre.own_text(),
        })
        .collect();
    if let Some(s) = &app.editing_session {
        tout.push_str(&s.buffer);
    }
    tout
}

/// **Au hasard : on tape, on fait n'importe quel geste, et chaque mot est dans le document ou à l'écran.**
#[test]
fn saisie_364_au_hasard_aucun_mot_ne_se_perd() {
    let mut tapes = 0;
    for graine in 1..=40_u64 {
        let mut h = Hasard(graine.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let (mut app, mut faits, mut mots) = (tableau(), Vec::new(), Vec::new());
        for rang in 0..40 {
            faits.push(un_geste(&mut app, &mut h));
            // Ce que fait chaque image avant de se peindre.
            app.valider_la_saisie_d_un_autre_tableau();
            if let Some(s) = app.editing_session.as_mut() {
                // Au bout : un mot choisi se remplacerait, et ce serait voulu.
                s.selection = Selection::at(s.buffer.len());
                let mot = format!("<{rang}>");
                faits.push(format!("taper {mot} dans {}", s.ann_id));
                taper(&mut app, &mot);
                mots.push(mot);
            }
            let tout = tout_ce_qui_se_lit(&app);
            for mot in &mots {
                assert!(tout.contains(mot), "graine {graine}, {mot} : {faits:#?}");
            }
        }
        tapes += mots.len();
    }
    assert!(tapes > 400, "presque rien de tapé : {tapes}");
}
