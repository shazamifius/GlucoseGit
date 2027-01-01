//! POPUP-1 — la question dessinée partout, et au clavier (fiche 58).

use crate::app::GlucoseApp;
use crate::epreuve::Dossier;
use crate::persist::close::Apres;
use crate::telemetrie::Telemetrie;
use crate::ui::question::{Question, Reponse, Suite};
use winit::event::MouseButton;
use winit::keyboard::{Key, ModifiersState, NamedKey};

/// Touche la réponse `r` de la question posée, comme la main : appui puis relâchement dessus.
pub(crate) fn repondre(app: &mut GlucoseApp, r: Reponse) {
    let (question, _) = app.ui.question.clone().expect("une question");
    let (w, h) = app.taille_de_la_fenetre();
    let placee = crate::ui::question::placer(
        &question,
        &app.renderer.typography,
        app.ui.ecran_de_la_question((w, h)),
        app.ui.scale_factor,
    );
    let rangees = placee.boutons.iter().map(|(rangee, _, r)| (*rangee, *r));
    let ((x, y, bw, bh), _) = (rangees.chain(placee.suite))
        .find(|(_, reponse)| *reponse == r)
        .expect("la réponse");
    app.handle_cursor_moved(winit::dpi::PhysicalPosition::new(
        f64::from(x + bw / 2.0),
        f64::from(y + bh / 2.0),
    ));
    app.handle_mouse_down(MouseButton::Left, w, h);
    app.handle_mouse_up(MouseButton::Left);
}

/// Frappe une touche nommée, enfoncée puis relâchée : la question prend-elle l'appui ? Le
/// relâchement va à la question si elle est encore là — une réponse l'a peut-être retirée.
fn frapper(app: &mut GlucoseApp, touche: NamedKey) -> bool {
    let touche = Key::Named(touche);
    let prise = app.touche_de_la_question(&touche, true, None);
    let encore = app.ui.question.is_some();
    assert_eq!(app.touche_de_la_question(&touche, false, None), encore);
    prise
}

/// **Une question que personne n'a demandée** (🐞 433) : une phrase finie par Entrée pendant qu'elle s'ouvre n'accorde rien, et
/// elle est toujours là, sans réponse en évidence. On la laisse comme on l'a trouvée.
pub(crate) fn entree_n_y_fait_rien(app: &mut GlucoseApp) {
    let avant = app.ui.question.clone().expect("la question");
    for touche in ["o", "u", "i"] {
        let lettre = Key::Character(touche.into());
        assert!(app.touche_de_la_question(&lettre, true, Some(touche)));
    }
    assert!(frapper(app, NamedKey::Enter));
    let apres = app.ui.question.as_ref().expect("elle attend toujours");
    assert_eq!(apres.0, avant.0);
    assert_eq!(crate::ui::question::reponse_en_evidence(&apres.0), None);
}

/// Un dossier d'épreuve, effacé à la fin.
/// Une application dont le journal technique vit dans un dossier d'épreuve, et sa question
/// posée — « Oui », « Non », sans « Annuler ».
fn avec_la_question_du_journal(nom: &str) -> (GlucoseApp, Dossier) {
    let d = Dossier::nouveau(&format!("popup-{nom}"));
    let mut app = GlucoseApp::new();
    app.lancement.telemetrie = Telemetrie::habiter(d.to_path_buf(), None);
    app.revoir_la_telemetrie();
    assert!(app.ui.question.is_some(), "la question est posée");
    (app, d)
}

/// **Entrée donne la réponse en évidence**, la première ; **Tab** la déplace, et revient au
/// début après la dernière ; **Maj + Tab** recule.
#[test]
fn test_popup_1_entree_donne_la_reponse_en_evidence_et_tab_la_deplace() {
    let (mut app, d) = avec_la_question_du_journal("entree");
    assert!(frapper(&mut app, NamedKey::Enter));
    assert!(app.ui.question.is_none(), "la question s'en va");
    assert_eq!(app.lancement.telemetrie.accorde(), Some(true), "« Oui »");

    app.revoir_la_telemetrie();
    frapper(&mut app, NamedKey::Tab);
    frapper(&mut app, NamedKey::Enter);
    assert_eq!(
        Telemetrie::habiter(d.to_path_buf(), None).accorde(),
        Some(false),
        "Tab, puis Entrée : « Non »"
    );

    app.revoir_la_telemetrie();
    app.modifiers = ModifiersState::SHIFT;
    frapper(&mut app, NamedKey::Tab);
    app.modifiers = ModifiersState::empty();
    let (question, _) = app.ui.question.as_ref().expect("la question");
    assert_eq!(
        question.focus, 1,
        "Maj + Tab recule, de la première à la dernière"
    );
    frapper(&mut app, NamedKey::Tab);
    let (question, _) = app.ui.question.as_ref().expect("la question");
    assert_eq!(question.focus, 0, "Tab revient au début");
}

