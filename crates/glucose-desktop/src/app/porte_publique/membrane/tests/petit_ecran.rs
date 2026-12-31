//! **La question d'une IA sur un téléphone** (fiche 568) : debout, couché, le clavier sorti pour chercher.

use super::question::{demander_la_porte, ecrire, issue, meta, ouverte};
use super::*;
use crate::agents::publique::oauth::Issue;
use crate::interactions::question::tests::repondre;
use crate::ui::question::{placer, Famille, Placee, Reponse as Touche};
use glucose_core::types::Annotation;

const DEBOUT: (f32, f32) = (360.0, 728.0);
const AU_CLAVIER: (f32, f32) = (360.0, 476.0);
const COUCHE: (f32, f32) = (752.0, 336.0);
/// Couché, le clavier sorti : il reste une bande.
const BANDE: (f32, f32) = (752.0, 150.0);

/// L'écran que le système laisse voir devient celui-ci.
fn sur(app: &mut GlucoseApp, (w, h): (f32, f32)) {
    let (l, t) = app.taille_de_la_fenetre();
    app.ui.marges.droite = l - w;
    app.ui.marges.clavier = t - h;
}

fn placee(app: &GlucoseApp) -> Placee {
    let (q, _) = app.ui.question.as_ref().expect("une question");
    let ecran = app.ui.ecran_visible(app.taille_de_la_fenetre()).cotes();
    placer(q, &app.renderer.typography, ecran, app.ui.scale_factor)
}

/// Toutes ses réponses sont à l'écran.
fn tient(app: &GlucoseApp, (w, h): (f32, f32)) {
    for ((x, y, l, t), dit, _) in placee(app).boutons {
        assert!(
            x >= 0.0 && x + l <= w && y + t <= h,
            "« {dit} » sort de {w} × {h}"
        );
    }
}

/// Une porte, neuf membranes de plus, et une IA qui demande : sa demande.
fn neuf_membranes(nom: &str) -> (Porte, String) {
    let mut porte = ouverte(nom, vec![]);
    let t = porte.app.store.project.active_board_id.clone();
    for i in 0..9 {
        let mut m = Annotation::membrane(
            format!("n{i}"),
            1000.0 + 500.0 * f64::from(i),
            0.0,
            420.0,
            500.0,
        );
        if let Annotation::Membrane { text, .. } = &mut m {
            *text = Some(format!("Mes notes {i}"));
        }
        porte.app.store.add_annotation(&t, m);
    }
    porte.app.store.clear_selection();
    let demande = demander_la_porte(&mut porte, meta());
    (porte, demande)
}

/// Les membranes que l'écran montre.
fn membranes(app: &GlucoseApp) -> Vec<String> {
    let est = |r: &Touche| matches!(r, Touche::De(Famille::Membrane, _));
    let vues = placee(app).boutons.into_iter();
    vues.filter(|(_, _, r)| est(r))
        .map(|(_, dit, _)| dit)
        .collect()
}

/// La rangée qui descend d'une page, s'il y en a une.
fn plus_bas(app: &GlucoseApp) -> Option<Touche> {
    let vues = placee(app).boutons.into_iter();
    vues.filter(|(_, dit, _)| dit.starts_with('↓'))
        .map(|(_, _, r)| r)
        .next()
}

/// **La liste ne passe pas sous le clavier**, « Revenir » compris : il sort, elle se raccourcit ; il rentre, elle reprend
/// sa taille. Toutes ses membranes se trouvent, page après page.
#[test]
fn lire_1_la_liste_des_membranes_tient_au_dessus_du_clavier() {
    let (mut porte, _) = neuf_membranes("lire-1-liste");
    let app = &mut porte.app;
    sur(app, DEBOUT);
    tient(app, DEBOUT);
    repondre(app, Touche::Choix(0));
    let a_l_aise = membranes(app).len();
    let total = app.store.toutes_les_membranes().count();
    for ecran in [DEBOUT, AU_CLAVIER, COUCHE, BANDE] {
        sur(app, ecran);
        let mut vues = Vec::new();
        loop {
            tient(app, ecran);
            vues.extend(membranes(app));
            let Some(bas) = plus_bas(app) else {
                break;
            };
            let avant = evidence_de(app);
            repondre(app, bas);
            assert!(
                evidence_de(app) > avant,
                "{ecran:?} : la page ne tourne pas"
            );
        }
        vues.sort();
        vues.dedup();
        assert_eq!(vues.len(), total, "{ecran:?} : {vues:?}");
        app.ui.question.as_mut().expect("la liste").0.focus = 0;
        assert!(ecran == DEBOUT || membranes(app).len() < a_l_aise);
    }
    sur(app, DEBOUT);
    assert_eq!(membranes(app).len(), a_l_aise);
    ecrire(app, "notes 4");
    sur(app, AU_CLAVIER);
    assert_eq!(membranes(app), ["« Mes notes 4 »"]);
}

