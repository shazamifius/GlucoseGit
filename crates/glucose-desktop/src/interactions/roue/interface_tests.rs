//! Les épreuves de la roue sur une couleur de l'interface (THEME-2, fiche 221) : par la palette,
//! puis les vrais gestes de la roue — sur un dossier d'application à soi, jamais le sien.

use super::super::tests::{ecran, lacher, plat, presser, touche};
use crate::app::GlucoseApp;
use crate::commandes::palette::But;
use crate::commandes::Commande;
use crate::theme::{Theme, FICHIER};
use crate::ui::question::{Reponse, Suite};
use glucose_core::couleur::roue::PlaceDansLaRoue;
use glucose_core::couleur::Oklch;
use winit::keyboard::NamedKey;

const SIENNE: &str = "# le mien\nbg_header #203040\n";

/// Son dossier d'application, son `theme.txt` dedans, et Glucose qui l'habite.
fn chez_lui(nom: &str, couche: &str) -> (GlucoseApp, std::path::PathBuf) {
    let ici = std::env::temp_dir().join(format!("glucose-interface-{nom}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&ici);
    std::fs::create_dir_all(&ici).expect("le dossier d'essai");
    std::fs::write(ici.join(FICHIER), couche).expect("theme.txt");
    let mut app = GlucoseApp::new();
    app.habiter(&ici);
    app.ui.current_toast = None;
    (app, ici)
}

fn sa_couche(ici: &std::path::Path) -> String {
    std::fs::read_to_string(ici.join(FICHIER)).expect("theme.txt")
}

/// La roue posée sur cette couleur, comme la main l'y mènerait.
fn poser(app: &mut GlucoseApp, octets: (u8, u8, u8)) {
    app.poser_la_place(PlaceDansLaRoue::de(Oklch::des_octets(octets), 0.0));
}

fn apres(app: &GlucoseApp) -> (u8, u8, u8) {
    app.ui
        .roue
        .as_ref()
        .and_then(|r| r.apres)
        .expect("une couleur")
}

/// **« Couleur de l'interface… » trouve une couleur par ce qu'elle peint**, et Entrée ouvre la
/// roue sur elle, à sa couleur d'aujourd'hui.
#[test]
fn theme_2_la_palette_trouve_la_couleur_et_ouvre_la_roue() {
    let (mut app, ici) = chez_lui("palette", SIENNE);
    app.executer(Commande::CouleurDeLInterface);
    let Some((_, Suite::Palette(etat))) = app.ui.question.clone() else {
        panic!("la palette");
    };
    assert_eq!(etat.but, But::Interface);
    let toutes = crate::theme::les_couleurs_dites().len();
    assert_eq!(
        app.total_de_la_palette(&etat),
        toutes,
        "toutes, sans filtre"
    );
    if let Some((q, _)) = app.ui.question.as_mut() {
        q.champ.as_mut().expect("le champ").texte = "barre du haut".into();
    }
    app.suivre_la_palette();
    let Some((question, _)) = app.ui.question.clone() else {
        panic!("toujours la palette");
    };
    assert_eq!(question.choix[0].0, "La barre du haut");
    let dit = &question.precisions[0].1.texte;
    assert!(
        dit.contains("bg_header") && dit.contains("#203040"),
        "{dit}"
    );
    app.repondre_a_la_question(Some(Reponse::Choix(0)));
    let roue = app.ui.roue.as_ref().expect("la roue");
    assert_eq!(roue.interface.as_ref().map(|s| s.nom), Some("bg_header"));
    assert_eq!(
        roue.avant,
        Some((0x20, 0x30, 0x40)),
        "sa couleur d'aujourd'hui"
    );
    touche(&mut app, NamedKey::Enter);
    assert!(app.ui.roue.is_none(), "fermée");
    assert_eq!(sa_couche(&ici), SIENNE, "rien touché, rien écrit");
    let _ = std::fs::remove_dir_all(&ici);
}

/// **La roue change l'interface en direct, sans rien écrire ; Entrée écrit sa ligne**, à la fin
/// de sa couche, le reste et ses commentaires intacts — et Glucose relancé la retrouve.
#[test]
fn theme_2_en_direct_puis_entree_l_ecrit() {
    let (mut app, ici) = chez_lui("entree", SIENNE);
    app.ouvrir_la_roue_sur_l_interface("bg_canvas");
    poser(&mut app, (200, 40, 30));
    let vue = app.renderer.theme.bg_canvas;
    assert_ne!(vue, Theme::dark().bg_canvas, "en direct");
    assert_eq!(sa_couche(&ici), SIENNE, "rien d'écrit pendant le glisser");
    let (r, g, b) = apres(&app);
    touche(&mut app, NamedKey::Enter);
    assert!(app.ui.roue.is_none(), "fermée");
    let ligne = format!("{:<25} #{r:02x}{g:02x}{b:02x}\n", "bg_canvas");
    assert_eq!(sa_couche(&ici), format!("{SIENNE}{ligne}"));
    assert_eq!(app.renderer.theme.bg_canvas, vue);
    let mut relance = GlucoseApp::new();
    relance.habiter(&ici);
    assert_eq!(relance.renderer.theme.bg_canvas, vue, "relancé");
    assert_eq!(
        relance.renderer.theme.bg_header,
        app.renderer.theme.bg_header
    );
    let _ = std::fs::remove_dir_all(&ici);
}

/// **Échap rend le thème d'avant**, et n'écrit rien.
#[test]
fn theme_2_echap_rend_le_theme_d_avant() {
    let (mut app, ici) = chez_lui("echap", SIENNE);
    let avant = app.renderer.theme.empreinte();
    app.ouvrir_la_roue_sur_l_interface("bg_header");
    poser(&mut app, (10, 200, 10));
    assert_ne!(app.renderer.theme.empreinte(), avant);
    touche(&mut app, NamedKey::Escape);
    assert!(app.ui.roue.is_none());
    assert_eq!(app.renderer.theme.empreinte(), avant, "le thème d'avant");
    assert_eq!(sa_couche(&ici), SIENNE);
    let _ = std::fs::remove_dir_all(&ici);
}

/// **Retour arrière rend celle du preset** : sa ligne se retire à Entrée, et celle de Glucose
/// revient — en direct comme écrite.
#[test]
fn theme_2_retour_arriere_rend_celle_du_preset() {
    let (mut app, ici) = chez_lui(
        "retour",
        "bg_canvas #102030\n# le mien\nbg_header #203040\n",
    );
    assert_ne!(app.renderer.theme.bg_canvas, Theme::dark().bg_canvas);
    app.ouvrir_la_roue_sur_l_interface("bg_canvas");
    touche(&mut app, NamedKey::Backspace);
    assert_eq!(
        app.renderer.theme.bg_canvas,
        Theme::dark().bg_canvas,
        "en direct"
    );
    touche(&mut app, NamedKey::Enter);
    assert_eq!(sa_couche(&ici), SIENNE, "sa ligne seule s'est retirée");
    assert_eq!(app.renderer.theme.bg_canvas, Theme::dark().bg_canvas);
    let _ = std::fs::remove_dir_all(&ici);
}

/// **L'opacité d'une couleur reste** : la roue ne règle que la teinte et la clarté.
#[test]
fn theme_2_l_opacite_de_la_couleur_reste() {
    let (mut app, ici) = chez_lui("opacite", "");
    let theme = Theme::dark();
    let (nom, alpha) = crate::theme::les_couleurs_dites()
        .into_iter()
        .map(|(nom, _)| {
            (
                nom,
                theme
                    .couleur_nommee(nom)
                    .expect("nommée")
                    .to_color_u8()
                    .alpha(),
            )
        })
        .find(|(_, alpha)| *alpha < 255)
        .expect("une couleur translucide");
    app.ouvrir_la_roue_sur_l_interface(nom);
    poser(&mut app, (40, 90, 200));
    let vue = app.renderer.theme.couleur_nommee(nom).expect("nommée");
    assert_eq!(vue.to_color_u8().alpha(), alpha, "en direct");
    app.valider_la_roue();
    assert!(
        sa_couche(&ici)
            .trim_end()
            .ends_with(&format!("{alpha:02x}")),
        "écrite"
    );
    let _ = std::fs::remove_dir_all(&ici);
}

/// **Un fichier qui ne se lit pas ne s'écrit pas** : on l'écraserait. Le changement vaut pour la
/// session, et le message le dit.
#[test]
fn theme_2_un_fichier_illisible_ne_s_ecrase_pas() {
    let (mut app, ici) = chez_lui("illisible", "");
    std::fs::remove_file(ici.join(FICHIER)).expect("retiré");
    std::fs::create_dir(ici.join(FICHIER)).expect("un dossier à sa place : illisible");
    app.ouvrir_la_roue_sur_l_interface("bg_canvas");
    poser(&mut app, (200, 40, 30));
    let vue = app.renderer.theme.bg_canvas;
    app.valider_la_roue();
    assert!(ici.join(FICHIER).is_dir(), "rien d'écrasé");
    assert_eq!(app.renderer.theme.bg_canvas, vue, "pour la session");
    let dit = app.ui.toast_message().unwrap_or_default().to_string();
    assert!(dit.contains("pour cette session"), "{dit}");
    let _ = std::fs::remove_dir_all(&ici);
}

/// **Sans rien de choisi, la roue de l'interface se tient** : elle se place au bas de l'écran, et
/// un clic sur son disque la règle au lieu de la fermer.
#[test]
fn theme_2_la_roue_de_l_interface_se_tient_sans_selection() {
    let (mut app, ici) = chez_lui("sans-selection", SIENNE);
    app.store.clear_selection();
    app.ouvrir_la_roue_sur_l_interface("bg_canvas");
    let (x, y, d) = plat(&app).disque;
    let e = ecran(&app);
    assert!(y + d <= e.height && x >= 0.0, "dans l'écran");
    presser(&mut app, (x + d * 0.8, y + d / 2.0));
    lacher(&mut app);
    assert!(app.ui.roue.is_some(), "toujours ouverte");
    assert_ne!(
        app.renderer.theme.bg_canvas,
        Theme::dark().bg_canvas,
        "réglée"
    );
    let _ = std::fs::remove_dir_all(&ici);
}
