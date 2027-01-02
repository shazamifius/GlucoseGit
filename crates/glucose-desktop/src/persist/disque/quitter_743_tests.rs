//! **Fermer ne demande rien** (fiches 686, 693 et 743) : ce qui pourrait perdre un travail sans nom, cas par cas.

use super::*;
use crate::persist::close::{Apres, Ensuite, AILLEURS};
use crate::persist::documents::{les_documents, nom_de};
use crate::ui::question::Reponse;
use glucose_core::types::Annotation;

/// Glucose chez lui, un travail sans nom entier dans son brouillon.
fn sans_nom(nom: &str) -> (GlucoseApp, PathBuf) {
    let d = dossier(nom);
    let mut app = GlucoseApp::new();
    app.habiter(&d);
    noter(&mut app, "un", "ma liste");
    app.consigner();
    e(&app).synchroniser().unwrap();
    (app, d)
}

fn brouillons(d: &Path) -> Vec<PathBuf> {
    les_documents(&d.join("brouillons"))
}

fn ranges(d: &Path) -> Vec<String> {
    let mut noms: Vec<String> = (les_documents(&d.join("documents")).iter())
        .map(|p| nom_de(p))
        .collect();
    noms.sort();
    noms
}

fn relance(d: &Path) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    app.habiter(d);
    app.retrouver_le_travail(None);
    app
}

/// **Il manque des changements au brouillon** : la question vient, rien ne se range ; « les perdre » ne perd qu'eux. Le brouillon
/// entier partait avec.
#[test]
fn quitter_743_perdre_le_dernier_changement_garde_tout_le_reste() {
    for croix in [true, false] {
        let (mut app, d) = sans_nom(&format!("quitter-743-plein-{croix}"));
        e(&app).laisser_la_place(Some(0));
        e(&app).faire_tomber(crate::persist::scribe::chute::Lieu::Abri, usize::MAX);
        noter(&mut app, "deux", "refusé");
        match croix {
            true => app.fermer_puis(Apres::Quitter),
            false => app.laisser_puis(Ensuite::Vierge),
        }
        let (q, _) = app.ui.question.as_ref().expect("la question vient");
        assert!(q.texte.contains("ton dernier changement"), "{}", q.texte);
        assert!(q.texte.contains("le reste est gardé"), "{}", q.texte);
        assert!(ranges(&d).is_empty() && !app.ui.fermer_la_fenetre);
        // « Réessayer », refusé encore : elle revient, et ne demande pas de nom.
        app.repondre_a_la_question(Some(Reponse::Oui));
        assert!(app.ui.question.is_some());
        app.repondre_a_la_question(Some(Reponse::Non));
        assert!(app.ui.question.is_none());
        assert_eq!(app.ui.fermer_la_fenetre, croix);
        drop(app);
        assert_eq!(brouillons(&d).len(), 1, "son brouillon est là");
        assert_eq!(textes(&relance(&d)), ["un"]);
    }
}

/// « Réessayer », la place revenue : il se range, tout y est. « Enregistrer ailleurs » : là où on l'a dit, et l'on part.
#[test]
fn quitter_743_reessayer_et_enregistrer_ailleurs() {
    for ailleurs in [true, false] {
        let (mut app, d) = sans_nom(&format!("quitter-743-reessayer-{ailleurs}"));
        e(&app).laisser_la_place(Some(0));
        noter(&mut app, "deux", "refusé");
        app.fermer_puis(Apres::Quitter);
        let la = match ailleurs {
            true => d.join("sur-la-cle.glucose"),
            false => d.join("documents/ma liste.glucose"),
        };
        if ailleurs {
            // Un disque plein refuse aussi la copie qu'on y pose : la clé, elle, a de la place.
            crate::dialogue::epreuve::choisir(Some(vec![la.clone()]));
        }
        e(&app).laisser_la_place(None);
        app.repondre_a_la_question(Some(if ailleurs { AILLEURS } else { Reponse::Oui }));
        app.suivre_les_fichiers_choisis();
        assert!(app.ui.fermer_la_fenetre);
        drop(app);
        relu(&d, &la, &["un", "deux"], "tout y est");
        assert!(brouillons(&d).is_empty());
    }
}