/// Lit la question jusqu'au bout, et rend ce qu'elle a montré.
fn lire(
    app: &mut GlucoseApp,
    ecran: (f32, f32),
    mut tourner: impl FnMut(&mut GlucoseApp, Touche),
) -> String {
    let mut lu = String::new();
    loop {
        tient(app, ecran);
        let p = placee(app);
        // La coupure tombe où elle veut : ce qui l'annonce n'est pas du texte à lire.
        for (ligne, _) in p.texte.iter().filter(|(l, _)| !l.starts_with("… touche")) {
            lu.push_str(ligne);
            lu.push(' ');
        }
        match p.suite {
            Some((_, suite)) if suite != Touche::LireLaSuite(0) => {
                assert!(p.eteintes.contains(&Touche::Oui), "il en reste à lire");
                tourner(app, suite);
                let (q, _) = app.ui.question.as_ref().expect("lire ne répond pas");
                assert_eq!(Touche::LireLaSuite(q.lues), suite, "la page ne tourne pas");
            }
            _ => break,
        }
    }
    assert!(!placee(app).eteintes.contains(&Touche::Oui), "tout est lu");
    lu
}

/// **« Autoriser » attend qu'on ait vu** l'adresse, ce que l'accord donne et où : sur tout écran, au doigt comme à
/// Entrée. Un réglage changé ne fait pas relire ; une autre question, si.
#[test]
fn lire_1_autoriser_attend_qu_on_ait_lu() {
    for (i, ecran) in [DEBOUT, AU_CLAVIER, COUCHE].into_iter().enumerate() {
        for au_clavier in [false, true] {
            let nom = format!("lire-1-accord-{i}-{au_clavier}");
            let (mut porte, demande) = neuf_membranes(&nom);
            let app = &mut porte.app;
            sur(app, ecran);
            repondre(app, Touche::Choix(0));
            repondre(app, Touche::Choix(5));
            evidence(app, Touche::Oui);
            let lu = lire(app, ecran, |app, suite| {
                if au_clavier {
                    entree(app);
                } else {
                    repondre(app, Touche::Oui);
                    repondre(app, suite);
                }
            });
            let annuler = format!("s'annule par {}+Z.", glucose_core::raccourcis::COMMANDE);
            for phrase in [
                "meta.ai : Glucose a vérifié",
                "part chez meta.ai",
                annuler.as_str(),
            ] {
                assert!(lu.contains(phrase), "{ecran:?}, « {phrase} » : {lu}");
            }
            assert_eq!(
                issue(&porte, &demande),
                Issue::Attente,
                "lire n'accorde rien"
            );
            let app = &mut porte.app;
            evidence(app, Touche::Choix(2));
            repondre(app, Touche::Choix(2));
            assert!(!placee(app).eteintes.contains(&Touche::Oui), "déjà lu");
            evidence(app, Touche::Choix(3));
            repondre(app, Touche::Choix(3));
            let coupe = placee(app).suite.is_some();
            assert_eq!(
                placee(app).eteintes.contains(&Touche::Oui),
                coupe,
                "un autre texte"
            );
            evidence(app, Touche::Annuler);
            repondre(app, Touche::Annuler);
            assert!(
                !placee(app).eteintes.contains(&Touche::Oui),
                "revenu à ce qu'on a lu"
            );
            evidence(app, Touche::Oui);
            entree(app);
            let faite = issue(&porte, &demande);
            assert!(
                matches!(faite, Issue::Accordee(..)),
                "{ecran:?} : {faite:?}"
            );
        }
    }
}

/// Le rang de la réponse en évidence.
fn evidence_de(app: &GlucoseApp) -> usize {
    app.ui.question.as_ref().expect("une question").0.focus
}

/// Va jusqu'à cette réponse : sur un petit écran, elle peut être une page plus loin.
fn evidence(app: &mut GlucoseApp, r: Touche) {
    let (q, _) = app.ui.question.as_mut().expect("une question");
    let rang = q.choix.iter().position(|(_, c)| *c == r);
    q.focus = rang.expect("elle y est");
}

fn entree(app: &mut GlucoseApp) {
    let entree = winit::keyboard::Key::Named(winit::keyboard::NamedKey::Enter);
    app.touche_de_la_question(&entree, true, None);
}

/// **Page suivante** lit la suite sans quitter la réponse en évidence.
#[test]
fn lire_1_page_suivante_lit_la_suite() {
    let (mut porte, _) = neuf_membranes("lire-1-page");
    let app = &mut porte.app;
    sur(app, AU_CLAVIER);
    let avant = placee(app);
    assert!(avant.suite.is_some(), "coupé");
    let page = winit::keyboard::Key::Named(winit::keyboard::NamedKey::PageDown);
    app.touche_de_la_question(&page, true, None);
    let apres = placee(app);
    assert_ne!(avant.texte, apres.texte);
    assert_eq!(avant.focus, apres.focus);
}