/// **Échap ne répond jamais à sa place** : sans « Annuler », la question se retire, et rien ne
/// s'écrit — elle se reposera (VUE-1).
#[test]
fn test_popup_1_echap_sans_annuler_ne_repond_rien() {
    let (mut app, d) = avec_la_question_du_journal("echap");
    assert!(frapper(&mut app, NamedKey::Escape));
    assert!(app.ui.question.is_none(), "la question se retire");
    assert_eq!(
        app.lancement.telemetrie.accorde(),
        None,
        "rien n'est répondu"
    );
    assert_eq!(
        Telemetrie::habiter(d.to_path_buf(), None).accorde(),
        None,
        "rien ne s'est écrit"
    );
}

/// **Échap donne « Annuler »** quand la question l'a : la croix sur un travail que le disque refuse, puis
/// Échap — la fenêtre reste, le travail aussi. Et le retour d'Android fait de même.
#[test]
fn test_popup_1_echap_donne_annuler() {
    let mut app = GlucoseApp::new();
    crate::persist::close::tests::rien_ne_s_ecrit(&mut app);
    for touche in [NamedKey::Escape, NamedKey::BrowserBack] {
        app.fermer_puis(Apres::Quitter);
        assert!(matches!(app.ui.question, Some((_, Suite::Fermer(_)))));
        frapper(&mut app, touche);
        assert!(app.ui.question.is_none(), "{touche:?} retire la question");
        assert!(!app.ui.fermer_la_fenetre, "{touche:?} ne ferme pas");
        assert!(app.is_dirty(), "le travail reste");
    }
}

/// **Rien ne passe sous le voile** : une touche, un clic droit, la molette — le canevas
/// attend la réponse. Sans question, la touche repart au canevas.
#[test]
fn test_popup_1_rien_ne_passe_sous_le_voile() {
    let (mut app, _d) = avec_la_question_du_journal("voile");
    assert!(frapper(&mut app, NamedKey::Delete), "la touche est prise");
    let (w, h) = app.taille_de_la_fenetre();
    app.handle_mouse_down(MouseButton::Right, w, h);
    assert!(
        !app.is_panning,
        "le bouton droit ne fait pas glisser le canevas"
    );
    app.handle_mouse_up(MouseButton::Right);
    assert!(
        app.ui.context_menu_at.is_none(),
        "aucun menu sous la question"
    );
    let vue = app.store.viewport();
    app.handle_mouse_wheel(winit::event::MouseScrollDelta::LineDelta(0.0, 3.0));
    app.appliquer_l_elan(w as u32, h as u32);
    assert_eq!(app.store.viewport(), vue, "la molette ne bouge rien");
    frapper(&mut app, NamedKey::Escape);
    assert!(
        !frapper(&mut app, NamedKey::Delete),
        "sans question, la touche repart"
    );
}

/// **« Effacer » laisse l'évidence à « Annuler »** : Entrée, frappée par réflexe, ne
/// détruit rien (le motif de dialogue du W3C).
#[test]
fn test_popup_1_entree_ne_supprime_rien() {
    let mut app = GlucoseApp::new();
    app.repondre_aux_jetes(&[], Reponse::Choix(1_000_002));
    let Some((question, Suite::ViderLesJetes)) = &app.ui.question else {
        panic!("la question qui efface");
    };
    assert_eq!(
        crate::ui::question::reponse_en_evidence(question),
        Some(Reponse::Annuler)
    );
}

/// **Un clic droit commencé avant la question n'ouvre pas de menu sous elle** : le bouton se
/// relève une fois la question posée — le geste se termine, le menu ne paraît pas.
#[test]
fn test_popup_1_un_clic_droit_d_avant_n_ouvre_rien_dessous() {
    let mut app = GlucoseApp::new();
    let (w, h) = app.taille_de_la_fenetre();
    app.handle_mouse_down(MouseButton::Right, w, h);
    app.revoir_la_telemetrie();
    app.handle_mouse_up(MouseButton::Right);
    assert!(
        app.ui.context_menu_at.is_none(),
        "aucun menu sous la question"
    );
    assert!(!app.boutons.droit_ou_milieu, "le geste s'est terminé");
}