/// **Le dossier des documents refuse** : on part quand même, le brouillon reste, et se rouvre. Le refus ne fait pas de double.
#[test]
fn quitter_743_un_rangement_refuse_garde_le_brouillon() {
    for croix in [true, false] {
        let (mut app, d) = sans_nom(&format!("quitter-743-refus-{croix}"));
        std::fs::write(d.join("documents"), b"un fichier a la place du dossier").unwrap();
        match croix {
            true => app.fermer_puis(Apres::Quitter),
            false => app.laisser_puis(Ensuite::Vierge),
        }
        assert!(app.ui.question.is_none());
        assert_eq!(app.ui.fermer_la_fenetre, croix);
        drop(app);
        assert_eq!(textes(&relance(&d)), ["un"]);
    }
}

/// **Rien n'a pu naître, nulle part** : la fenêtre ne part pas, et la question dit que tout se perdrait. La place revenue,
/// « Réessayer » le range.
#[test]
fn quitter_743_ce_qui_n_est_nulle_part_se_demande() {
    let d = dossier("quitter-743-nulle-part");
    let mut app = GlucoseApp::new();
    app.habiter(&d);
    std::fs::write(d.join("brouillons"), b"").unwrap();
    std::fs::write(d.join("documents"), b"").unwrap();
    noter(&mut app, "un", "ma liste");
    for quitte in [true, false] {
        match quitte {
            true => app.fermer_puis(Apres::Quitter),
            false => app.laisser_puis(Ensuite::Vierge),
        }
        let (q, _) = app.ui.question.as_ref().expect("la question vient");
        assert!(q.titre.contains("nulle part") && q.texte.contains("tout est perdu"));
        app.repondre_a_la_question(Some(Reponse::Annuler));
        assert!(!app.ui.fermer_la_fenetre);
        assert_eq!(textes(&app), ["un"]);
    }
    app.fermer_puis(Apres::Quitter);
    std::fs::remove_file(d.join("documents")).unwrap();
    app.repondre_a_la_question(Some(Reponse::Oui));
    assert!(app.ui.fermer_la_fenetre);
    drop(app);
    relu(&d, &d.join("documents/ma liste.glucose"), &["un"], "rangé");
}

/// **Une carte posée, qui dit encore « Nouveau texte »** quand on ferme, n'est pas un travail ; déplacée, elle en est un.
#[test]
fn quitter_743_rien_d_ecrit_dans_une_carte_neuve() {
    for deplacee in [false, true] {
        let d = dossier(&format!("quitter-743-neuve-{deplacee}"));
        let mut app = GlucoseApp::new();
        app.habiter(&d);
        noter(&mut app, "c", crate::interactions::tools::NEW_TEXT);
        if deplacee {
            let t = app.store.project.active_board_id.clone();
            app.store.set_selected_annotation_ids(vec!["c".into()]);
            app.store.move_selected(&t, 300.0, 0.0);
        }
        app.consigner();
        assert_eq!(brouillons(&d).len(), 1, "la prémisse");
        app.fermer_puis(Apres::Quitter);
        assert!(app.ui.fermer_la_fenetre);
        drop(app);
        assert!(brouillons(&d).is_empty());
        let noms = ranges(&d);
        assert_eq!(noms.len(), usize::from(deplacee), "{noms:?}");
        assert!(!noms.iter().any(|n| n.contains("Nouveau")), "{noms:?}");
    }
}

