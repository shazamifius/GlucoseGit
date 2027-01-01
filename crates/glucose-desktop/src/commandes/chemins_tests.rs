//! **Où est chaque fonction, sur chaque écran** (fiche 739) : le nombre de gestes visibles pour l'atteindre, tiré de ce qui est
//! vraiment dessiné, dans les deux interfaces, au PC et au téléphone.
//!
//! Le 589 : « Réglages » n'avait aucun bouton au téléphone, et trois listes écrites à la main disaient le contraire. Ici le chemin se
//! calcule : chaque surface est posée par la fonction qui la dessine et qui répond au clic. Un menu caché — le clic droit, l'appui
//! long, deux touchers dans le vide — ne compte pas comme visible : rien à l'écran ne l'annonce.
//!
//! [`SANS_BOUTON`] nomme celles qui n'en ont aucun. Elle ne peut que raccourcir : une de plus fait tomber l'épreuve, une trouvée
//! aussi, jusqu'à ce que sa ligne parte. `GLUCOSE_CHEMINS=<dossier>` écrit la liste et tous les chemins.

use super::barre::tests::{de_la_fleche, de_la_selection};
use super::barre::{du_bouton, Barre, Chemin};
use super::Commande;
use crate::app::GlucoseApp;
use crate::dock::domains::DomainIntent;
use crate::dock::storyboard::StoryboardIntent;
use crate::dock::{handle_dock_click, panneau_sous, PanelClickResult, TabId};
use crate::interactions::geste_de_photo::GesteDePhoto;
use crate::params::Pointer;
use crate::ui::action_bar::layout_action_bar;
use crate::ui::boutons::layout_topbar;
use crate::ui::context_menu::{layout_context_menu, MenuAction, MenuRow};
use crate::ui::couleurs::layout_barre_de_couleur;
use crate::ui::neuve::rangee::{self, Geste};
use crate::ui::neuve::{coins, panneau};
use crate::ui::onglets::{Bouton, MenuDesOnglets};
use crate::ui::options_de_fleche::layout_options_de_fleche;
use crate::ui::question::{Reponse, Suite};
use crate::ui::{layout_tabs, rail, toast, UiAction};
use glucose_core::store::Store;
use glucose_core::types::{Annotation, BoardImage, CanvasFolder};
use scenes_tests::{avec_un_fichier, un_domaine, SCENES};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

mod scenes_tests;

const SANS_BOUTON: &str = include_str!("chemins_sans_bouton.txt");

#[derive(Clone, Copy)]
struct Ecran {
    nom: &'static str,
    neuve: bool,
    points: (f32, f32),
    doigt: bool,
}

const ECRANS: [Ecran; 4] = [
    Ecran {
        nom: "l'ancienne, au PC",
        neuve: false,
        points: (1_920.0, 1_080.0),
        doigt: false,
    },
    Ecran {
        nom: "l'ancienne, au téléphone",
        neuve: false,
        points: (360.0, 780.0),
        doigt: true,
    },
    Ecran {
        nom: "la neuve, au PC",
        neuve: true,
        points: (1_920.0, 1_080.0),
        doigt: false,
    },
    Ecran {
        nom: "la neuve, au téléphone",
        neuve: true,
        points: (360.0, 780.0),
        doigt: true,
    },
];

/// Ce qu'on a sous les yeux, et combien de nœuds il a fallu toucher pour y être.
const CHOIX: [&[&str]; 12] = [
    &[],
    &["t"],
    &["u"],
    &["t", "u"],
    &["f"],
    &["m"],
    &["i"],
    &["i", "j"],
    &["v"],
    &["d"],
    &["p"],
    &["s"],
];

