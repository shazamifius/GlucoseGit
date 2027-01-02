//! **Ce qu'il faut pour que chaque fonction serve** (fiche 741) : un fichier perdu, un script lié, un rideau ouvert, un rangement
//! qu'on vient de faire. Sans ces scènes, l'épreuve ne savait pas dire si une trentaine de fonctions avaient un bouton.

use super::{un_tableau, Ecran};
use crate::app::non_lus::NonLu;
use crate::app::GlucoseApp;
use crate::commandes::barre::Barre;
use crate::commandes::Commande;
use crate::epreuve::Dossier;
use glucose_core::store::retour::Lieu;
use glucose_core::store::Store;
use glucose_core::types::{Annotation, Contour, FolderMirrorSource, Recadrage, Viewport};

type Geste = fn(&mut GlucoseApp);

/// Une situation : ce qui la crée, ce qu'on y choisit, et ce qui suit le choix.
pub(super) struct Scene(Geste, pub &'static [&'static str], Geste);

const RIEN: Geste = |_| {};

pub(super) const SCENES: [Scene; 16] = [
    Scene(une_planche, &[], RIEN),
    // Rangé à l'instant : le message porte « Revenir ».
    Scene(RIEN, &[], crate::interactions::ordre::tests::ranger),
    Scene(un_script_lie, &["s"], RIEN),
    Scene(un_dossier_du_disque, &["d"], RIEN),
    Scene(
        |app| changer(app, "t", |a| a.poser_le_contour(Some(Contour::Carre))),
        &["t"],
        RIEN,
    ),
    Scene(
        |app| changer(app, "t", |a| a.poser_le_halo(false)),
        &["t"],
        RIEN,
    ),
    Scene(une_photo_recadree, &["i"], RIEN),
    Scene(RIEN, &["i", "j"], |app| {
        let cases = Commande::StoryboardDeLaSelection;
        assert!(app.executer(cases), "des cases");
    }),
    // Une vidéo liée : son fichier est là, puis il n'y est plus.
    Scene(
        |app| {
            let ici = std::env::current_exe().expect("ce programme est un fichier");
            une_video_liee(app, &ici.to_string_lossy());
        },
        &["v"],
        RIEN,
    ),
    Scene(
        |app| une_video_liee(app, "/nulle/part/741.mp4"),
        &["v"],
        RIEN,
    ),
    Scene(
        |app| {
            let lien = "[https://exemple.fr/une-image](https://exemple.fr/une-image)";
            changer(app, "u", |a| ecrire(a, lien));
        },
        &["u"],
        RIEN,
    ),
    Scene(une_vue_qui_a_voyage, &[], |app| {
        app.ui.echelle_choisie = 125;
    }),
    // La fenêtre des liens, une copie choisie.
    Scene(RIEN, &["t"], |app| {
        assert!(app.executer(Commande::MontrerLesLiens), "la fenêtre");
        let la = app.store.active_board().expect("elle").annotations[0].id();
        let copie = vec![la.to_string()];
        app.store.set_selected_annotation_ids(copie);
    }),
    Scene(
        |app| {
            app.store.domaine_regarde = Some(un_domaine(&mut app.store));
            app.non_lus.attendent = vec![NonLu::une_reponse("t")];
        },
        &[],
        RIEN,
    ),
    Scene(
        |app| {
            let ici = app.store.project.active_board_id.clone();
            for n in 0..40 {
                app.store.add_board(format!("Le tableau {n}"));
            }
            app.store.set_active_board_id(&ici);
        },
        &[],
        RIEN,
    ),
    // Dans mon rideau : la bande dit à qui il est, et ramène à la membrane.
    Scene(RIEN, &["m"], |app| {
        app.entrer_dans_la_membrane();
        let creer = Commande::Barre(Barre::CreerUnRideau);
        assert!(app.executer(creer), "le rideau");
    }),
];

