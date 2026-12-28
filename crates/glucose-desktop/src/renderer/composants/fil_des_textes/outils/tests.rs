//! Un texte rendu sur un autre fil est le même, au bit près, que rendu par celui qui dessine.

use super::*;
use crate::renderer::cadrage::Regard;
use crate::renderer::composants::titre::TitreDuMonde;
use crate::renderer::composants::Regime;
use glucose_core::types::Viewport;
use std::time::{Duration, Instant};

const CORPS: &str = "# Un titre\nDu **gras**, une formule $\\frac{a}{b}$, un émoji \u{1F3AF} et `du code`.\n- une ligne\n- une autre";

/// Une carte et un titre de membrane, à cette échelle.
fn composants(rendu: &Renderer, echelle: f64) -> Vec<Composant> {
    let vp = Viewport {
        scale: echelle,
        x: 20.5,
        y: 10.25,
    };
    let regime = Regime::de((vp, 1.0), Regard::immobile(), (900, 700), 0.0);
    let boite = (60.0, 40.0, 240.0, 160.0);
    let carte = regime
        .carte(
            rendu.kit(),
            "c",
            boite,
            (CORPS, (96, 165, 250)),
            (None, None),
        )
        .and_then(|p| p.posee);
    let titre = regime.titre(
        rendu.kit(),
        &TitreDuMonde {
            membrane: "m",
            texte: "Une membrane",
            coin: (40.0, 30.0),
            mesures: [18.0, 4.0, 6.0],
            teintes: ((96, 165, 250), rendu.theme.bg_canvas),
        },
    );
    vec![carte.expect("elle tient dans l'écran"), titre]
}

/// Trois images de suite, à trois échelles : ce qu'un fil retient de l'une ne change pas l'autre.
#[test]
fn textes_9_au_bit_pres_sur_un_autre_fil() {
    let rendu = Renderer::new();
    for fils in [0, 1, 2] {
        let mut textes = rendu.ouvrir_les_textes(fils, usize::MAX, None);
        for (image, echelle) in [1.0, 1.5, 1.0].into_iter().enumerate() {
            let demandes = composants(&rendu, echelle);
            let habits = rendu.habits(None);
            textes.demander(
                demandes
                    .iter()
                    .map(|c| Texte::demander(c, &habits, image as u64)),
            );
            let heure = Instant::now() + Duration::from_secs(20);
            let mut recus = 0;
            while let Some(recu) = textes.prendre(heure) {
                let voulu = demandes.iter().find(|c| c.cle == recu.cle);
                let attendu = voulu.and_then(|c| c.rendre(rendu.kit())).expect("rendu");
                assert!(
                    attendu.data() == recu.pixels.pixels.data(),
                    "{} sur {fils} fils",
                    recu.cle
                );
                recus += 1;
            }
            assert_eq!(recus, 2, "{fils} fils, échelle {echelle}");
        }
    }
}

/// Une carte de texte à l'échelle un, pour les épreuves de la cascade.
pub(crate) fn une_carte(rendu: &Renderer, id: &str, corps: &str) -> Composant {
    let vp = Viewport {
        scale: 1.0,
        x: 0.0,
        y: 0.0,
    };
    let regime = Regime::de((vp, 1.0), Regard::immobile(), (900, 700), 0.0);
    let habit = (corps, (96, 165, 250));
    (regime.carte(
        rendu.kit(),
        id,
        (0.0, 0.0, 120.0, 80.0),
        habit,
        (None, None),
    ))
    .and_then(|p| p.posee)
    .expect("elle tient dans l'écran")
}

/// **Des fils qui attendent qu'on les laisse** : chaque texte se rend pour de vrai quand l'épreuve dit oui, et rate quand elle dit non.
/// Le dernier canal dit chaque texte qu'un fil commence.
pub(crate) fn textes_tenus(
    rendu: &Renderer,
    fils: usize,
    reveil: Reveil,
) -> (
    Textes,
    std::sync::mpsc::Sender<bool>,
    std::sync::mpsc::Receiver<()>,
) {
    let (laisser, permis) = std::sync::mpsc::channel::<bool>();
    let permis = Arc::new(std::sync::Mutex::new(permis));
    let (dit, commence) = std::sync::mpsc::channel();
    let dit = std::sync::Mutex::new(dit);
    let vrais = rendu.outils_des_textes();
    let outils = move || -> super::super::Outils<Texte, TexteRendu> {
        let (mut vrais, permis) = (vrais(), Arc::clone(&permis));
        let dit = dit.lock().expect("la file se bâtit d'un fil").clone();
        Box::new(move |t| {
            let _ = dit.send(());
            let oui = permis
                .lock()
                .expect("personne ne tombe en le tenant")
                .recv();
            oui.unwrap_or(false).then(|| vrais(t)).flatten()
        })
    };
    let textes = FilDesTextes::nouveau(fils, outils, (usize::MAX, poids), Some(reveil));
    (textes, laisser, commence)
}