/// Un de chaque sorte, deux tableaux, un pas défait et un à défaire.
fn un_tableau(e: Ecran) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    app.store = Store::new("chemins-739");
    let b = app.store.project.active_board_id.clone();
    app.store.add_board("Un second");
    app.store.set_active_board_id(&b);
    for (id, x, mots) in [
        ("t", 0.0, "un texte"),
        ("u", 400.0, "https://exemple.fr/une-image"),
        ("s", 800.0, "```python\nprint(1)\n```"),
    ] {
        app.store
            .add_annotation(&b, Annotation::text(id, x, 0.0, mots));
    }
    let mut fleche = Annotation::arrow("f", 0.0, 0.0, 400.0, 0.0);
    if let Annotation::Arrow {
        source_id,
        target_id,
        waypoints,
        ..
    } = &mut fleche
    {
        (*source_id, *target_id) = (Some("t".into()), Some("u".into()));
        waypoints.push(glucose_core::types::Point2D { x: 200.0, y: 90.0 });
    }
    app.store.add_annotation(&b, fleche);
    let membrane = Annotation::membrane("m", 0.0, 900.0, 600.0, 400.0);
    app.store.add_annotation(&b, membrane);
    for (id, x) in [("c", 20.0), ("e", 300.0)] {
        app.store
            .add_annotation(&b, Annotation::text(id, x, 950.0, "dedans"));
    }
    app.store
        .add_annotation(&b, Annotation::sticky("p", 1_200.0, 0.0, "un post-it"));
    for (id, x, film) in [("i", 0.0, false), ("j", 200.0, false), ("v", 400.0, true)] {
        let mut photo = BoardImage::new(id, x, 2_000.0, 100.0, 100.0);
        photo.is_video = film;
        if id == "i" {
            // De quoi aligner, normaliser, et rendre à l'origine.
            (photo.y, photo.height) = (2_040.0, 160.0);
            (photo.rotation, photo.opacite) = (30.0, 120);
        }
        app.store.add_image(&b, photo);
    }
    let mut dossier = CanvasFolder::new("d", "un dossier", "");
    // À l'écart : un dossier prend ce qu'il recouvre en naissant, et il avalait « t » et sa flèche.
    (dossier.x, dossier.y) = (5_000.0, 5_000.0);
    app.store.create_folder(&b, dossier);
    app.store
        .add_annotation(&b, Annotation::text("z", 0.0, 3_000.0, "défait"));
    app.store.undo();
    for id in ["t", "u", "s", "f", "m", "p"] {
        let la = app.store.project.annotation(&b, id);
        assert!(la.is_some(), "« {id} » n'est plus sur le tableau");
    }
    app.store.clear_selection();
    app.ui.scale_factor = 1.0;
    app.ui.au_doigt = e.doigt;
    app.ui.current_toast = None;
    if e.neuve {
        app.basculer_l_interface();
    }
    app
}

fn choisir(app: &mut GlucoseApp, choisis: &[&str], e: Ecran) {
    let du = |sortes: &str| -> Vec<String> {
        let d_ici = choisis.iter().filter(|c| sortes.contains(**c));
        d_ici.map(|c| c.to_string()).collect()
    };
    app.store.set_selected_image_ids(du("ijv"));
    app.store.set_selected_annotation_ids(du("tusfmp"));
    for d in du("d") {
        app.store.select_folder(d, false);
    }
    poser(app, e);
}

/// Ce que chaque image décide avant de peindre.
fn poser(app: &mut GlucoseApp, e: Ecran) {
    app.suivre_l_interface_neuve();
    let typo = &app.renderer.typography;
    crate::ui::neuve::decider(&mut app.ui, typo, &app.store, e.points);
}

/// Les chemins trouvés : pour chaque commande, le moins de gestes, et où.
#[derive(Default)]
struct Trouves {
    visibles: BTreeMap<String, (usize, String)>,
    au_menu: BTreeSet<String>,
    jouees: BTreeSet<String>,
}

impl Trouves {
    fn voir(&mut self, c: Commande, gestes: usize, ou: &str) {
        let neuf = (gestes, ou.to_string());
        let la = self.visibles.entry(c.id()).or_insert_with(|| neuf.clone());
        if gestes < la.0 {
            *la = neuf;
        }
    }

