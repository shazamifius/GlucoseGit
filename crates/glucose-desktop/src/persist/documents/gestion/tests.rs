//! DOCUMENTS-2 — renommer, dupliquer, supprimer, et l'appui long qui y mène.

use super::*;
use crate::interactions::question::tests::repondre;
use crate::ui::question::Reponse;
use glucose_core::types::Annotation;

/// Un dossier à soi, effacé à la fin.
struct Bac(PathBuf);

impl Bac {
    fn neuf(nom: &str) -> Self {
        let d = std::env::temp_dir().join(format!("glucose-gestion-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("un dossier d'épreuve");
        Self(d)
    }
    fn documents(&self) -> PathBuf {
        self.0.join("documents")
    }
}

impl Drop for Bac {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Glucose au téléphone, dans ce dossier, avec « Canevas 1 » rangé et **ouvert**, qui porte
/// un texte.
fn avec_un_document_ouvert(bac: &Bac) -> (GlucoseApp, PathBuf) {
    let mut app = GlucoseApp::new();
    app.habiter(&bac.0);
    app.ui.documents_ranges = true;
    let board = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&board, Annotation::text("t1", 0.0, 0.0, "à garder"));
    app.consigner();
    app.nouveau_document();
    let chemin = bac.documents().join("Canevas 1.glucose");
    assert!(chemin.exists(), "rangé");
    app.open_from(chemin.clone());
    assert_eq!(app.project_path.as_deref(), Some(chemin.as_path()));
    (app, chemin)
}

/// Le texte `id` est-il dans le document de ce fichier ? Lu par une autre application.
/// **La liste des documents, si elle est posée** : la palette des documents (RECENTS-2).
pub(super) fn la_liste(app: &GlucoseApp) -> Option<&crate::ui::question::Question> {
    match &app.ui.question {
        Some((q, Suite::Palette(e))) if e.but == crate::commandes::palette::But::Ouvrir => Some(q),
        _ => None,
    }
}

fn porte(chemin: &Path, id: &str) -> bool {
    let mut lecteur = GlucoseApp::new();
    lecteur.open_from(chemin.to_path_buf());
    lecteur
        .store
        .active_board()
        .is_some_and(|b| b.annotations.iter().any(|a| a.id() == id))
}

#[test]
fn test_documents_2_un_nom_se_valide_ou_dit_pourquoi() {
    assert_eq!(nom_valide("  Planches Lina "), Ok("Planches Lina".into()));
    assert_eq!(
        nom_valide("Lina.glucose"),
        Ok("Lina".into()),
        "l'extension tapée ne se double pas"
    );
    for refuse in [
        "", "   ", "a/b", "a\\b", "a:b", "..", ".cache", "fin.", "a\u{7}b",
    ] {
        assert!(nom_valide(refuse).is_err(), "« {refuse} » est refusé");
    }
    let long = "é".repeat(LONGUEUR_MAX + 1);
    assert!(nom_valide(&long).is_err(), "trop long");
    assert!(
        nom_valide(&"é".repeat(LONGUEUR_MAX)).is_ok(),
        "à la limite, oui"
    );
    assert!(
        format!("{}.{FILE_EXTENSION}", "\u{10348}".repeat(LONGUEUR_MAX)).len() <= 255,
        "même en caractères de quatre octets, le fichier tient en 255"
    );
}

#[test]
fn test_documents_2_la_copie_prend_le_premier_nom_libre() {
    let bac = Bac::neuf("copie");
    let x = bac.0.join("X.glucose");
    let premier = |x: &Path| noms_de_copie(x).next();
    assert_eq!(premier(&x), Some(bac.0.join("X copie.glucose")));
    std::fs::write(bac.0.join("X copie.glucose"), b"x").expect("écrire");
    assert_eq!(premier(&x), Some(bac.0.join("X copie 2.glucose")));
}

/// **🐞 116 — la copie n'écrase pas un nom pris entre-temps** : le nom qu'on croyait libre est
/// pris quand la copie arrive (ici, d'avance) ; elle le refuse d'un seul geste et prend le
/// suivant ; ce qui était là garde ses octets, et aucun voisin ne traîne.
#[test]
fn bug_116_la_copie_saute_un_nom_pris_entre_temps() {
    let bac = Bac::neuf("copie-course");
    let x = bac.0.join("X.glucose");
    std::fs::write(&x, b"original").expect("écrire");
    let (pris, libre) = (
        bac.0.join("X copie.glucose"),
        bac.0.join("X copie 2.glucose"),
    );
    std::fs::write(&pris, b"d'un autre").expect("écrire");
    let nom = crate::persist::atomic::copier_sous_un_nom_libre(&x, [pris.clone(), libre.clone()])
        .expect("copié");
    assert_eq!(nom, libre);
    assert_eq!(
        std::fs::read(&pris).expect("lire"),
        b"d'un autre",
        "rien d'écrasé"
    );
    assert_eq!(std::fs::read(&libre).expect("lire"), b"original");
    let restes = std::fs::read_dir(&bac.0).expect("lire").count();
    assert_eq!(restes, 3, "aucun voisin temporaire ne reste");
}

/// **Renommer un document fermé** : le fichier change de nom, rien d'autre ; la liste revient.
#[test]
fn test_documents_2_renommer_un_document_ferme() {
    let bac = Bac::neuf("renommer");
    let (mut app, chemin) = avec_un_document_ouvert(&bac);
    app.adopter_un_document_vierge();
    app.renommer_le_document(&chemin, "Planches Lina");
    let cible = bac.documents().join("Planches Lina.glucose");
    assert!(
        cible.exists() && !chemin.exists(),
        "le fichier a changé de nom"
    );
    assert!(porte(&cible, "t1"), "son contenu l'a suivi");
    let Some(liste) = la_liste(&app) else {
        panic!("la liste revient");
    };
    assert!(
        liste.texte.starts_with("Renommé « Planches Lina »."),
        "et dit ce qui vient d'arriver : {}",
        liste.texte
    );
}

/// **Un nom pris ou refusé se redemande**, avec ce qu'on avait tapé ; aucun fichier ne bouge.
#[test]
fn test_documents_2_un_nom_pris_ou_refuse_se_redemande() {
    let bac = Bac::neuf("pris");
    let (mut app, chemin) = avec_un_document_ouvert(&bac);
    let autre = bac.documents().join("Lina.glucose");
    std::fs::write(&autre, b"un autre").expect("écrire");
    for tape in ["Lina", "a/b"] {
        app.renommer_le_document(&chemin, tape);
        let Some((question, Suite::Renommer(_))) = &app.ui.question else {
            panic!("« {tape} » : le nom se redemande");
        };
        let champ = question.champ.as_ref().expect("un champ");
        assert_eq!(champ.texte, tape, "ce qu'on avait tapé reste");
        assert!(!question.texte.is_empty(), "et la question dit pourquoi");
        assert!(chemin.exists(), "rien n'a bougé");
    }
    assert_eq!(
        std::fs::read(&autre).expect("lire"),
        b"un autre",
        "jamais écrasé"
    );
}

/// **Renommer le document ouvert** : il continue de s'écrire sous son nouveau nom, histoire
/// comprise, et l'ancien fichier s'en va.
#[test]
fn test_documents_2_renommer_le_document_ouvert() {
    let bac = Bac::neuf("ouvert");
    let (mut app, chemin) = avec_un_document_ouvert(&bac);
    app.renommer_le_document(&chemin, "Planches");
    let cible = bac.documents().join("Planches.glucose");
    assert_eq!(app.project_path.as_deref(), Some(cible.as_path()));
    assert!(!chemin.exists(), "l'ancien s'en va");
    let board = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&board, Annotation::text("t2", 0.0, 50.0, "après"));
    app.consigner();
    app.adopter_un_document_vierge();
    assert!(porte(&cible, "t1") && porte(&cible, "t2"), "tout y est");
}

/// **Dupliquer le document ouvert** porte jusqu'à son dernier geste.
#[test]
fn test_documents_2_dupliquer_porte_le_dernier_geste() {
    let bac = Bac::neuf("dupliquer");
    let (mut app, chemin) = avec_un_document_ouvert(&bac);
    let board = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&board, Annotation::text("t2", 0.0, 50.0, "le dernier"));
    app.dupliquer_le_document(&chemin);
    let copie = bac.documents().join("Canevas 1 copie.glucose");
    assert!(porte(&copie, "t2"), "la copie porte le dernier geste");
    assert_eq!(
        app.project_path.as_deref(),
        Some(chemin.as_path()),
        "on reste sur l'original"
    );
}

