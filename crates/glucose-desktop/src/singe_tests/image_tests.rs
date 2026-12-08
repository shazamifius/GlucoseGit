//! **La règle de l'image** (🐞 50, fiche 281) : après chaque geste du singe, l'image peinte par
//! régions — ce que la sonde et les déclarations ont trouvé — est, au pixel près, celle qu'un
//! rendu complet donnerait. Une zone oubliée laisse un morceau d'image périmé : le pire défaut,
//! parce qu'il se voit et qu'on ne sait pas d'où il vient. Les 🐞 51 et 52 en étaient deux.
//!
//! Lente (deux images par geste) : jouée par `singe_281_l_image_par_regions_est_l_image_complete`
//! et, sur une longue partie, par `GLUCOSE_SINGE_IMAGE=1 bash outils/singe.sh`.

use crate::app::GlucoseApp;

/// Une fenêtre de bureau : la marge des régions est la portée des lueurs, plus de cent pixels.
const TAILLE: (u32, u32) = (
    crate::app::fenetre::TAILLE_INITIALE.0 as u32,
    crate::app::fenetre::TAILLE_INITIALE.1 as u32,
);

/// La règle est-elle demandée pour cette partie ?
pub(super) fn demandee() -> bool {
    std::env::var_os("GLUCOSE_SINGE_IMAGE").is_some()
}

/// **L'image que le geste a laissée**, peinte comme l'application la peint — puis la même,
/// peinte en entier : l'écart, s'il y en a un (premier pixel, nombre de pixels).
pub(super) fn l_image_par_regions_trompe(app: &mut GlucoseApp) -> Option<String> {
    if app.pixmap.is_none() {
        app.une_image_sans_fenetre(TAILLE);
        return None;
    }
    // La taille de la fenêtre a pu changer (un geste qui l'agrandit) : l'image s'y refait.
    let taille = app
        .pixmap
        .as_ref()
        .map(|p| (p.width(), p.height()))
        .filter(|t| *t == TAILLE);
    if taille.is_none() {
        app.pixmap = None;
        app.une_image_sans_fenetre(TAILLE);
        return None;
    }
    // Le message passager s'estompe avec l'horloge : entre les deux images, il a changé sans
    // qu'aucun geste ne le touche. Il se retire des deux — la règle juge les gestes, pas le temps.
    if app.ui.current_toast.take().is_some() {
        app.tout_repeindre();
        app.peindre_ce_qui_a_change(TAILLE, false);
        return None;
    }
    // Ce que la boucle de l'application fait entre deux événements : les réveils — une photo
    // qui finit de se décoder, un message qui s'efface — demandent leur image.
    let _ = app.prochain_reveil();
    app.peindre_ce_qui_a_change(TAILLE, false);
    let par_regions = app.pixmap.as_ref()?.data().to_vec();
    // Pas au repos — une photo arrive, une animation court — : le temps change l'image entre les
    // deux peintures, sans geste. La règle juge les gestes : elle attend le repos.
    let _ = app.prochain_reveil();
    if app.une_image_est_demandee() {
        app.tout_repeindre();
        app.peindre_ce_qui_a_change(TAILLE, false);
        return None;
    }
    app.tout_repeindre();
    app.peindre_ce_qui_a_change(TAILLE, false);
    let complete = app.pixmap.as_ref()?;
    if let Some(d) = std::env::var_os("GLUCOSE_SINGE_PNG") {
        let d = std::path::PathBuf::from(d);
        let _ = complete.save_png(d.join("complete.png"));
        let taille = tiny_skia::IntSize::from_wh(TAILLE.0, TAILLE.1)?;
        let p = tiny_skia::Pixmap::from_vec(par_regions.clone(), taille)?;
        let _ = p.save_png(d.join("regions.png"));
    }
    let complete = complete.data();
    let differents: Vec<usize> = (0..complete.len() / 4)
        .filter(|i| par_regions[i * 4..i * 4 + 4] != complete[i * 4..i * 4 + 4])
        .collect();
    let premier = *differents.first()?;
    let (x, y) = (premier as u32 % TAILLE.0, premier as u32 / TAILLE.0);
    Some(format!(
        "{} pixels diffèrent, le premier en ({x}, {y})",
        differents.len()
    ))
}

/// Le cas trouvé par le singe (graine 0), rejoué pour le regarder.
#[test]
#[ignore = "à la main : GLUCOSE_SINGE_IMAGE=1 GLUCOSE_SINGE_PNG=<dossier>"]
fn singe_281_rejouer() {
    use super::gestes_tests::Geste;
    use winit::event::MouseButton;
    use winit::keyboard::{Key, NamedKey};
    let gestes = [
        Geste::Touche(Key::Character("?".into())),
        Geste::Deposer(209, 3),
        Geste::Aller(693.5630724278399, 378.72663154304456),
    ];
    let _ = MouseButton::Left;
    let _ = NamedKey::End;
    if let Some(c) = super::jouer(&gestes) {
        panic!("{} : {}", c.regle, c.detail);
    }
}