    fn bouton(&mut self, action: &UiAction, gestes: usize, ou: &str) {
        if let Chemin::Commande(c) = du_bouton(action) {
            self.voir(c, gestes, ou);
        }
    }
}

/// La barre du haut, ou la languette du téléphone ; les onglets.
fn en_haut(app: &mut GlucoseApp, e: Ecran, avant: usize, t: &mut Trouves) {
    let typo = &app.renderer.typography;
    if app.ui.rail.actif {
        app.ui.rail.ouvert = true;
        for b in &rail::layout_rail(&app.ui, typo, e.points).boutons {
            t.bouton(&b.action, avant + 2, "la languette");
        }
        app.ui.rail.ouvert = false;
    } else if app.ui.neuve.is_none() {
        let photos = app.store.nombre_d_images();
        for b in &layout_topbar(e.points.0, &app.ui, typo, photos).buttons {
            t.bouton(&b.action, avant + 1, "la barre");
        }
        t.voir(Commande::Reglages, avant + 1, "le mot GLUCOSE");
    }
    for o in layout_tabs(&app.store, &app.ui, typo, e.points.0) {
        match o.bouton {
            Bouton::Plus => t.bouton(&UiAction::AddBoard, avant + 1, "les onglets"),
            Bouton::Caches(_) => t.bouton(&UiAction::ListeDesOnglets, avant + 1, "les onglets"),
            Bouton::Onglet if o.fermer.is_some() => {
                t.bouton(&UiAction::CloseBoard(o.board_id), avant + 1, "les onglets");
            }
            Bouton::Onglet => {}
        }
    }
}

/// Les barres de ce qui est choisi : ses gestes, sa flèche, ses couleurs.
fn sous_un_choix(app: &GlucoseApp, e: Ecran, avant: usize, t: &mut Trouves) {
    let (store, typo) = (&app.store, &app.renderer.typography);
    let visible = app.ui.ecran_visible(e.points);
    let gestes = avant + 1;
    if let Some(b) = layout_action_bar(store, typo, (visible, 1.0), app.ui.origine_du_groupe) {
        for b in b.buttons {
            t.voir(de_la_selection(b.click), gestes, "la barre du choix");
        }
    }
    if let Some(b) = layout_options_de_fleche(store, typo, visible, 1.0) {
        for b in b.boutons {
            t.voir(de_la_fleche(b.action), gestes, "la barre de la flèche");
        }
    }
    if let Some(b) = layout_barre_de_couleur(store, typo, visible, 1.0) {
        for c in b.cases {
            let c = match c.roue {
                true => Commande::RoueDeCouleur,
                false => Commande::Couleur(c.teinte),
            };
            t.voir(c, gestes, "la barre des couleurs");
        }
        for c in b.contours.into_iter().flat_map(|c| c.cases) {
            t.voir(Commande::Entourer(c.voulu), gestes, "la barre des couleurs");
        }
    }
}

