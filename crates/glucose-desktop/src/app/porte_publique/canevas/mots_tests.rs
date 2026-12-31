//! Ce que l'écran dit d'une IA est ce que l'enclos en fait.

use super::*;
use glucose_core::salle::registre::Reglage;
use glucose_core::types::Annotation;

fn permis(membrane: &str, ecrire: bool) -> Permis {
    Permis {
        tableau: "main".into(),
        membrane: membrane.into(),
        ecrire,
    }
}

/// **« Lire seulement » dans une membrane où elle écrit** (552) : l'écran dit « lit », jamais « écrit », quel que soit le réglage qui vient en
/// premier.
#[test]
fn ecran_552_la_plus_proche_l_emporte_aussi_en_mots() {
    let mut app = GlucoseApp::new();
    for (id, titre, dans) in [("m", "Missions", None), ("i", "Vols", Some("m"))] {
        let mut a = Annotation::membrane(id, 0.0, 0.0, 400.0, 400.0);
        if let Annotation::Membrane { text, .. } = &mut a {
            *text = Some(titre.into());
        }
        a.set_membrane_id(dans.map(str::to_string));
        app.store.add_annotation("main", a);
    }
    let reglage = |membranes: Vec<Permis>| Reglage {
        client_id: "nova".into(),
        nom: "Nova".into(),
        hote: "meta.ai".into(),
        depuis: 1,
        membranes,
    };
    let garde = || reglage(vec![permis("m", true), permis("i", false)]);
    let large = || reglage(vec![permis("m", true)]);
    for reglages in [[garde(), garde()], [garde(), large()], [large(), garde()]] {
        let ia = Ia {
            cle: [1; 32],
            reglages: reglages.into_iter().map(|r| ([2; 32], r)).collect(),
        };
        let dit = app.dire_les_permis(&app.ce_que_tous_permettent(&ia), Mode::Infinitif);
        assert_eq!(dit, "lire et écrire dans « Missions », lire « Vols »");
    }
    let ia = Ia {
        cle: [1; 32],
        reglages: vec![([2; 32], large())],
    };
    let dit = app.dire_les_permis(&app.ce_que_tous_permettent(&ia), Mode::Infinitif);
    assert_eq!(dit, "lire et écrire dans « Missions »");
}