/// **Supprimer** : le fichier s'en va ; le document ouvert est d'abord remplacé.
#[test]
fn test_documents_2_supprimer() {
    let bac = Bac::neuf("supprimer");
    let (mut app, chemin) = avec_un_document_ouvert(&bac);
    app.supprimer_le_document(&chemin);
    assert!(!chemin.exists(), "supprimé");
    assert!(
        app.project_path.is_none(),
        "un document vierge l'a remplacé"
    );
    assert!(la_liste(&app).is_some(), "la liste revient");
}

/// **Un appui long sur un document de la liste** demande ce qu'on en fait — sans l'ouvrir.
#[test]
fn test_documents_2_l_appui_long_sur_la_liste_demande_quoi_faire() {
    let bac = Bac::neuf("appui");
    let (mut app, chemin) = avec_un_document_ouvert(&bac);
    app.adopter_un_document_vierge();
    app.choisir_un_document();
    let (question, _) = app.ui.question.clone().expect("la liste");
    let (w, h) = app.taille_de_la_fenetre();
    let placee = crate::ui::question::placer(
        &question,
        &app.renderer.typography,
        (w, h),
        app.ui.scale_factor,
    );
    let ((x, y, bw, bh), _, _) = placee
        .boutons
        .iter()
        .find(|(_, _, r)| *r == Reponse::Choix(0))
        .expect("Canevas 1")
        .clone();
    let ici = winit::dpi::PhysicalPosition::new(f64::from(x + bw / 2.0), f64::from(y + bh / 2.0));
    let doigt = |phase| winit::event::Touch {
        device_id: winit::event::DeviceId::dummy(),
        phase,
        location: ici,
        force: None,
        id: 1,
    };
    app.toucher(&doigt(winit::event::TouchPhase::Started));
    let maintenant = std::time::Instant::now();
    if let Some(appui) = &mut app.toucher.appui {
        appui.echeance = maintenant;
        assert_eq!(app.attente_de_l_appui(), Some(0), "elle relit les doigts");
    }
    app.attente_de_l_appui();
    app.toucher(&doigt(winit::event::TouchPhase::Ended));
    let Some((question, Suite::Gerer(vise))) = &app.ui.question else {
        panic!("la question de l'appui long est posée");
    };
    assert_eq!(vise, &chemin);
    assert_eq!(question.titre, "« Canevas 1 »");
    assert!(app.project_path.is_none(), "rien ne s'est ouvert");
}

