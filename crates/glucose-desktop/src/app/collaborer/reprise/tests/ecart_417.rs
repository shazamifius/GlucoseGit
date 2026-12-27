//! **🐞 417 — un écart qu'aucun geste d'ici n'explique n'est pas un travail** : ce qu'un fichier a perdu ou changé par un défaut
//! ne part pas chez les autres au retour ; la salle le rend.

use super::*;
use crate::app::collaborer::Corps;
use glucose_core::persist::histoire::{self, nature};
use glucose_core::types::{Annotation, Project};

/// Un défaut récrit l'état du document sans qu'aucun geste le dise : un instantané faux, à la suite de l'histoire.
fn un_defaut_ecrit(chemin: &Path, abimer: impl Fn(&mut Project)) {
    let mut o = histoire::ouvrir(&mut std::fs::File::open(chemin).unwrap()).unwrap();
    let gestes = o.gestes.len();
    abimer(&mut o.projet);
    let mut octets = std::fs::read(chemin).unwrap();
    let faux = histoire::contenu_instantane(&o.projet);
    octets.extend(o.chaine.encadrer(nature::INSTANTANE, &faux));
    std::fs::write(chemin, octets).unwrap();
    let relu = histoire::ouvrir(&mut std::fs::File::open(chemin).unwrap()).unwrap();
    assert_eq!((relu.gestes.len(), relu.fin_ignoree), (gestes, 0));
}

/// Ce qui se passe à chaque moment d'un retour.
struct Scene {
    nom: &'static str,
    /// Hors de portée de la salle, avant de fermer.
    seule: fn(&mut GlucoseApp),
    /// Un défaut, dans le fichier fermé.
    abimer: fn(&mut Project),
    rouvert: fn(&mut GlucoseApp),
    pendant_la_relecture: fn(&mut GlucoseApp),
}

const RIEN: Scene = Scene {
    nom: "",
    seule: |_| {},
    abimer: |_| {},
    rouvert: |_| {},
    pendant_la_relecture: |_| {},
};

/// Alice et Bob dans la salle, Alice ferme, rouvre, et revient.
fn revenir(scene: &Scene) -> GlucoseApp {
    let d = dossier(&format!("canevas-417-{}", scene.nom));
    let (mut app, chemin, _) = document_partage(&d);
    let base = app.store.project.clone();
    let de_bob = geste_de_bob(&base, "b0b-1");
    // Le fil les a prises : la salle a répondu à toutes.
    app.store.prendre_les_sortants();
    arrive(&mut app, 2, "b0b-1");
    app.attendre_la_borne();
    let retenu = souvenir(&d, &chemin).expect("retenu");
    assert!(retenu.vu.calme.is_some(), "la salle a tout");
    (scene.seule)(&mut app);
    image_suivante(&mut app);
    assert!(fermer(&mut app));
    drop(app);
    un_defaut_ecrit(&chemin, scene.abimer);
    let mut app = relancer(&d);
    (scene.rouvert)(&mut app);
    image_suivante(&mut app);
    let bob = Main::Participant {
        marque: "b0b".into(),
        nom: "Bob".into(),
    };
    let base = Corps::Base(Box::new(base));
    app.recueillir(1, "a1b2-1".into(), Main::Humain, base);
    app.recueillir(2, "b0b-1".into(), bob, Corps::Geste(de_bob));
    app.relire_la_salle();
    (scene.pendant_la_relecture)(&mut app);
    app.attendre_la_relecture();
    app.revenir_quand_la_salle_est_la(2);
    assert_eq!(entree(&app), Some(Entree::Dedans));
    app
}

/// Un défaut touche le fichier d'Alice ; elle le rouvre, écrit, et revient.
fn revenir_abime(nom: &'static str, abimer: fn(&mut Project)) -> GlucoseApp {
    revenir(&Scene {
        nom,
        abimer,
        rouvert: |app| noter(app, "c2", "écrit avant que la salle réponde"),
        ..RIEN
    })
}

fn texte(app: &GlucoseApp, id: &str) -> Option<String> {
    let t = &app.store.project.active_board_id;
    match app.store.project.annotation(t, id)? {
        Annotation::Text { text, .. } => Some(text.clone()),
        _ => None,
    }
}

/// Ce que ce retour envoie aux autres.
fn partis(app: &mut GlucoseApp) -> String {
    format!("{:?}", app.store.prendre_les_sortants())
}

#[test]
fn ecart_417_un_noeud_perdu_par_un_defaut_revient_de_la_salle() {
    let mut app = revenir_abime("perdu", |p| {
        p.boards[0].annotations.retain(|a| a.id() != "b0b-1");
    });
    let partis = partis(&mut app);
    assert!(
        !partis.contains("b0b-1"),
        "retiré chez les autres : {partis}"
    );
    assert!(partis.contains("c2"), "mon travail part");
    assert_eq!(texte(&app, "b0b-1").as_deref(), Some("posé de loin"));
}

#[test]
fn ecart_417_un_texte_change_par_un_defaut_reprend_celui_de_la_salle() {
    let mut app = revenir_abime("change", |p| {
        for a in &mut p.boards[0].annotations {
            match a {
                Annotation::Text { id, text, .. } if id == "b0b-1" => *text = "abîmé".into(),
                _ => {}
            }
        }
    });
    let partis = partis(&mut app);
    assert!(!partis.contains("abîmé"), "chez les autres : {partis}");
    assert_eq!(texte(&app, "b0b-1").as_deref(), Some("posé de loin"));
}

#[test]
fn ecart_417_un_noeud_de_trop_ne_part_pas_chez_les_autres() {
    let mut app = revenir_abime("de-trop", |p| {
        let fantome = Annotation::text("fantome", 0.0, 900.0, "né d'un défaut");
        p.boards[0].annotations.push(fantome);
    });
    assert!(!partis(&mut app).contains("fantome"));
}

fn supprimer(app: &mut GlucoseApp) {
    let t = app.store.project.active_board_id.clone();
    app.store.remove_annotations(&t, &["b0b-1"]);
}

fn deplacer(app: &mut GlucoseApp) {
    let t = app.store.project.active_board_id.clone();
    app.store.select_annotation("b0b-1".into(), false);
    app.store.move_selected(&t, 40.0, 0.0);
}

/// **Un vrai geste reste un travail**, quand qu'il se fasse : seule, le fichier rouvert, ou pendant que la salle se relit.
#[test]
fn ecart_417_un_vrai_geste_part_chez_les_autres() {
    type Geste = fn(&mut GlucoseApp);
    for (quoi, geste) in [("supprime", supprimer as Geste), ("deplace", deplacer)] {
        let scenes = [
            Scene {
                nom: "seule",
                seule: geste,
                ..RIEN
            },
            Scene {
                nom: "rouvert",
                rouvert: geste,
                ..RIEN
            },
            Scene {
                nom: "relecture",
                pendant_la_relecture: geste,
                ..RIEN
            },
        ];
        for scene in &scenes {
            let mut app = revenir(scene);
            let ou = format!("{quoi}, {}", scene.nom);
            assert!(partis(&mut app).contains("b0b-1"), "{ou} : rien ne part");
            let t = app.store.project.active_board_id.clone();
            let la = app.store.project.annotation(&t, "b0b-1").map(|a| a.x());
            let attendu = (quoi == "deplace").then_some(40.0);
            assert_eq!(la, attendu, "{ou}");
        }
    }
}