/// La rangée de la neuve, son tiroir, le menu du nom et ses tableaux.
fn dans_la_neuve(app: &mut GlucoseApp, e: Ecran, avant: usize, t: &mut Trouves) {
    for ouvert in [false, true] {
        let Some(n) = &mut app.ui.neuve else {
            return;
        };
        n.couleurs = ouvert;
        poser(app, e);
        let ouvert = app.ui.neuve.as_ref().is_some_and(|n| n.couleurs);
        let r = rangee::placer(&app.store, &app.ui, &app.renderer.typography, e.points);
        for c in r.into_iter().flat_map(|r| r.cases).filter(|c| !c.eteinte) {
            let gestes = avant + 1 + usize::from(ouvert);
            match &c.geste {
                Geste::Barre(action) => t.bouton(action, gestes, "la rangée du bas"),
                Geste::Commande(c) => t.voir(*c, gestes, "la rangée du bas"),
                Geste::Choix(clic) => t.voir(de_la_selection(*clic), gestes, "la rangée du bas"),
                Geste::Couleurs => {}
            }
        }
    }
    if let Some(n) = &mut app.ui.neuve {
        n.couleurs = false;
    }
    let id = app.store.project.active_board_id.clone();
    // « Partager » se compose quand on l'ouvre : ses lignes disent où en est le document.
    app.ouvrir_partager();
    (app.ui.context_menu_at, app.ui.onglets.menu) = (None, None);
    for (menu, gestes, ou) in [
        (
            MenuDesOnglets::Document(id.clone()),
            2,
            "le nom du document",
        ),
        (MenuDesOnglets::Tableaux(id), 3, "le nom, puis ses tableaux"),
        (MenuDesOnglets::Partager, 2, "Partager"),
    ] {
        let Some(p) = panneau::placer(&app.store, &app.ui, Some(&menu), e.points) else {
            panic!("« {ou} » n'a pas ouvert son panneau");
        };
        let lignes = p.groupes.iter().flat_map(|g| &g.lignes).map(|l| l.action);
        for c in lignes
            .chain(p.pied.iter().map(|p| p.0))
            .filter_map(de_l_entree)
        {
            t.voir(c, avant + gestes, ou);
        }
    }
}

/// La commande d'une ligne ; un geste sur ce tableau-ci vaut celle qui agit sur le tableau qu'on regarde.
fn de_l_entree(action: MenuAction) -> Option<Commande> {
    match action {
        MenuAction::SupprimerOnglet => Some(Commande::Barre(Barre::SupprimerLOnglet)),
        MenuAction::TousLesTableaux => Some(Commande::Barre(Barre::ListeDesOnglets)),
        autre => autre.commande(),
    }
}

/// **Les fenêtres qu'un bouton ouvre**, lues telles qu'elles se posent : le mot d'une ligne, et la commande qu'elle vaut.
fn dans_les_fenetres(e: Ecran, t: &mut Trouves) {
    type Ouvrir = fn(&mut GlucoseApp);
    type Lignes = &'static [(&'static str, Commande)];
    let fenetres: [(Commande, &str, usize, Ouvrir, Lignes); 3] = [
        (
            Commande::Reglages,
            "Réglages",
            1,
            |app| app.montrer_les_reglages(),
            &[
                ("Minicarte…", Commande::Minicarte),
                ("Version et mises à jour…", Commande::MisesAJour),
                ("Copie de secours en .md…", Commande::CopieMd),
            ],
        ),
        (
            Commande::Reglages,
            "Réglages, puis Essais",
            2,
            |app| app.montrer_les_essais(None),
            &[
                ("Interface neuve", Commande::InterfaceNeuve),
                ("Texte nu", Commande::TexteNu),
            ],
        ),
        (
            Commande::Collaborer,
            "Collaborer",
            1,
            |app| app.montrer_collaborer(),
            &[(
                "Les programmes de cette machine…",
                Commande::OublierLesAgents,
            )],
        ),
    ];
    for (par, ou, gestes, ouvrir, lignes) in fenetres {
        let Some((avant, _)) = t.visibles.get(&par.id()).cloned() else {
            continue;
        };
        let mut app = un_tableau(e);
        ouvrir(&mut app);
        let choix = match app.ui.question {
            Some((q, Suite::Reglages | Suite::Essais | Suite::Collaborer)) => q.choix,
            _ => panic!("« {ou} » n'a pas ouvert sa fenêtre"),
        };
        for (mot, commande) in lignes {
            let la = |(m, r): &(String, Reponse)| m == mot && *r != Reponse::Annuler;
            assert!(choix.iter().any(la), "« {mot} » n'est plus dans {ou}");
            t.voir(*commande, avant + gestes, ou);
        }
    }
}