/// **Une carte ouverte puis refermée sans un mot ne laisse rien**, pas même un brouillon ; un texte effacé, si : il est dans la
/// Time Machine.
#[test]
fn quitter_743_rien_d_ecrit_ne_laisse_rien() {
    for un_mot in [false, true] {
        let d = dossier(&format!("quitter-743-vide-{un_mot}"));
        let mut app = GlucoseApp::new();
        app.habiter(&d);
        noter(&mut app, "c", if un_mot { "un mot" } else { "" });
        app.consigner();
        assert_eq!(brouillons(&d).len(), 1, "la prémisse : il en est né un");
        app.start_text_edit("c".into(), String::new());
        app.fermer_puis(Apres::Quitter);
        assert!(app.ui.fermer_la_fenetre && textes(&app).is_empty());
        drop(app);
        assert!(brouillons(&d).is_empty());
        assert_eq!(ranges(&d).len(), usize::from(un_mot), "{:?}", ranges(&d));
    }
}

/// **Deux Glucose ferment ensemble, avec les mêmes premiers mots** : deux documents, chacun entier.
#[test]
fn quitter_743_deux_fenetres_ne_s_effacent_pas() {
    let d = dossier("quitter-743-deux");
    let depart = std::sync::Barrier::new(2);
    std::thread::scope(|s| {
        for n in 0..2 {
            let (d, depart) = (&d, &depart);
            s.spawn(move || {
                let mut app = GlucoseApp::new();
                app.habiter(d);
                noter(&mut app, "titre", "ma liste");
                noter(&mut app, &format!("de-{n}"), "à moi");
                app.consigner();
                e(&app).synchroniser().unwrap();
                depart.wait();
                app.fermer_puis(Apres::Quitter);
                assert!(app.ui.fermer_la_fenetre);
            });
        }
    });
    assert_eq!(ranges(&d), ["ma liste", "ma liste 2"]);
    let mut vus: Vec<String> = (les_documents(&d.join("documents")).iter())
        .flat_map(|p| textes(&rouvrir(&d, p)))
        .filter(|t| t != "titre")
        .collect();
    vus.sort();
    assert_eq!(vus, ["de-0", "de-1"]);
    assert!(brouillons(&d).is_empty());
}

/// **Le disque est plein, et le brouillon a tout** : il prend son nom sans rien recopier ni rien écrire, et l'on part sans un mot.
#[cfg(unix)]
#[test]
fn quitter_743_un_disque_plein_n_empeche_pas_de_ranger() {
    use std::os::unix::fs::MetadataExt;
    let (mut app, d) = sans_nom("quitter-743-entier");
    let numero = |p: &Path| std::fs::metadata(p).unwrap().ino();
    let avant = numero(&e(&app).chemin);
    e(&app).laisser_la_place(Some(0));
    app.fermer_puis(Apres::Quitter);
    let titre = app.ui.question.as_ref().map(|(q, _)| &q.titre);
    assert!(app.ui.fermer_la_fenetre && titre.is_none(), "{titre:?}");
    drop(app);
    let la = d.join("documents/ma liste.glucose");
    assert_eq!(numero(&la), avant, "le même fichier, pas une copie");
    assert!(brouillons(&d).is_empty());
    relu(&d, &la, &["un"], "entier");
}

/// Rangé, il reste à soi : une autre fenêtre ne peut pas l'écrire, et il continue de s'écrire sous son nouveau nom.
#[test]
fn quitter_743_range_il_reste_a_soi() {
    let (mut app, d) = sans_nom("quitter-743-a-soi");
    assert!(app.ranger_dans_les_documents());
    let la = d.join("documents/ma liste.glucose");
    assert!(crate::persist::verrou::tenu_ailleurs(&la));
    noter(&mut app, "deux", "ensuite");
    assert!(app.fermer_le_document());
    relu(&d, &la, &["un", "deux"], "la suite aussi");
}

/// La carte d'accueil récrite par la main, comme au premier lancement : elle est le seul texte du document.
fn dans_la_carte_d_accueil(nom: &str, dit: &str) -> (GlucoseApp, PathBuf) {
    let d = dossier(nom);
    let mut app = GlucoseApp::new();
    app.habiter(&d);
    let accueil = glucose_core::store::BIENVENUE;
    let t = app.store.project.active_board_id.clone();
    let la = app.store.project.annotation(&t, accueil);
    let avant = la.and_then(Annotation::own_text).expect("elle est là");
    app.start_text_edit(accueil.into(), avant);
    app.editing_session.as_mut().expect("on écrit").buffer = dit.into();
    (app, d)
}

