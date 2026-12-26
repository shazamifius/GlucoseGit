//! EMPREINTE-1 au bureau : quand elle part, à quoi elle se compare, et ce qui s'en écrit.

use super::super::{lien, Entree};
use super::*;
use glucose_core::salle::code::Code;
use glucose_core::salle::lettre::Lettre;
use glucose_core::types::Annotation;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Bob, dans sa salle après le quatrième geste, et ce qu'il confie au fil.
fn bob() -> (GlucoseApp, mpsc::Receiver<Ordre>) {
    let mut app = GlucoseApp::new();
    let (fil, _salle, confies) = lien::a_l_ecoute();
    let qui = crate::app::collaborer::signature::Qui::d_epreuve("b0b", "Bob", 0);
    let objets = Arc::clone(&app.disque.objets);
    let cp = CanevasPartage::neuf(fil, Code::neuf([7; 32]), qui, Entree::Dedans, objets);
    app.lancement.agents.partage = Some(cp);
    assert!(app.store.rejoindre("b0b", true, 4));
    (app, confies)
}

fn parties(confies: &mpsc::Receiver<Ordre>) -> Vec<Vue> {
    (confies.try_iter())
        .filter_map(|o| match o {
            Ordre::Curseur(clair) => Some(Lettre::lire(&clair).expect("lisible").corps),
            _ => None,
        })
        .filter_map(|c| match c {
            Corps::Empreinte { n, tableaux } => Some((n, tableaux)),
            _ => None,
        })
        .collect()
}

/// Bat jusqu'à ce que le calcul soit revenu de son fil.
fn battre(app: &mut GlucoseApp) {
    let debut = Instant::now();
    app.battre_mon_empreinte();
    while (app.lancement.agents.partage.as_ref()).is_some_and(|cp| cp.vues.calcul.is_some()) {
        assert!(
            debut.elapsed() < Duration::from_secs(20),
            "le calcul ne revient pas"
        );
        std::thread::yield_now();
        app.battre_mon_empreinte();
    }
}

fn noter(app: &mut GlucoseApp, marque: &str, vue: Vue) -> Option<bool> {
    let cp = app.lancement.agents.partage.as_mut().expect("partagé");
    cp.vues.autres.insert(marque.into(), vue);
    cp.vues.juger(marque)
}

/// **Au calme, une seule fois par geste.**
#[test]
fn empreinte_594_elle_part_au_calme_une_fois_par_geste() {
    let (mut app, confies) = bob();
    battre(&mut app);
    let dites = parties(&confies);
    assert_eq!(dites, [(4, empreintes(&app.store.project))]);
    battre(&mut app);
    assert!(
        parties(&confies).is_empty(),
        "le même geste ne se redit pas"
    );
}

/// **Une lettre à moi attend, à partir ou déjà partie** : rien ne se dit, mon document a un geste de plus que la salle.
#[test]
fn empreinte_596_elle_attend_que_mes_lettres_aient_leur_numero() {
    for partie in [false, true] {
        let (mut app, confies) = bob();
        let b = app.store.project.active_board_id.clone();
        app.store
            .add_annotation(&b, Annotation::text("t", 0.0, 900.0, "à moi"));
        app.store.partager_les_gestes();
        if partie {
            assert_eq!(app.store.prendre_les_sortants().len(), 1);
        }
        battre(&mut app);
        assert!(parties(&confies).is_empty(), "partie : {partie}");
    }
}

/// **Pas de fausse alerte** : un autre qui en est à un geste d'avant ou d'après ne diffère pas. Après le même, oui, et une
/// seule fois.
#[test]
fn empreinte_594_elle_ne_se_compare_qu_apres_le_meme_geste() {
    let (mut app, _confies) = bob();
    battre(&mut app);
    let ici = empreintes(&app.store.project);
    let mut autre = ici.clone();
    autre[0].1 ^= 1;
    assert_eq!(noter(&mut app, "a", (3, autre.clone())), None);
    assert_eq!(noter(&mut app, "a", (5, autre.clone())), None);
    assert_eq!(noter(&mut app, "a", (4, ici.clone())), Some(true));
    assert_eq!(noter(&mut app, "a", (4, autre.clone())), Some(false));
    assert_eq!(noter(&mut app, "a", (4, autre)), None, "déjà noté");
    assert_eq!(noter(&mut app, "c", (4, Vec::new())), Some(false));
}