/// Les points d'un rectangle, de ce pas.
fn grille((a, b): ((f32, f32), (f32, f32)), pas: f32) -> impl Iterator<Item = (f32, f32)> {
    let rangs = move |de: f32, a: f32| {
        (0..=((a - de) / pas).max(0.0) as usize).map(move |i| de + i as f32 * pas)
    };
    rangs(a.0, b.0).flat_map(move |x| rangs(a.1, b.1).map(move |y| (x, y)))
}

/// **Dans un tiroir ouvert**, un doigt partout : ce que ses boutons demandent, quand c'est aussi une commande. Les nombres de Trier et les
/// planches à poser n'en sont pas.
fn dans_les_tiroirs(e: Ecran, t: &mut Trouves) {
    for tiroir in [
        TabId::Plugins,
        TabId::Storyboard,
        TabId::Domains,
        TabId::Organize,
        TabId::Pomodoro,
        TabId::Preset,
    ] {
        let Some((avant, _)) = t
            .visibles
            .get(&Commande::Barre(Barre::Tiroir(tiroir)).id())
            .cloned()
        else {
            continue;
        };
        let mut app = un_tableau(e);
        choisir(&mut app, &["i", "j"], e);
        assert!(app.executer(Commande::StoryboardDeLaSelection), "des cases");
        app.store.domaine_regarde = Some(un_domaine(&mut app.store));
        scenes_tests::une_planche(&mut app);
        app.executer(Commande::Barre(Barre::Tiroir(tiroir)));
        if !app.dock_manager.is_open(tiroir) {
            app.executer(Commande::Barre(Barre::Tiroir(tiroir)));
        }
        // Ce que chaque image lui dit, et ce que ces cases rendent possible.
        (app.dock_manager.storyboard).suivre(&app.store, &app.ui.storyboard);
        t.jouees.extend(offertes(&app));
        let ecran = app.screen_frame(e.points.0, e.points.1);
        // D'abord où est le tiroir, d'un pas large ; puis partout dedans, d'un pas plus petit que le moindre bouton.
        let (mut haut_gauche, mut bas_droit) = (e.points, (0.0_f32, 0.0_f32));
        for (x, y) in grille(((0.0, 0.0), e.points), 40.0) {
            let ici = Pointer { x, y };
            if panneau_sous(&app.dock_manager, &app.store, ecran, ici).is_some() {
                haut_gauche = (haut_gauche.0.min(x), haut_gauche.1.min(y));
                bas_droit = (bas_droit.0.max(x), bas_droit.1.max(y));
            }
        }
        let debut = (haut_gauche.0 - 40.0, haut_gauche.1 - 40.0);
        for (x, y) in grille((debut, (bas_droit.0 + 40.0, bas_droit.1 + 40.0)), 10.0) {
            let (store, typo) = (&app.store, &app.renderer.typography);
            let ici = Pointer { x, y };
            let c = match handle_dock_click(&mut app.dock_manager, store, typo, ecran, ici) {
                Some(PanelClickResult::InstallPlugin) => Commande::InstallerUnPlugin,
                Some(PanelClickResult::ManagePlugins) => Commande::GererLesPlugins,
                Some(PanelClickResult::Storyboard(StoryboardIntent::Lire(_))) => {
                    Commande::LireLeStoryboard
                }
                Some(PanelClickResult::Storyboard(StoryboardIntent::Planches)) => {
                    Commande::ExporterLesPlanches
                }
                // « voir » l'allume, et l'éteint quand il l'est.
                Some(PanelClickResult::Domain(DomainIntent::Regarder(_))) => {
                    Commande::NePlusRegarder
                }
                Some(PanelClickResult::Reglage(r)) => Commande::Barre(Barre::Reglage(r)),
                _ => continue,
            };
            t.voir(c, avant + 1, "dans son tiroir");
        }
    }
}

