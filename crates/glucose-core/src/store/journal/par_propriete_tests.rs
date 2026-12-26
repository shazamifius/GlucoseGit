//! FUSION-132 : un geste ne pose que les champs qu'il a changés.

use super::*;
use std::cell::Cell;

thread_local! {
    pub(super) static EN_DIRECT: Cell<Lecture> = const { Cell::new(Lecture::ParChamp) };
}

impl Lecture {
    /// Ce que fait un appareil dont la version lit ainsi ce qui lui arrive.
    pub(crate) fn chez_qui_lit_ainsi<R>(self, fait: impl FnOnce() -> R) -> R {
        let avant = EN_DIRECT.replace(self);
        let rendu = fait();
        EN_DIRECT.set(avant);
        rendu
    }
}

fn texte(t: &str, largeur: Option<f64>) -> Annotation {
    let mut a = Annotation::text("t", 0.0, 0.0, t);
    if let Annotation::Text { width, .. } = &mut a {
        *width = largeur;
    }
    a
}

/// Bob a élargi le texte ; le geste d'Alice, qui l'a récrit, arrive : les deux restent.
#[test]
fn deux_champs_differents_restent_tous_les_deux() {
    let avant = texte("avant", None);
    let present = texte("avant", Some(500.0));
    let apres = texte("d'Alice", None);
    let (fondu, pris) = Annotation::fondre(&present, &avant, &apres);
    assert_eq!(fondu, texte("d'Alice", Some(500.0)));
    assert!(pris.is_empty(), "{pris:?}");
}

/// Le même champ, changé des deux côtés autrement : le geste l'emporte, et le champ est rendu.
#[test]
fn le_meme_champ_le_geste_l_emporte_et_le_dit() {
    let avant = BoardImage::new("b", 0.0, 0.0, 100.0, 100.0);
    let mut present = avant.clone();
    present.width = 300.0;
    present.x = 7.0;
    let mut apres = avant.clone();
    apres.width = 200.0;
    let (fondu, pris) = BoardImage::fondre(&present, &avant, &apres);
    assert_eq!((fondu.width, fondu.x), (200.0, 7.0));
    assert_eq!(pris, ["width"]);
    // La même valeur des deux côtés n'est pas un conflit.
    let (_, pris) = BoardImage::fondre(&apres, &avant, &apres);
    assert!(pris.is_empty());
}

/// Une note qui a changé de sorte : le nœud entier, et un conflit si un autre l'avait touchée.
#[test]
fn une_autre_sorte_remplace_le_tout() {
    let avant = texte("avant", None);
    let apres = Annotation::sticky("t", 0.0, 0.0, "post-it");
    let (fondu, pris) = Annotation::fondre(&avant, &avant, &apres);
    assert_eq!((fondu, pris.len()), (apres.clone(), 0));
    let (_, pris) = Annotation::fondre(&texte("autre", None), &avant, &apres);
    assert_eq!(pris, ["la sorte"]);
}
