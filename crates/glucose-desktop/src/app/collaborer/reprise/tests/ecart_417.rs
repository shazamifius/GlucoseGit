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
    /// Autant de journées sans réseau, Glucose rouvert et fermé à chacune.
    jours: usize,
    rouvert: fn(&mut GlucoseApp),
    pendant_la_relecture: fn(&mut GlucoseApp),
}

const RIEN: Scene = Scene {
    nom: "",
    seule: |_| {},
    abimer: |_| {},
    jours: 0,
    rouvert: |_| {},
    pendant_la_relecture: |_| {},
};

/// Alice et Bob dans la salle, Alice ferme, rouvre, et revient.
fn revenir(scene: &Scene) -> GlucoseApp {
    let d = dossier(&format!("canevas-417-{}", scene.nom));
    let (mut app, chemin, _) = document_partage(&d);
    let base = app.store.project.clone();
    let sa_lettre = nom_de_la_base(&app);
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
    for jour in 0..scene.jours {
        let mut app = relancer(&d);
        assert_eq!(entree(&app), Some(Entree::Revient), "sans réseau");
        une_journee(&mut app, jour);
        assert!(fermer(&mut app));
    }
    let mut app = relancer(&d);
    (scene.rouvert)(&mut app);
    image_suivante(&mut app);
    let bob = Main::Participant {
        marque: "b0b".into(),
        nom: "Bob".into(),
    };
    let base = Corps::Base(Box::new(base));
    app.recueillir(1, sa_lettre, Main::Humain, base);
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

/// Chaque sorte de geste, sur ce qui date de la veille, de l'avant-veille, ou d'avant l'absence.
fn une_journee(app: &mut GlucoseApp, jour: usize) {
    let t = app.store.project.active_board_id.clone();
    let jadis = |n: usize| format!("jour{}", jour.wrapping_sub(n));
    noter(app, &format!("jour{jour}"), "écrit sans réseau");
    image_suivante(app);
    if jour > 0 {
        app.store.select_annotation(jadis(1), false);
        app.store.move_selected(&t, 500.0, 0.0);
        image_suivante(app);
    }
    match jour {
        2 => {
            let deux = app.store.add_board("Deux");
            let note = Annotation::text("dans-deux", 0.0, 0.0, "l'autre onglet");
            app.store.add_annotation(&deux, note);
            app.store.set_active_board_id(t);
        }
        3 => app.store.ecrire_le_texte(&t, "c1", "récrit sans réseau"),
        4 => {
            app.store.remove_annotations(&t, &["jour0"]);
        }
        5 => {
            app.store.select_annotation(jadis(3), false);
            app.store.move_selected(&t, 7.0, 0.0);
            image_suivante(app);
            assert!(app.store.undo());
        }
        _ => {}
    }
    image_suivante(app);
}

/// **Une semaine sans réseau, Glucose fermé chaque soir** : tout part, et rien n'est pris pour un écart ; un défaut d'avant
/// cette semaine, lui, en reste un.
#[test]
fn ecart_417_une_semaine_sans_reseau_part_entiere() {
    for perdu in [false, true] {
        let abimer: fn(&mut Project) = match perdu {
            true => |p| p.boards[0].annotations.retain(|a| a.id() != "b0b-1"),
            false => |_| {},
        };
        let mut app = revenir(&Scene {
            nom: if perdu { "semaine-abimee" } else { "semaine" },
            abimer,
            jours: 7,
            ..RIEN
        });
        let dit = app.ui.toast_message().unwrap_or_default().to_string();
        assert_eq!(dit.contains("sans que tu y aies touché"), perdu, "{dit}");
        let partis = partis(&mut app);
        for mot in ["jour1", "jour6", "dans-deux", "récrit sans réseau"] {
            assert!(partis.contains(mot), "{mot} : {partis}");
        }
        assert!(!partis.contains("b0b-1"), "il ne l'a pas touché");
        assert_eq!(texte(&app, "b0b-1").as_deref(), Some("posé de loin"));
        assert_eq!(texte(&app, "c1").as_deref(), Some("récrit sans réseau"));
        assert_eq!(texte(&app, "jour0"), None, "supprimé");
        let t = app.store.project.active_board_id.clone();
        for jour in 1..6 {
            let la = app.store.project.annotation(&t, &format!("jour{jour}"));
            assert_eq!(la.map(|a| a.x()), Some(510.0), "jour{jour} glissé");
        }
    }
}