/// Le menu caché : clic droit, appui long, deux touchers. Il ne compte pas, mais il se dit.
fn au_menu(app: &GlucoseApp, e: Ecran, t: &mut Trouves) {
    let id = app.store.project.active_board_id.clone();
    for menu in [None, Some(MenuDesOnglets::Sur(id))] {
        let kit = (&app.renderer.typography, &app.ui);
        let ou = ((200.0, 200.0), menu.as_ref());
        let pose = layout_context_menu(&app.store, kit, ou, e.points, 1.0, e.doigt);
        for r in pose.into_iter().flat_map(|m| m.rows) {
            if let MenuRow::Item { action, .. } = r {
                t.au_menu.extend(de_l_entree(action).map(Commande::id));
            }
        }
    }
}

/// Ce qui ferait quelque chose, là.
fn offertes(app: &GlucoseApp) -> impl Iterator<Item = String> + '_ {
    let la = Commande::toutes()
        .into_iter()
        .filter(|c| app.s_applique(*c));
    la.map(Commande::id)
}

/// La bande d'une membrane où l'on est entré : la toucher, puis « Entrer ».
fn la_bande(app: &mut GlucoseApp, e: Ecran, t: &mut Trouves) {
    crate::ui::rideaux::decider(&mut app.ui, &app.store, app.focus.membrane());
    for b in crate::ui::rideaux::places(&app.ui, e.points) {
        let milieu = (b.0 + b.2 / 2.0, b.1 + b.3 / 2.0);
        if let Some(action) = crate::ui::rideaux::clic(milieu, e.points, &app.ui) {
            t.bouton(&action, 3, "la bande de la membrane");
        }
    }
}

/// Le bouton d'un message. « Annuler » n'y défait qu'une suppression : il ne compte pas pour la commande.
fn dans_le_message(app: &GlucoseApp, avant: usize, t: &mut Trouves) {
    let message = app.ui.current_toast.as_ref();
    if message.and_then(|m| m.bouton) == Some(toast::Bouton::Revenir) {
        t.voir(Commande::DefaireLeRangement, avant + 1, "le message");
    }
}

/// « 2 réponses » : la pastille de l'ancienne, le coin de la neuve.
fn les_reponses(app: &GlucoseApp, e: Ecran, avant: usize, t: &mut Trouves) {
    let coins = coins::placer(&app.ui, &app.renderer.typography, e.points.0);
    if app.pastille_des_reponses().is_some() || coins.is_some_and(|c| c.reponses.is_some()) {
        t.voir(Commande::ReponseSuivante, avant + 1, "« 2 réponses »");
    }
}

fn chemins(e: Ecran) -> Trouves {
    let mut t = Trouves::default();
    for choisis in CHOIX {
        let mut app = un_tableau(e);
        choisir(&mut app, choisis, e);
        let avant = choisis.len();
        en_haut(&mut app, e, avant, &mut t);
        sous_un_choix(&app, e, avant, &mut t);
        dans_la_neuve(&mut app, e, avant, &mut t);
        au_menu(&app, e, &mut t);
        t.jouees.extend(offertes(&app));
    }
    let dossier = crate::epreuve::Dossier::nouveau("chemins-741");
    let scenes = SCENES.iter().map(|s| (s.1.len(), s.jouer(e)));
    for (avant, mut app) in scenes.chain([(0, avec_un_fichier(e, &dossier))]) {
        en_haut(&mut app, e, avant, &mut t);
        sous_un_choix(&app, e, avant, &mut t);
        dans_le_message(&app, avant, &mut t);
        les_reponses(&app, e, avant, &mut t);
        la_bande(&mut app, e, &mut t);
        dans_la_neuve(&mut app, e, avant, &mut t);
        au_menu(&app, e, &mut t);
        t.jouees.extend(offertes(&app));
    }
    // Entré dans la membrane : la toucher, puis « Entrer ».
    let mut app = un_tableau(e);
    choisir(&mut app, &["m"], e);
    app.entrer_dans_la_membrane();
    if app.focus.membrane().is_some() {
        la_bande(&mut app, e, &mut t);
        au_menu(&app, e, &mut t);
        t.jouees.extend(offertes(&app));
    }
    dans_les_fenetres(e, &mut t);
    dans_les_tiroirs(e, &mut t);
    t
}