/// **Supprimer demande « Supprimer », et rien d'autre** : « Annuler » ne touche à rien et rend
/// la liste ; seul le oui efface.
#[test]
fn test_documents_2_seul_le_oui_supprime() {
    let bac = Bac::neuf("annuler");
    let (mut app, chemin) = avec_un_document_ouvert(&bac);
    app.adopter_un_document_vierge();
    app.gerer_un_document(chemin.clone());
    repondre(&mut app, Reponse::Choix(2));
    assert!(matches!(app.ui.question, Some((_, Suite::Supprimer(_)))));
    repondre(&mut app, Reponse::Annuler);
    assert!(chemin.exists(), "« Annuler » ne supprime rien");
    assert!(la_liste(&app).is_some(), "la liste revient");
    app.gerer_un_document(chemin.clone());
    repondre(&mut app, Reponse::Choix(2));
    repondre(&mut app, Reponse::Oui);
    assert!(!chemin.exists(), "« Supprimer » supprime");
}

/// **Le nom écrit dans le champ est celui que prend le document**, de la question de l'appui
/// long jusqu'au fichier ; il s'ouvre tout sélectionné.
#[test]
fn test_documents_2_le_nom_du_champ_va_jusqu_au_fichier() {
    let bac = Bac::neuf("champ");
    let (mut app, chemin) = avec_un_document_ouvert(&bac);
    app.adopter_un_document_vierge();
    app.gerer_un_document(chemin.clone());
    repondre(&mut app, Reponse::Choix(0));
    let Some((question, Suite::Renommer(_))) = &mut app.ui.question else {
        panic!("le nom se demande");
    };
    let champ = question.champ.as_mut().expect("un champ");
    assert_eq!(champ.texte, "Canevas 1");
    assert_eq!(
        champ.selection,
        Selection::all("Canevas 1"),
        "tout sélectionné"
    );
    champ.texte = "Neuf".into();
    repondre(&mut app, Reponse::Oui);
    assert!(bac.documents().join("Neuf.glucose").exists() && !chemin.exists());
}