/// **NOUVEAU-1 devant un travail sans nom** : `Ctrl+N` demande s'il faut créer, pas ce qu'il devient. « Annuler » le garde tel
/// quel ; « Créer » le range, et le vierge le remplace.
#[test]
fn test_popup_1_le_travail_sans_nom_se_range_quand_on_en_cree_un_autre() {
    let mut app = GlucoseApp::new();
    crate::persist::disque::tests::noter(&mut app, "n", "du travail sans nom");
    app.nouveau_document();
    let Some((q, Suite::NouveauDocument)) = &app.ui.question else {
        panic!("la question du nouveau document");
    };
    assert!(q.texte.contains("« du travail sans nom » se rangera"));
    repondre(&mut app, Reponse::Annuler);
    assert!(app.is_dirty(), "Annuler garde le travail");
    let notes = |app: &GlucoseApp| app.store.active_board().map_or(0, |b| b.annotations.len());
    assert!(notes(&app) > 0);

    app.nouveau_document();
    repondre(&mut app, Reponse::Oui);
    assert!(app.ui.question.is_none() && !app.is_dirty());
    assert_eq!(notes(&app), 0, "le vierge a remplacé le travail");
    let ranges = crate::persist::documents::les_documents(&app.disque.documents);
    assert_eq!(ranges.len(), 1, "qui est rangé");
}

/// **Un rang ne veut dire qu'une chose sous une même suite**, dans tout le code : une question se compose à
/// plusieurs endroits (Collaborer, neuf fichiers), et deux constantes du même rang y feraient répondre l'une
/// pour l'autre. Une rangée qui en porte un numéro calculé a sa [`Famille`](crate::ui::question::Famille).
#[test]
fn question_560_un_rang_ne_veut_dire_qu_une_chose_sous_une_suite() {
    use std::collections::{BTreeMap, BTreeSet};
    let racine = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut dossiers = vec![racine];
    // Pour chaque suite et chaque rang, les noms que le code lui donne.
    let mut noms: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
    while let Some(d) = dossiers.pop() {
        for f in std::fs::read_dir(d).expect("les sources").flatten() {
            let chemin = f.path();
            if chemin.is_dir() {
                dossiers.push(chemin);
                continue;
            }
            // Ceux-là aiguillent les suites, ils ne posent rien.
            let aiguille = [
                "interactions/question.rs",
                "ui/question.rs",
                "interactions/video.rs",
            ];
            let nom = chemin.to_string_lossy().replace('\\', "/");
            if !nom.ends_with(".rs")
                || nom.contains("tests")
                || aiguille.iter().any(|a| nom.ends_with(a))
            {
                continue;
            }
            let texte = std::fs::read_to_string(&chemin).expect("une source");
            // Ses épreuves en ligne parlent d'autres suites que la sienne.
            let texte = texte.split("\nmod tests {").next().unwrap_or_default();
            let lignes = texte.lines().filter(|l| !l.trim_start().starts_with("//"));
            let texte = lignes.collect::<Vec<_>>().join(" ");
            let rangs: Vec<(&str, &str)> = (texte.split("const ").skip(1))
                .filter_map(|c| c.split_once(": Reponse ="))
                .filter_map(|(nom, reste)| {
                    let rang = reste.trim_start().strip_prefix("Reponse::Choix(")?;
                    Some((nom, rang.split_once(')')?.0))
                })
                .collect();
            for suite in texte.split("Suite::").skip(1) {
                let suite: String = suite.chars().take_while(|c| c.is_alphanumeric()).collect();
                for (nom, rang) in &rangs {
                    let noms = noms.entry((suite.clone(), rang.to_string())).or_default();
                    noms.insert(nom.to_string());
                }
            }
        }
    }
    let de_collaborer = noms.keys().filter(|(s, _)| s == "Collaborer").count();
    assert!(
        de_collaborer > 20,
        "la lecture des sources ne voit plus rien : {de_collaborer}"
    );
    noms.retain(|_, n| n.len() > 1);
    assert!(noms.is_empty(), "un rang, deux sens : {noms:#?}");
}