/// **Ce que ce poste ne peut pas montrer**, et pourquoi : la loi d'une commande le dit par `cfg!`, que l'épreuve ne peut pas
/// changer. Au téléphone, ce qu'Android n'a pas ; partout, ce que seul Windows a, ou une version publiée.
fn absente(c: Commande, doigt: bool) -> Option<&'static str> {
    use Commande as C;
    match c {
        C::ModeReference
        | C::PleinEcran
        | C::DossierDuDisque
        | C::RetrouverLeFichier
        | C::VoirCeQuiPart
        | C::BarreDuSysteme
        | C::OublierLesAgents
            if doigt =>
        {
            Some("n'existe pas au téléphone")
        }
        C::BarreDuSysteme if !cfg!(windows) => Some(SOUS_WINDOWS),
        C::JournalTechnique | C::VoirCeQuiPart if crate::telemetrie::serveur().is_none() => {
            Some("dans une version publiée seulement")
        }
        _ => None,
    }
}

/// Celles d'une même famille ne font qu'une ligne : neuf signets, huit couleurs, quatre sens.
fn famille(id: &str) -> String {
    const FAMILLES: [&str; 12] = [
        "pousser.",
        "aligner.",
        "distribuer.",
        "signet.aller.",
        "signet.poser.",
        "relation.",
        "operateur.",
        "couleur.",
        "normaliser.",
        "tri.",
        "disposition.",
        "timer.",
    ];
    let roue = id == "couleur.roue";
    (FAMILLES.iter().filter(|_| !roue))
        .find(|f| id.starts_with(**f))
        .map_or_else(|| id.to_string(), |f| format!("{f}*"))
}

/// Ce que la liste doit dire de cet écran : chaque fonction sans bouton, et s'il reste un menu caché. Une famille ne fait une
/// ligne que si aucun de ses membres n'a de bouton.
fn sans_bouton(t: &Trouves, doigt: bool) -> BTreeMap<String, &'static str> {
    let vues: BTreeSet<String> = t.visibles.keys().map(|id| famille(id)).collect();
    let mut sans: BTreeMap<String, &'static str> = BTreeMap::new();
    for c in Commande::toutes() {
        let id = c.id();
        let dit = match absente(c, doigt) {
            Some(pourquoi) => pourquoi,
            None if t.visibles.contains_key(&id) => continue,
            None if t.au_menu.contains(&id) => MENU,
            None if t.jouees.contains(&id) => NOM,
            None => JAMAIS,
        };
        let seule = vues.contains(&famille(&id));
        let la = sans.entry(if seule { id } else { famille(&id) });
        // Une famille se dit par son membre le mieux placé : un post-it ordinaire l'est déjà, les quatre autres sont au menu.
        let rang = |d: &str| [MENU, NOM, JAMAIS].iter().position(|m| *m == d);
        la.and_modify(|d| {
            if rang(dit) < rang(d) {
                *d = dit;
            }
        })
        .or_insert(dit);
    }
    sans
}

const MENU: &str = "menu caché";
/// Écrit dans la liste, tenue sous Linux ; sous Windows, la fonction est au menu.
const SOUS_WINDOWS: &str = "sous Windows seulement";
const NOM: &str = "son nom ou sa touche";
const JAMAIS: &str = "jamais en scène ici";

/// La liste écrite : un écran par titre, une fonction par ligne.
fn liste_ecrite() -> BTreeMap<String, BTreeMap<String, String>> {
    let mut liste: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    let mut ecran = String::new();
    for l in SANS_BOUTON.lines().map(str::trim) {
        if let Some(titre) = l.strip_prefix("== ") {
            ecran = titre.to_string();
        } else if let Some((id, dit)) = l.split_once(" : ") {
            let la = liste.entry(ecran.clone()).or_default();
            let dit = if cfg!(windows) && dit == SOUS_WINDOWS {
                MENU
            } else {
                dit
            };
            la.insert(id.to_string(), dit.to_string());
        }
    }
    liste
}

