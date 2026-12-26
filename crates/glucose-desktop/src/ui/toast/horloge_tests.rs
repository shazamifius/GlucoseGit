//! L'horloge d'un message part à sa première image (🐞 100).

use super::{render_toast, Toast, ToastRepaint, Vie};
use crate::theme::Theme;
use crate::typography::Typography;
use std::time::{Duration, Instant};

/// Né bien avant que la fenêtre se montre (un document de 105 Mo se lit d'abord), un message
/// attend son image : il ne s'efface pas, et demande à être dessiné.
#[test]
fn un_message_jamais_dessine_attend_sa_premiere_image() {
    let mut t = Toast::new("Le document ne s'écrit pas sur place");
    t.vie = Vie::Passe(Duration::from_millis(5)); // le chargement dure plus que toute sa vie
    std::thread::sleep(Duration::from_millis(20));
    assert!(!t.is_expired(), "jamais vu, il ne peut pas être passé");
    assert_eq!(
        t.repaint_need(),
        ToastRepaint::Attend,
        "sa première image est due"
    );
    assert_eq!(t.alpha(), 0.0, "son fondu d'entrée n'a pas commencé");
}

/// L'image qui le dessine fait partir l'horloge, et la suivante ne la remet pas à zéro.
#[test]
fn la_premiere_image_fait_partir_l_horloge_une_seule_fois() {
    let t = Toast::new("Enregistré");
    let (typo, theme) = (Typography::new(), Theme::dark());
    let mut p = tiny_skia::Pixmap::new(800, 600).expect("pixmap");
    render_toast(
        &mut p.as_mut(),
        &t,
        &typo,
        &theme,
        crate::ui::visible::Visible::nu((800.0, 600.0)),
        572.0,
        1.0,
    );
    let depart = t
        .montre_depuis
        .get()
        .expect("dessiné, son horloge est partie");
    render_toast(
        &mut p.as_mut(),
        &t,
        &typo,
        &theme,
        crate::ui::visible::Visible::nu((800.0, 600.0)),
        572.0,
        1.0,
    );
    assert_eq!(
        t.montre_depuis.get(),
        Some(depart),
        "une autre image ne la remet pas à zéro"
    );
    t.montre_depuis.set(Some(
        Instant::now() - Duration::from_millis(Toast::DURATION_MS),
    ));
    assert!(t.is_expired(), "vu sa durée entière, il s'en va");
}

/// **Un message à lire part au geste, jamais sur une minuterie** :
/// appuyer sur lui le ferme, et l'appui ne va pas plus loin ; appuyer ailleurs le ferme aussi,
/// et l'appui continue ; jamais celui qu'aucune image n'a montré.
#[test]
fn un_geste_ferme_le_message_a_lire() {
    let (store, typo) = (
        glucose_core::store::Store::new("message"),
        Typography::new(),
    );
    let ecran = (1440.0, 900.0);
    let mut ui = crate::ui::UiState::new();
    ui.show_alerte("Ce fichier est abîmé.");
    assert_eq!(
        ui.un_geste(None, &store, &typo),
        None,
        "pas encore vu : il reste"
    );
    let vu = |ui: &crate::ui::UiState| {
        let t = ui.current_toast.as_ref().expect("il est là");
        t.montre_depuis
            .set(Some(Instant::now() - Duration::from_secs(3600)));
    };
    vu(&ui);
    let bas = super::bas_du_toast(
        Some(&store),
        &typo,
        (ui.ecran_visible(ecran), ui.scale_factor),
    );
    let message = &ui.current_toast.as_ref().expect("il est là").message;
    let ((x, y, l, h), _) = super::placer_le_toast(
        message,
        &typo,
        (ui.ecran_visible(ecran), bas),
        ui.scale_factor,
    );
    let dessus = Some(((x + l / 2.0, y + h / 2.0), ecran));
    assert_eq!(
        ui.un_geste(dessus, &store, &typo),
        Some(super::Trouve::Message),
        "l'appui sur lui le ferme"
    );
    assert!(ui.current_toast.is_none());
    ui.show_toast_a_lire("Ton travail non enregistré est revenu.");
    vu(&ui);
    assert_eq!(
        ui.un_geste(Some(((5.0, 5.0), ecran)), &store, &typo),
        Some(super::Trouve::Ailleurs)
    );
    assert!(
        ui.current_toast.is_none(),
        "un appui ailleurs le ferme aussi"
    );
    ui.show_toast("Enregistré");
    vu(&ui);
    assert_eq!(
        ui.un_geste(None, &store, &typo),
        None,
        "ce qui passe n'attend pas le geste"
    );
    // Encore à l'écran, un appui à côté le laisse, et continue ; un appui sur lui le ferme (🐞 364).
    ui.show_toast("Enregistré");
    let t = ui.current_toast.as_ref().expect("il est là");
    t.montre_depuis.set(Some(Instant::now()));
    let a_cote = Some(((5.0, 5.0), ecran));
    assert_eq!(ui.un_geste(a_cote, &store, &typo), None);
    assert!(ui.current_toast.is_some(), "un appui à côté le laisse");
    assert_eq!(
        ui.un_geste(dessus, &store, &typo),
        Some(super::Trouve::Message)
    );
    assert!(ui.current_toast.is_none());
}

/// L'alerte est au jaune (l'avertissement) ; le message ordinaire, jamais.
#[test]
fn l_alerte_est_au_jaune() {
    let (typo, theme) = (Typography::new(), Theme::dark());
    let jaune = |t: &Toast| {
        t.montre_depuis
            .set(Some(Instant::now() - Duration::from_secs(1)));
        let mut p = tiny_skia::Pixmap::new(800, 600).expect("pixmap");
        render_toast(
            &mut p.as_mut(),
            t,
            &typo,
            &theme,
            crate::ui::visible::Visible::nu((800.0, 600.0)),
            572.0,
            1.0,
        );
        let a = theme.accent_primary;
        let cible = [a.red(), a.green(), a.blue()].map(|c| (c * 255.0) as i32);
        p.pixels().iter().any(|px| {
            let c = px.demultiply();
            let ecart = [c.red(), c.green(), c.blue()]
                .iter()
                .zip(cible)
                .map(|(&v, w)| (i32::from(v) - w).abs())
                .max();
            ecart.is_some_and(|e| e <= 8) && c.alpha() == 255
        })
    };
    assert!(
        jaune(&Toast::alerte("Ce fichier est abîmé.")),
        "bordé et écrit au jaune"
    );
    assert!(
        !jaune(&Toast::a_lire("Enregistré")),
        "le jaune est parcimonieux"
    );
}
