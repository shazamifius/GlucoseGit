//! L'horloge d'un message part à sa première image (🐞 100).

use super::{render_toast, Toast, ToastRepaint};
use crate::theme::Theme;
use crate::typography::Typography;
use std::time::{Duration, Instant};

/// Né bien avant que la fenêtre se montre (un document de 105 Mo se lit d'abord), un message
/// attend son image : il ne s'efface pas, et demande à être dessiné.
#[test]
fn un_message_jamais_dessine_attend_sa_premiere_image() {
    let mut t = Toast::new("Le document ne s'écrit pas sur place");
    t.duration = Duration::from_millis(5); // le chargement dure plus que toute sa vie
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
    render_toast(&mut p.as_mut(), &t, &typo, &theme, 800.0, 572.0, 1.0);
    let depart = t
        .montre_depuis
        .get()
        .expect("dessiné, son horloge est partie");
    render_toast(&mut p.as_mut(), &t, &typo, &theme, 800.0, 572.0, 1.0);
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