/// **`renommer_sans_ecraser` n'écrase jamais**, même appelé sans vérifier avant.
#[test]
fn test_documents_2_renommer_n_ecrase_jamais() {
    let bac = Bac::neuf("ecraser");
    let (a, b) = (bac.0.join("a.glucose"), bac.0.join("b.glucose"));
    std::fs::write(&a, b"a").expect("écrire");
    std::fs::write(&b, b"b").expect("écrire");
    assert!(crate::persist::atomic::renommer_sans_ecraser(&a, &b).is_err());
    assert_eq!(std::fs::read(&b).expect("lire"), b"b", "intact");
    assert!(a.exists(), "et la source reste");
}

/// **Dupliquer attend le scribe** : retenu pendant que le dernier geste attend dans sa file, il
/// est relâché un peu plus tard — la copie, partie avant, l'aurait manqué.
#[test]
fn test_documents_2_dupliquer_attend_le_scribe() {
    let bac = Bac::neuf("course");
    let (mut app, chemin) = avec_un_document_ouvert(&bac);
    let relache = app
        .disque
        .ecriture
        .as_ref()
        .expect("une écriture")
        .retenir();
    let board = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&board, Annotation::text("t3", 0.0, 90.0, "dans la file"));
    let lacher = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(300));
        let _ = relache.send(());
    });
    app.dupliquer_le_document(&chemin);
    let _ = lacher.join();
    let copie = bac.documents().join("Canevas 1 copie.glucose");
    assert!(porte(&copie, "t3"), "la copie a attendu le scribe");
}

/// **🐞 115 — dupliquer ne copie pas ce que le scribe n'a pas pu écrire** : son fil tombé, la
/// duplication s'arrête et le dit, comme la fermeture ; aucune copie, l'original intact.
#[test]
fn bug_115_dupliquer_s_arrete_si_le_scribe_echoue() {
    let bac = Bac::neuf("scribe-tombe");
    let (mut app, chemin) = avec_un_document_ouvert(&bac);
    let avant = std::fs::read(&chemin).expect("l'original");
    app.disque
        .ecriture
        .as_ref()
        .expect("une écriture")
        .faire_tomber(crate::persist::scribe::chute::Lieu::Tour, usize::MAX);
    app.dupliquer_le_document(&chemin);
    let copie = bac.documents().join("Canevas 1 copie.glucose");
    assert!(
        !copie.exists(),
        "aucune copie d'un document peut-être incomplet"
    );
    assert_eq!(
        std::fs::read(&chemin).expect("l'original"),
        avant,
        "l'original intact"
    );
    let dit = match &app.ui.question {
        Some((_, Suite::Palette(e))) => e.note.clone().unwrap_or_default(),
        _ => String::new(),
    };
    assert!(dit.contains("pas été dupliqué"), "elle le dit : {dit:?}");
}

/// **🐞 120 — une écriture ratée ne passe pas pour faite** : refusée (un disque plein), la
/// synchronisation le dit à qui l'attend, jusqu'à ce que ce soit écrit. Et la duplication, qui s'y fie
/// (🐞 115), s'arrête.
#[test]
fn bug_120_une_ecriture_ratee_ne_passe_pas_pour_faite() {
    let bac = Bac::neuf("ecriture-ratee");
    let (mut app, chemin) = avec_un_document_ouvert(&bac);
    let board = app.store.project.active_board_id.clone();
    let geste = |app: &mut GlucoseApp, id: &str| {
        app.disque
            .ecriture
            .as_ref()
            .expect("une écriture")
            .laisser_la_place(Some(0));
        let t = Annotation::text(id, 0.0, 200.0, "refusé par le disque");
        app.store.add_annotation(&board, t);
        app.consigner();
    };
    geste(&mut app, "t-refuse");
    let ecriture = app.disque.ecriture.as_ref().expect("une écriture");
    assert!(
        ecriture.synchroniser().is_err(),
        "l'échec se dit à qui attend"
    );
    assert!(
        ecriture.synchroniser().is_err(),
        "à chaque fois, tant que rien n'est écrit"
    );
    ecriture.laisser_la_place(None);
    assert!(ecriture.synchroniser().is_ok(), "la place revenue");
    geste(&mut app, "t-refuse-2");
    app.dupliquer_le_document(&chemin);
    assert!(
        !bac.documents().join("Canevas 1 copie.glucose").exists(),
        "aucune copie d'un document dont une écriture a raté"
    );
}

