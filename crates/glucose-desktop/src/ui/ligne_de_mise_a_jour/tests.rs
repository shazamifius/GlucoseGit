//! La ligne de la mise à jour (🐞 189) : ses mots, où elle se dessine, et que le toucher tombe
//! là où elle est dessinée.

use super::*;
use crate::mise_a_jour::version::Version;
use crate::params::Pointer;
use crate::ui::onglets::bout;
use crate::ui::{handle_ui_click, Synchro, UiAction};
use glucose_core::store::Store;
use tiny_skia::Pixmap;

const LARGEUR: f32 = 1440.0;

fn proposition(version: &str) -> Proposition {
    Proposition {
        version: Version::lire(version).expect("une version"),
        notes: "des notes longues qui ne vont pas dans la ligne".into(),
        url: String::new(),
        signature: String::new(),
    }
}

/// La bande rendue par le chemin de l'application, à cette largeur.
fn bande(ui: &mut UiState, store: &Store, largeur: f32) -> Pixmap {
    let (typo, theme) = (Typography::new(), Theme::dark());
    let mut pixmap = Pixmap::new(largeur as u32, ui.header_height().ceil() as u32).unwrap();
    let dehors = Pointer { x: -1.0, y: -1.0 };
    crate::ui::bande::render_bande(
        &mut pixmap.as_mut(),
        store,
        ui,
        &typo,
        &theme,
        largeur,
        dehors,
    );
    pixmap
}

/// **Combien de pixels de sa boîte la ligne change** : la bande rendue sans elle, puis avec.
/// Une ligne tenue mais jamais dessinée — une clé du cache qui l'oublie — en change zéro.
pub(crate) fn encre(ui: &mut UiState, store: &Store, largeur: f32) -> usize {
    let typo = Typography::new();
    let Some(place) = bout(store, ui, &typo, largeur).ligne else {
        return 0;
    };
    let [x, y, l, h] = place.boite;
    let ligne = ui.mise_a_jour.take();
    let sans = bande(ui, store, largeur);
    ui.mise_a_jour = ligne;
    let avec = bande(ui, store, largeur);
    let (x0, y0) = (x.max(0.0) as u32, y.max(0.0) as u32);
    let (x1, y1) = ((x + l) as u32, (y + h) as u32);
    (y0..y1.min(avec.height()))
        .flat_map(|py| (x0..x1.min(avec.width())).map(move |px| (px, py)))
        .filter(|&(px, py)| avec.pixel(px, py) != sans.pixel(px, py))
        .count()
}

/// Le toucher au milieu de sa boîte.
fn toucher(ui: &mut UiState, store: &Store, largeur: f32) -> Option<UiAction> {
    let typo = Typography::new();
    let place = bout(store, ui, &typo, largeur).ligne;
    let [x, y, l, h] = place.expect("sa boîte").boite;
    handle_ui_click(x + l / 2.0, y + h / 2.0, largeur, 900.0, store, ui, &typo)
}

/// **Chaque cause se dit en mots** : « pas de réseau » n'est pas « le serveur répond 404 », ni
/// « signature refusée » ; aucune ne dit « impossible » seul. Une version à installer et un
/// échec se touchent ; un téléchargement ou une vérification en cours, non.
#[test]
fn bug_189_chaque_cause_se_dit_en_mots() {
    let textes: Vec<String> = Cause::TOUTES
        .iter()
        .map(|c| Ligne::Injoignable(*c).texte())
        .collect();
    assert!(textes[0].contains("pas de réseau"), "{}", textes[0]);
    let serveur = Ligne::Injoignable(Cause::Serveur(404)).texte();
    assert!(
        serveur.contains("404") && !serveur.contains("réseau"),
        "{serveur}"
    );
    assert!(Ligne::Injoignable(Cause::Signature)
        .texte()
        .contains("signature"));
    for (i, t) in textes.iter().enumerate() {
        assert!(!t.contains("impossible"), "{t}");
        assert!(
            textes[i + 1..].iter().all(|u| u != t),
            "deux causes, les mêmes mots : {t}"
        );
    }
    let p = proposition("2.0.4-beta.17");
    assert_eq!(
        Ligne::Proposee(p.clone()).texte(),
        "Glucose 2.0.4-beta.17 disponible · installer"
    );
    assert!(Ligne::Proposee(p.clone()).touchable());
    assert!(Ligne::Injoignable(Cause::Reseau).touchable());
    assert!(!Ligne::EnCours(p).touchable());
    assert!(!Ligne::Verifie.touchable());
}

/// **Elle se dessine, à gauche du témoin du partage, et se touche là où elle est dessinée** :
/// la bande se refait d'elle-même quand elle paraît ; le témoin reste entier.
#[test]
fn bug_189_la_ligne_se_dessine_et_se_touche_ou_elle_est() {
    let store = Store::new("ligne");
    let mut ui = UiState::new();
    ui.synchro = Some(Synchro::Reliee);
    bande(&mut ui, &store, LARGEUR);
    ui.mise_a_jour = Some(Ligne::Proposee(proposition("2.0.4-beta.17")));
    assert!(
        encre(&mut ui, &store, LARGEUR) > 100,
        "la ligne ne se voit pas"
    );
    let typo = Typography::new();
    let fin = bout(&store, &ui, &typo, LARGEUR);
    let temoin = fin.bord_du_temoin(LARGEUR);
    let [x, _, l, _] = fin.ligne.unwrap().boite;
    assert!(
        x + l <= temoin + 0.5 && temoin < LARGEUR,
        "elle couvre le témoin"
    );
    assert_eq!(toucher(&mut ui, &store, LARGEUR), Some(UiAction::MiseAJour));
    ui.mise_a_jour = Some(Ligne::EnCours(proposition("2.0.4-beta.17")));
    assert_ne!(
        toucher(&mut ui, &store, LARGEUR),
        Some(UiAction::MiseAJour),
        "un téléchargement en cours n'est pas un bouton"
    );
}

/// **Elle tient sur un téléphone debout**, à côté d'un témoin du partage coupé : une version à installer garde au moins son
/// signe, un échec se tait plutôt que de cacher un onglet (🐞 490).
#[test]
fn bug_189_la_ligne_tient_sur_un_telephone_debout() {
    let (store, typo) = (Store::new("telephone"), Typography::new());
    let mut ui = UiState::new();
    ui.synchro = Some(Synchro::Coupee(3));
    for (ligne, reste) in [
        (Ligne::Proposee(proposition("2.0.4-beta.17")), true),
        (Ligne::Injoignable(Cause::Serveur(503)), false),
    ] {
        ui.mise_a_jour = Some(ligne);
        let place = bout(&store, &ui, &typo, 411.0).ligne;
        assert_eq!(place.is_some(), reste, "{place:?}");
        assert!(place.is_none_or(|p| p.x >= 0.0), "elle sort de l'écran");
    }
}