/// 🔴 **Le premier lancement : on écrit dans la carte d'accueil, et nulle part ailleurs** (🐞 672). Par toutes les portes, ces mots
/// restent, sous leur nom. Ils s'effaçaient, sans une question et sans retour.
#[test]
fn quitter_672_ce_qu_on_ecrit_dans_la_carte_d_accueil_reste() {
    use glucose_core::salle::code::Code;
    type Porte = fn(&mut GlucoseApp, &Path);
    // Poser une mise à jour passe par `fermer_puis`, comme la croix.
    let portes: [(&str, Porte); 4] = [
        ("fermer", |app, _| app.fermer_puis(Apres::Quitter)),
        ("nouveau", |app, _| app.laisser_puis(Ensuite::Vierge)),
        ("ouvrir", |app, d| {
            let autre = d.join("autre.glucose");
            let mut lui = GlucoseApp::new();
            noter(&mut lui, "x", "un autre");
            lui.save_to(autre.clone());
            drop(lui);
            app.laisser_puis(Ensuite::Ouvrir(autre));
        }),
        ("rejoindre", |app, _| {
            app.laisser_puis(Ensuite::Rejoindre(Code::neuf([7; 32])))
        }),
    ];
    for (i, (porte, partir)) in portes.into_iter().enumerate() {
        for dessous in [false, true] {
            let accueil = crate::mots_d_accueil::ses_textes()[1];
            let dit = match dessous {
                true => format!("{accueil}\n\nAppeler Lina"),
                false => "Mes courses".to_string(),
            };
            let (mut app, d) = dans_la_carte_d_accueil(&format!("quitter-672-{i}-{dessous}"), &dit);
            partir(&mut app, &d);
            drop(app);
            let nom = if dessous {
                "Appeler Lina"
            } else {
                "Mes courses"
            };
            assert_eq!(ranges(&d), [nom], "{porte}, dessous {dessous}");
            let la = les_documents(&d.join("documents"));
            let mut relu = GlucoseApp::new();
            relu.open_from(la[0].clone());
            let b = relu.store.active_board().expect("un tableau");
            let mots: Vec<_> = b
                .annotations
                .iter()
                .filter_map(Annotation::own_text)
                .collect();
            assert!(mots.contains(&dit), "{porte} : {mots:?}");
        }
    }
}

/// Ouverte puis refermée telle quelle, elle n'est le travail de personne : rien ne reste.
#[test]
fn quitter_672_la_carte_d_accueil_seulement_lue_ne_laisse_rien() {
    let accueil = crate::mots_d_accueil::ses_textes()[1];
    let (mut app, d) = dans_la_carte_d_accueil("quitter-672-lue", accueil);
    app.fermer_puis(Apres::Quitter);
    assert!(app.ui.fermer_la_fenetre);
    drop(app);
    assert!(brouillons(&d).is_empty() && ranges(&d).is_empty());
}

/// Jetée sans qu'on y ait touché, elle n'est toujours le travail de personne ; récrite puis jetée, ses mots restent à reprendre.
#[test]
fn quitter_672_la_carte_d_accueil_jetee_intacte_ne_laisse_rien() {
    let accueil = crate::mots_d_accueil::ses_textes()[1];
    for (dit, reste) in [(accueil, 0), ("Mes courses", 1)] {
        let (mut app, d) = dans_la_carte_d_accueil(&format!("quitter-672-jetee-{reste}"), dit);
        let t = app.store.project.active_board_id.clone();
        let carte = glucose_core::store::BIENVENUE;
        app.store.select_annotation(carte.into(), false);
        app.delete_selection();
        assert!(app.store.project.annotation(&t, carte).is_none(), "jetée");
        app.fermer_puis(Apres::Quitter);
        drop(app);
        let la = brouillons(&d).len() + ranges(&d).len();
        assert_eq!(la, reste, "« {dit} »");
    }
}