/// **🐞 119 — renommer le document ouvert n'écrase jamais** : le nom visé est pris entre la
/// question et la copie (ici, d'avance, sans le regard de la liste) ; le scribe le refuse dans le
/// geste même, le refus se dit, ce qui portait ce nom garde ses octets, le document reste où il
/// était.
#[test]
fn bug_119_renommer_le_document_ouvert_n_ecrase_pas() {
    let bac = Bac::neuf("renommer-ouvert");
    let (mut app, chemin) = avec_un_document_ouvert(&bac);
    let pris = bac.documents().join("Pris.glucose");
    std::fs::write(&pris, b"d'un autre").expect("écrire");
    let dit = app.changer_de_nom(&chemin, &pris).expect_err("refusé");
    assert!(dit.contains("prendre ce nom"), "le refus se dit : {dit}");
    assert_eq!(
        std::fs::read(&pris).expect("lire"),
        b"d'un autre",
        "rien d'écrasé"
    );
    assert_eq!(
        app.project_path.as_deref(),
        Some(chemin.as_path()),
        "il reste où il était"
    );
    // Fermé, pour qu'une autre application le lise : il est tenu tant qu'il est ouvert.
    app.adopter_un_document_vierge();
    assert!(porte(&chemin, "t1"), "et il garde ce qu'il porte");
}

/// **🐞 119 — un document sans fichier ne naît pas par-dessus un nom pris** en changeant de nom :
/// il n'a rien à copier, il refuse.
#[test]
fn bug_119_sans_fichier_il_ne_nait_pas_par_dessus() {
    let bac = Bac::neuf("renommer-sans-fichier");
    let mut app = GlucoseApp::new();
    let pris = bac.0.join("Pris.glucose");
    std::fs::write(&pris, b"d'un autre").expect("écrire");
    app.changer_le_nom_du_document(pris.clone());
    assert_eq!(
        std::fs::read(&pris).expect("lire"),
        b"d'un autre",
        "rien d'écrasé"
    );
    assert_eq!(app.project_path, None, "il n'a pas pris ce nom");
}

/// **🐞 496 : un document au nom le plus long que le disque accepte se duplique**, deux fois, se met de côté, et reçoit sa
/// copie de secours — dont le rappel tient aussi. Son nom cède la place qu'il faut, jamais au milieu d'une lettre.
#[test]
fn bug_496_un_nom_tres_long_a_ses_copies() {
    use crate::persist::{copies, recuperation};
    let bac = Bac::neuf("nom-long-496");
    for nom in ["n".repeat(247), "é".repeat(123)] {
        let x = bac.0.join(format!("{nom}.glucose"));
        std::fs::write(&x, b"original").expect("un nom légal");
        for fin in [" copie.glucose", " copie 2.glucose"] {
            let copie = crate::persist::atomic::copier_sous_un_nom_libre(&x, noms_de_copie(&x));
            let copie = copie.expect("dupliqué");
            assert!(copie.to_string_lossy().ends_with(fin), "{copie:?}");
            assert_eq!(std::fs::read(&copie).expect("lue"), b"original");
        }
        let mut fichier = std::fs::File::open(&x).expect("ouvert");
        let fin = recuperation::mettre_de_cote(&mut fichier, &x, (2, 8), &bac.0).expect("la fin");
        assert_eq!(std::fs::read(fin).expect("lue"), b"iginal");
        let secours = copies::nom_de_la_copie(&nom, copies::Raison::Allegement, 1_790_000_000_000);
        assert!(secours.len() + ".garder".len() <= 255, "{}", secours.len());
        assert!(copies::est_une_copie(Path::new(&secours)), "{secours}");
        std::fs::write(bac.0.join(format!("{secours}.garder")), b"1").expect("son rappel tient");
    }
}
