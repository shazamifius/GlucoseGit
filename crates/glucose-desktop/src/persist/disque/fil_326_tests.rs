//! **Le fil qui dessine ne calcule aucune différence** (fiche 326).
//!
//! Le travail d'une image se compte en ce qui se voit ; écrire le fichier ne se voit pas. Le
//! geste part brut au scribe, qui l'encode : l'épreuve compte ce travail sur le fil de l'épreuve
//! — celui où l'application dessine —, pas sa durée.

use super::tests::{application, dossier, image_suivante, noter, rouvrir};
use glucose_core::persist::histoire;
use glucose_core::persist::APRES_EN_DIFFERENCE_DEPUIS;
use glucose_core::types::Annotation;

#[test]
fn le_fil_de_l_ecran_ne_calcule_aucune_difference() {
    let d = dossier("fil-326");
    let chemin = d.join("fil.glucose");
    let mut app = application(&d);
    app.save_to(chemin.clone());
    noter(&mut app, "longue", &"une longue note. ".repeat(60));
    image_suivante(&mut app);
    let avant = histoire::differences_calculees_sur_ce_fil();
    let b = app.store.project.active_board_id.clone();
    app.store.update_annotation(&b, "longue", |a| {
        if let Annotation::Text { height, .. } = a {
            *height = Some(height.unwrap_or(40.0) + 17.0);
        }
    });
    image_suivante(&mut app);
    assert_eq!(
        histoire::differences_calculees_sur_ce_fil(),
        avant,
        "une différence calculée sur le fil qui dessine"
    );
    let hauteur = |app: &crate::app::GlucoseApp| {
        let b = &app.store.project.boards[0];
        b.annotations
            .iter()
            .find(|a| a.id() == "longue")
            .map(|a| a.bounds())
    };
    let ecrite = hauteur(&app);
    drop(app);
    // Elle a bien été calculée, ailleurs : le geste s'est écrit en différence, et se relit.
    let ouvert = histoire::ouvrir(&mut std::fs::File::open(&chemin).unwrap()).unwrap();
    assert_eq!(ouvert.schema_de_l_entete, APRES_EN_DIFFERENCE_DEPUIS);
    assert_eq!(
        hauteur(&rouvrir(&d, &chemin)),
        ecrite,
        "relue à l'identique"
    );
}

/// Le poids, tenu par le scribe, pose encore l'instantané quand les gestes écrits depuis pèsent
/// autant que lui — à l'image qui suit, et jamais au milieu d'un geste.
#[test]
fn le_scribe_pese_et_l_instantane_suit() {
    let d = dossier("fil-326-poids");
    let chemin = d.join("poids.glucose");
    let mut app = application(&d);
    app.save_to(chemin.clone());
    let instantanes = |chemin: &std::path::Path| {
        let o = histoire::ouvrir(&mut std::fs::File::open(chemin).unwrap()).unwrap();
        o.instantanes.len()
    };
    noter(&mut app, "court", "court");
    image_suivante(&mut app);
    image_suivante(&mut app);
    let au_depart = instantanes(&chemin);
    // Une note qui pèse plus que tout le document : le compte est plein.
    noter(&mut app, "lourde", &"une note qui pèse. ".repeat(4000));
    image_suivante(&mut app);
    // Un geste de plus, écrit sur le compte plein avant que l'instantané n'arrive : il ne
    // redemande rien.
    noter(&mut app, "apres", "après");
    image_suivante(&mut app);
    assert_eq!(instantanes(&chemin), au_depart + 1, "l'instantané a suivi");
    image_suivante(&mut app);
    assert_eq!(instantanes(&chemin), au_depart + 1, "un seul");
}

/// Dû pendant un geste ouvert, l'instantané attend sa fin : posé avant, il contiendrait ce que
/// le geste a déjà changé, et le rejeu le compterait deux fois (la graine 7548, fiche 230 § 4).
#[test]
fn l_instantane_du_attend_la_fin_du_geste() {
    let d = dossier("fil-326-ouvert");
    let chemin = d.join("ouvert.glucose");
    let mut app = application(&d);
    app.save_to(chemin.clone());
    let instantanes = |chemin: &std::path::Path| {
        let o = histoire::ouvrir(&mut std::fs::File::open(chemin).unwrap()).unwrap();
        o.instantanes.len()
    };
    let au_depart = instantanes(&chemin);
    noter(&mut app, "lourde", &"une note qui pèse. ".repeat(4000));
    app.store.begin_live_edit();
    noter(&mut app, "ouverte", "dans le geste ouvert");
    image_suivante(&mut app);
    image_suivante(&mut app);
    assert_eq!(instantanes(&chemin), au_depart, "rien sous un geste ouvert");
    app.store.end_live_edit();
    image_suivante(&mut app);
    assert_eq!(instantanes(&chemin), au_depart + 1, "posé à sa fin");
}

/// **Ce que coûte une écriture ordinaire** (🐞 278) : un geste, puis le disque. À jouer sur deux versions, en alternance.
/// `cargo test -p glucose-desktop --lib cout_278 -- --ignored --nocapture`
#[test]
#[ignore = "une mesure : deux cents gestes, puis leur médiane"]
fn cout_278_une_ecriture_ordinaire() {
    let d = dossier("cout-278");
    let mut app = application(&d);
    app.save_to(d.join("cout.glucose"));
    let mut fil = Vec::new();
    let mut tout = Vec::new();
    for i in 0..400 {
        noter(
            &mut app,
            &format!("n{i}"),
            "une note ordinaire, quelques mots",
        );
        let debut = std::time::Instant::now();
        app.consigner();
        fil.push(debut.elapsed());
        app.disque
            .ecriture
            .as_ref()
            .unwrap()
            .synchroniser()
            .unwrap();
        tout.push(debut.elapsed());
    }
    for (quoi, mut t) in [("le fil qui dessine", fil), ("jusqu'au disque", tout)] {
        t.sort();
        println!(
            "{quoi} : médiane {:?}, neuf sur dix sous {:?}",
            t[200], t[360]
        );
    }
}
