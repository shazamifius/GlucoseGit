//! Ce qui jette n'est jamais encadré par hasard (🐞 657).

use super::*;
use crate::commandes::Commande;
use crate::ui::question::{reponse_en_evidence, Reponse, Suite};
use winit::keyboard::{Key, NamedKey};

fn encadree(app: &GlucoseApp) -> Option<Commande> {
    let (q, Suite::Palette(etat)) = app.ui.question.as_ref().expect("la palette") else {
        panic!("la palette");
    };
    let Some(Reponse::Choix(i)) = reponse_en_evidence(q) else {
        return None;
    };
    let trouvees = trouvees_pour(&etat.filtre, etat.but, &|c| app.s_applique(c));
    trouvees.get(i).copied()
}

/// La palette ouverte sur une fenêtre de `n` rangées, comme au téléphone, le clavier sorti.
fn palette(n: usize) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    crate::persist::disque::tests::noter(&mut app, "n", "de quoi jeter");
    app.ouvrir_la_palette(But::Lancer);
    let Some((_, Suite::Palette(etat))) = &app.ui.question else {
        panic!("la palette");
    };
    let etat = Etat {
        tient: Some(n),
        ..etat.clone()
    };
    app.poser_la_palette(etat);
    app
}

fn touche(app: &mut GlucoseApp, k: NamedKey) {
    app.touche_de_la_question(&Key::Named(k), true, None);
}

/// **On défile, et jamais ce qui jette n'est encadré** ; seul visible, rien ne l'est, et Entrée ne lance rien.
#[test]
fn bug_657_defiler_n_encadre_jamais_ce_qui_jette() {
    for n in [1, 2, 10] {
        let mut app = palette(n);
        let total = trouvees_pour("", But::Lancer, &|c| app.s_applique(c));
        assert!(total.contains(&Commande::JeterLeDocument), "elle y est");
        let mut sans = 0;
        for _ in 0..total.len() {
            match encadree(&app) {
                Some(c) => assert!(!c.retire(), "{n} rangées : {} encadrée", c.nom()),
                None => {
                    sans += 1;
                    let avant = app.store.project.clone();
                    touche(&mut app, NamedKey::Enter);
                    assert!(
                        app.ui.question.is_some(),
                        "rien d'encadré : Entrée ne fait rien"
                    );
                    assert_eq!(app.store.project, avant);
                }
            }
            app.defiler_la_palette(1);
        }
        assert_eq!(sans > 0, n == 1, "{n} rangées : {sans} fois rien");
    }
}

/// **Nommée ou choisie aux flèches, elle s'encadre** : on la voulait. « document » la trouve sans la nommer.
#[test]
fn bug_657_nommee_ou_choisie_elle_s_encadre() {
    let ecrire = |app: &mut GlucoseApp, mots: &str| {
        let (q, _) = app.ui.question.as_mut().expect("la palette");
        q.champ.as_mut().expect("son champ").texte = mots.into();
        app.suivre_la_palette();
    };
    let mut app = palette(10);
    ecrire(&mut app, "jet");
    assert_eq!(encadree(&app), Some(Commande::JeterLeDocument));
    ecrire(&mut app, "ce document");
    assert_ne!(encadree(&app), Some(Commande::JeterLeDocument));
    ecrire(&mut app, "");
    let mut vue = false;
    for _ in 0..200 {
        touche(&mut app, NamedKey::ArrowDown);
        vue |= encadree(&app) == Some(Commande::JeterLeDocument);
    }
    assert!(vue, "les flèches y mènent");
}

/// **Dans une petite fenêtre, la question défile elle-même** : « plus bas » n'encadre pas ce qui paraît. Une flèche l'encadre, et
/// Entrée le lance alors.
#[test]
fn bug_657_ce_qui_parait_sous_le_doigt_n_est_pas_choisi() {
    let mut app = palette(10);
    let (q, _) = app.ui.question.as_ref().expect("la palette");
    let jeter = q.choix.iter().position(|(mot, _)| mot.starts_with("Jeter"));
    let jeter = jeter.expect("parmi les premières");
    app.repondre_a_la_question(Some(Reponse::Montrer(jeter)));
    assert_eq!(encadree(&app), None);
    touche(&mut app, NamedKey::Enter);
    assert!(app.ui.question.is_some(), "Entrée ne lance rien");
    let (q, _) = app.ui.question.as_mut().expect("la palette");
    crate::ui::question::deplacer_le_focus(q, 1);
    assert_eq!(encadree(&app), Some(Commande::JeterLeDocument), "choisie");
}