impl Scene {
    /// Cette situation, sur cet écran.
    pub fn jouer(&self, e: Ecran) -> GlucoseApp {
        let mut app = un_tableau(e);
        (self.0)(&mut app);
        super::choisir(&mut app, self.1, e);
        (self.2)(&mut app);
        super::poser(&mut app, e);
        app
    }
}

/// Un document qui a son fichier, et son histoire dedans.
pub(super) fn avec_un_fichier(e: Ecran, dossier: &Dossier) -> GlucoseApp {
    let mut app = un_tableau(e);
    app.naitre(dossier.join("carnet.glucose"), false, 1)
        .expect("un fichier à lui");
    super::poser(&mut app, e);
    app
}

/// Un domaine au catalogue.
pub(super) fn un_domaine(store: &mut Store) -> String {
    let allure = ("#60a5fa".to_string(), "●".to_string());
    store
        .creer_un_domaine("eau", allure, 1)
        .expect("un domaine")
}

fn changer(app: &mut GlucoseApp, id: &str, geste: impl FnOnce(&mut Annotation)) {
    let tableau = app.store.project.active_board_id.clone();
    app.store.update_annotation(&tableau, id, geste);
}

fn ecrire(a: &mut Annotation, mots: &str) {
    if let Annotation::Text { text, .. } = a {
        *text = mots.into();
    }
}

fn un_script_lie(app: &mut GlucoseApp) {
    let script = "### essai.py\n```python\nprint(1)\n```";
    changer(app, "s", |a| ecrire(a, script));
    (app.ui.script_a_son_fichier, app.ui.ancien_du_script) = (true, true);
}

fn un_dossier_du_disque(app: &mut GlucoseApp) {
    let ici = app.store.active_board_mut().expect("le tableau");
    ici.folders[0].mirror_source = Some(FolderMirrorSource {
        root_path: "/des/photos".into(),
        mode: "live".into(),
        last_scanned_at: 0,
        pattern: None,
        recursive: false,
        sort_by: None,
        pending_scan: true,
    });
    let dedans = ici.folders[0].child_board_id.clone();
    app.disque.objets.retenir_des_dossiers([dedans.as_str()]);
}

fn une_photo_recadree(app: &mut GlucoseApp) {
    let ici = app.store.active_board_mut().expect("le tableau");
    let photo = ici.images.iter_mut().find(|i| i.id == "i").expect("elle");
    photo.src = Some("une-photo".into());
    photo.crop = Recadrage::depuis_les_marges(0.1, 0.1, 0.1, 0.1);
}

fn une_video_liee(app: &mut GlucoseApp, chemin: &str) {
    app.disque.objets.laisser_dehors(chemin);
    let ici = app.store.active_board_mut().expect("le tableau");
    let film = ici.images.iter_mut().find(|i| i.id == "v").expect("elle");
    film.src = Some(chemin.into());
    film.video.a_cote = true;
}

/// On est parti d'ici, puis revenu d'un pas ; la vue n'est pas à 100 %.
fn une_vue_qui_a_voyage(app: &mut GlucoseApp) {
    let tableau = app.store.project.active_board_id.clone();
    let lieu = |x: f64| Lieu {
        tableau: tableau.clone(),
        vue: Viewport {
            x,
            y: 0.0,
            scale: 2.0,
        },
    };
    let histoire = &mut app.store.histoire_de_la_vue;
    histoire.noter(lieu(0.0));
    histoire.noter(lieu(10.0));
    histoire.reculer(lieu(20.0));
    app.store.set_viewport(&tableau, lieu(10.0).vue);
}

/// Une planche d'images sur ce tableau : de quoi la retirer.
pub(super) fn une_planche(app: &mut GlucoseApp) {
    let choix = glucose_core::gabarits::a_choisir(&app.store.project);
    let categories: Vec<&str> = choix[0].categories.iter().map(|c| c.0).collect();
    let quoi = (choix[0].id, categories.as_slice());
    let zones = glucose_core::store::zones::rangee(quoi, (9_000.0, 9_000.0));
    let b = app.store.project.active_board_id.clone();
    app.store.poser_les_zones(&b, zones);
}