/// **La première ouverture ne demande rien** (fiche 681) ; la suivante pose la question du journal, « Non » aussi visible que « Oui ».
#[test]
fn accueil_681_le_journal_attend_la_deuxieme_ouverture() {
    let d = Dossier::nouveau("accueil-681");
    for deuxieme in [false, true] {
        let mut app = GlucoseApp::new();
        crate::demarrage::ouvrir_la_boite_noire(&mut app, &d);
        let serveur = Some("http://127.0.0.1:9".to_string());
        app.lancement.telemetrie = Telemetrie::habiter_avec(d.to_path_buf(), None, serveur);
        app.demander_la_telemetrie();
        assert_eq!(app.ui.question.is_some(), deuxieme);
        let Some((q, _)) = &app.ui.question else {
            continue;
        };
        let typo = &app.renderer.typography;
        let p = crate::ui::question::placer(q, typo, (1080.0, 2400.0), 2.75);
        let tailles: Vec<_> = (p.boutons.iter())
            .map(|((_, _, l, h), mot, _)| (mot.as_str(), *l, *h))
            .collect();
        let [("Oui", l, h), ("Non", l2, h2)] = tailles[..] else {
            panic!("{tailles:?}");
        };
        assert_eq!((l, h), (l2, h2));
        assert!(
            p.suite.is_none() && p.focus > 1,
            "tout se lit, aucune n'est poussée"
        );
    }
}

/// **Le journal technique ne s'accorde pas d'une phrase finie par Entrée** (🐞 433) : la question s'ouvre avec la fenêtre. Choisie au
/// clavier, « Oui » part ; et elle ne chasse pas une question déjà là.
#[test]
fn accord_433_le_journal_attend_un_geste_voulu() {
    let d = Dossier::nouveau("accord-433");
    let serveur = Some("http://127.0.0.1:9".to_string());
    let mut app = GlucoseApp::new();
    app.lancement.deja_ouvert = true;
    app.lancement.telemetrie = Telemetrie::habiter_avec(d.to_path_buf(), None, serveur);
    app.demander(Question::default(), Suite::NouveauDocument);
    app.demander_la_telemetrie();
    assert!(matches!(app.ui.question, Some((_, Suite::NouveauDocument))));
    app.ui.question = None;
    app.demander_la_telemetrie();
    entree_n_y_fait_rien(&mut app);
    assert_eq!(app.lancement.telemetrie.accorde(), None, "rien d'accordé");
    frapper(&mut app, NamedKey::Tab);
    let choisie = |app: &GlucoseApp| {
        let (q, _) = app.ui.question.as_ref().expect("la question");
        crate::ui::question::reponse_en_evidence(q)
    };
    assert_eq!(choisie(&app), Some(Reponse::Oui), "Tab choisit la première");
    app.ui.question = None;
    app.demander_la_telemetrie();
    frapper(&mut app, NamedKey::ArrowUp);
    assert_eq!(
        choisie(&app),
        Some(Reponse::Non),
        "en reculant, la dernière"
    );
    frapper(&mut app, NamedKey::Enter);
    assert_eq!(app.lancement.telemetrie.accorde(), Some(false));
}

/// **Toutes celles qui viennent seules, d'un seul tenant** (🐞 433) : Entrée n'y fait rien, le premier Tab choisit la première, et
/// cela se voit. Une sorte de question neuve ne compile pas sans dire d'où elle vient (`Suite::vient_seule`).
#[test]
fn accord_433_aucune_question_venue_seule_n_a_de_reponse_en_evidence() {
    let p = crate::app::lancement::tests::proposition("");
    let seules = [
        Suite::Telemetrie,
        Suite::MiseAJour(p),
        Suite::Certificats,
        Suite::Agent("une IA".into()),
        Suite::TexteDeloge("des mots".into()),
        Suite::CopieDeSecours("copie".into()),
        Suite::Reparer,
        Suite::OuvrirLeRecu("recu".into()),
        Suite::Rouvrir("tombe".into()),
    ];
    let question = Question {
        choix: vec![
            ("Oui".into(), Reponse::Oui),
            ("Non".into(), Reponse::Annuler),
        ],
        ..Default::default()
    };
    for suite in seules {
        let mut app = GlucoseApp::new();
        app.demander(question.clone(), suite.clone());
        let montree = |app: &GlucoseApp| {
            let (q, _) = app.ui.question.as_ref().expect("la question");
            let p = crate::ui::question::placer(q, &app.renderer.typography, (1200.0, 900.0), 1.0);
            p.boutons.get(p.focus).map(|(_, _, r)| *r)
        };
        entree_n_y_fait_rien(&mut app);
        assert_eq!(montree(&app), None, "{suite:?}");
        frapper(&mut app, NamedKey::Tab);
        assert_eq!(montree(&app), Some(Reponse::Oui), "{suite:?}");
        app.demander_sur_un_geste(question.clone(), suite.clone());
        assert_eq!(montree(&app), Some(Reponse::Oui), "{suite:?}");
    }
}