/// **Chaque fonction a un bouton visible, ou elle est nommée** ; et la liste ne peut que raccourcir.
#[test]
fn chemins_739_ce_qui_n_a_pas_de_bouton_est_nomme() {
    let (ecrite, mut ecarts) = (liste_ecrite(), Vec::new());
    let (mut neuve, mut tous) = (String::new(), String::new());
    // Chaque écran se joue seul, les quatre ensemble.
    let joues: Vec<(Ecran, Trouves)> = std::thread::scope(|s| {
        let fils = ECRANS.map(|e| (e, s.spawn(move || chemins(e))));
        let fini = fils.map(|(e, f)| (e, f.join().expect("un écran joué jusqu'au bout")));
        fini.into()
    });
    for (e, t) in joues {
        assert!(
            t.visibles.len() > 25,
            "{} : {} seulement",
            e.nom,
            t.visibles.len()
        );
        // Le 589 : sans la case « Réglages » de la languette, le téléphone n'y menait plus.
        let reglages = t.visibles.get(&Commande::Reglages.id()).map(|v| v.0);
        assert!(reglages.is_some_and(|g| g <= 2), "{} : {reglages:?}", e.nom);
        let sans = sans_bouton(&t, e.doigt);
        // Une fonction que rien ne met en scène ne se juge pas : une scène de plus, dans `scenes_tests.rs`.
        for (id, _) in sans.iter().filter(|(_, dit)| **dit == JAMAIS) {
            ecarts.push(format!("{} : aucune scène où « {id} » serve", e.nom));
        }
        let vide = BTreeMap::new();
        let la = ecrite.get(e.nom).unwrap_or(&vide);
        _ = writeln!(neuve, "== {}", e.nom);
        for (id, dit) in &sans {
            _ = writeln!(neuve, "{id} : {dit}");
            match la.get(id) {
                None => ecarts.push(format!(
                    "{} : « {id} » n'a plus aucun bouton ({dit})",
                    e.nom
                )),
                Some(avant) if avant != dit => {
                    ecarts.push(format!(
                        "{} : « {id} », {avant} avant, {dit} à présent",
                        e.nom
                    ));
                }
                Some(_) => {}
            }
        }
        for id in la.keys().filter(|id| !sans.contains_key(*id)) {
            ecarts.push(format!(
                "{} : « {id} » a son bouton, retire sa ligne",
                e.nom
            ));
        }
        _ = writeln!(tous, "== {}", e.nom);
        for (id, (gestes, ou)) in t.visibles.iter().filter(|(id, _)| !sans.contains_key(*id)) {
            _ = writeln!(tous, "{id} : {gestes}, {ou}");
        }
    }
    if let Ok(dossier) = std::env::var("GLUCOSE_CHEMINS") {
        let dossier = std::path::Path::new(&dossier);
        std::fs::write(dossier.join("sans_bouton.txt"), neuve).expect("la liste");
        std::fs::write(dossier.join("chemins.txt"), tous).expect("les chemins");
    }
    assert!(ecarts.is_empty(), "{}", ecarts.join("\n"));
}

/// Une commande armée au doigt se lit comme les autres : son identifiant est stable.
#[test]
fn chemins_739_une_famille_ne_cache_personne() {
    assert_eq!(famille("signet.aller.4"), "signet.aller.*");
    assert_eq!(famille(&Commande::RoueDeCouleur.id()), "couleur.roue");
    let recadrer = Commande::ArmerLaPhoto(GesteDePhoto::Recadrer).id();
    assert_eq!(famille(&recadrer), recadrer);
}
