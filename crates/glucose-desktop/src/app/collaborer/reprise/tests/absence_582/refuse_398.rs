//! 🐞 398 — **La salle refuse que j'écrive** : on y revient, elle l'emporte partout, et l'écran le dit.

use super::*;

const PLUS_D_ICI: &str = "Ton code ne fait plus que regarder";

/// Alice est dans la salle ; ce qu'elle vient d'écrire n'en a pas encore de numéro.
fn alice_ecrit(d: &Path) -> (GlucoseApp, Project) {
    let (mut app, _, _) = document_partage(d);
    let base = app.store.project.clone();
    let tableau = app.store.project.active_board_id.clone();
    let sien = Annotation::text("sien", 0.0, 9000.0, "pas parti");
    app.store.add_annotation(&tableau, sien);
    image_suivante(&mut app);
    (app, base)
}

fn la(app: &GlucoseApp, id: &str) -> bool {
    let p = &app.store.project;
    p.annotation(&p.active_board_id, id).is_some()
}

/// Ses derniers mots n'y sont plus, ceux de Bob arrivent, la phrase dit où retrouver les siens, et rien ne part ensuite.
#[test]
fn refus_398_la_salle_l_emporte_et_l_ecran_le_dit() {
    let (mut app, base) = alice_ecrit(&dossier("refus-398"));
    app.la_salle_refuse("ce code ne fait que lire");
    assert_eq!(entree(&app), Some(Entree::Revient));
    assert!(app.store.lecteur(), "en attendant, elle regarde");
    la_salle_rejoue(&mut app, &base, &cinq_gestes(&base));
    assert!(!la(&app, "sien"), "la salle ne l'a pas");
    assert!(la(&app, "abs2"), "ce que Bob a posé");
    assert!(app.store.lecteur());
    let dit = app.ui.toast_message().unwrap_or_default().to_string();
    assert!(dit.starts_with(PLUS_D_ICI), "{dit}");
    assert!(dit.contains("Time Machine"), "{dit}");
    app.store.partager_les_gestes();
    assert!(app.store.prendre_les_sortants().is_empty());
}

/// Rien n'attendait : la phrase ne parle d'aucune perte.
#[test]
fn refus_398_sans_rien_en_route_rien_n_est_dit_perdu() {
    let (mut app, _, _) = document_partage(&dossier("refus-398-rien"));
    let base = app.store.project.clone();
    app.la_salle_refuse("ce code ne fait que lire");
    la_salle_rejoue(&mut app, &base, &[]);
    let dit = app.ui.toast_message().unwrap_or_default().to_string();
    assert!(dit.starts_with(PLUS_D_ICI), "{dit}");
    assert!(!dit.contains("Time Machine"), "{dit}");
}

/// **Une panne n'est pas un refus** : la salle pleine, une erreur du serveur, un mot inconnu, un réseau absent (le fil d'ici ne
/// joint personne) laissent écrire, et ce qui n'est pas parti attend.
#[test]
fn refus_398_une_panne_ne_met_personne_en_lecteur() {
    let pannes = [
        "ce canevas partagé est plein",
        "seul l'administrateur peut faire cela",
        "message trop gros",
        "Internal Server Error",
        "ce code ne fait que lire, ou presque",
        "",
    ];
    for panne in pannes {
        let (mut app, _) = alice_ecrit(&dossier("refus-398-panne"));
        let dedans = entree(&app);
        app.une_nouvelle(crate::salle::lien::Nouvelle::Refus(panne.into()));
        assert!(!app.store.lecteur(), "« {panne} »");
        assert_eq!(entree(&app), dedans, "« {panne} » : il n'en sort pas");
        assert!(la(&app, "sien"), "« {panne} »");
        app.store.partager_les_gestes();
        let attend = app
            .store
            .partage
            .as_ref()
            .is_some_and(|p| p.en_attente() > 0);
        assert!(attend, "« {panne} » : il attend toujours de partir");
    }
}
