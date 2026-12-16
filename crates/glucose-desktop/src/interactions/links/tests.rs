//! Ce qu'un `Ctrl`+clic accepte d'ouvrir — et surtout ce qu'il refuse.

use super::{adresse_d_un_lien, url_at};
use std::cell::RefCell;

thread_local! {
    /// Les pages qu'une épreuve a fait « ouvrir » — aucune ne s'ouvre sur son écran.
    pub(crate) static OUVERTES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Les pages ouvertes depuis le début de l'épreuve, dans l'ordre.
pub(crate) fn pages_ouvertes() -> Vec<String> {
    OUVERTES.with(|o| o.borrow().clone())
}

#[test]
fn test_ladresse_se_retrouve_depuis_nimporte_quel_octet_du_texte() {
    let source = "va voir [Glucose](https://exemple.fr) demain";
    let debut = source.find("Glucose").expect("le texte du lien");
    for at in debut..debut + "Glucose".len() {
        assert_eq!(
            url_at(source, at).as_deref(),
            Some("https://exemple.fr"),
            "octet {at}"
        );
    }
}

#[test]
fn test_hors_du_texte_du_lien_il_ny_a_rien_a_ouvrir() {
    let source = "va voir [Glucose](https://exemple.fr) demain";
    assert_eq!(url_at(source, 0), None, "avant");
    assert_eq!(url_at(source, source.len() - 2), None, "après");
    assert_eq!(url_at("rien qu'un texte", 3), None);
}

/// **🐞 153** (fiche 390) : un lien ne confie au système que `http`, `https` ou `mailto` ; un
/// programme, un fichier, un script ne partent jamais d'un clic.
#[test]
fn test_bug_153_seuls_http_https_et_mailto_sont_permis() {
    for adresse in [
        "file:///C:/Windows/System32/calc.exe",
        "javascript:alert(1)",
        "vbscript:x",
        "cmd:/c dir",
        "exemple.fr",
        "ftp://exemple.fr",
        "HTTPS://exemple.fr",
        "\\\\serveur\\partage\\x.exe",
    ] {
        assert!(
            !adresse_d_un_lien(adresse),
            "{adresse:?} ne doit jamais partir"
        );
    }
    for adresse in [
        "http://exemple.fr",
        "https://exemple.fr/a?b=c#d",
        "mailto:a@b.fr",
    ] {
        assert!(adresse_d_un_lien(adresse), "{adresse:?} doit s'ouvrir");
    }
}

/// L'adresse d'un lien se lit telle qu'écrite, quel que soit son schéma : le refus se décide
/// plus loin, et se dit (le clic n'est pas perdu en silence).
#[test]
fn test_ladresse_dun_lien_se_lit_telle_quelle() {
    for adresse in ["javascript:alert(1)", "https://exemple.fr/a?b=c&d|e^f%g"] {
        let source = format!("[clique]({adresse})");
        let at = source.find("clique").expect("le texte");
        assert_eq!(url_at(&source, at).as_deref(), Some(adresse));
    }
}

/// **🐞 153** : un lien refusé n'ouvre rien et le dit ; un lien permis part **tel quel**, ses
/// `&`, `|`, `^`, `%` et guillemets compris — c'est au système de l'ouvrir, pas à un interprète
/// de commandes de le lire.
#[test]
fn test_bug_153_le_refus_se_dit_et_ladresse_part_telle_quelle() {
    let mut app = crate::app::GlucoseApp::new();
    for refusee in ["file:///etc/passwd", "javascript:alert(1)"] {
        app.ui.current_toast = None;
        app.ouvrir_et_le_dire(refusee);
        assert_eq!(
            app.ui.toast_message(),
            Some(super::LIEN_REFUSE),
            "{refusee}"
        );
    }
    assert!(pages_ouvertes().is_empty(), "rien ne s'ouvre d'un refus");

    let piegee = "https://exemple.fr/?a=1&calc|calc^x%PATH%\"calc\"";
    app.ouvrir_et_le_dire(piegee);
    app.ouvrir_et_le_dire("mailto:a@b.fr");
    assert_eq!(pages_ouvertes(), [piegee, "mailto:a@b.fr"]);
}

/// Deux liens sur la même ligne : chacun rend le sien.
#[test]
fn test_chaque_lien_rend_sa_propre_adresse() {
    let source = "[a](https://un.fr) et [b](https://deux.fr)";
    let a = source.find('a').expect("a");
    let b = source.find("[b](").expect("b") + 1;
    assert_eq!(url_at(source, a).as_deref(), Some("https://un.fr"));
    assert_eq!(url_at(source, b).as_deref(), Some("https://deux.fr"));
}

// ── La chaîne complète : d'une position écran jusqu'à l'adresse ─────────────
//
// `url_at` savait déjà lire une source. Ce qu'aucun test ne disait, c'est si un **clic** y
// arrive : entre les deux il y a la caméra, l'arbitre de clic, et la traduction d'un point
// écran en offset d'octet dans une carte lue **au repos**, là où l'adresse est masquée. Trois
// occasions de se tromper, et l'essai à la main dit que le lien ne s'ouvre pas.

mod chaine {
    use crate::app::GlucoseApp;
    use crate::interactions::resize::tests::{render_frame, text_card};

    const LIEN: &str = "voir [ici](https://exemple.fr) maintenant";

    fn app_avec_lien() -> GlucoseApp {
        let mut app = GlucoseApp::new();
        if let Some(b) = app.store.active_board_mut() {
            b.annotations.clear();
            b.images.clear();
            b.viewport.x = 400.0;
            b.viewport.y = 300.0;
            b.viewport.scale = 1.0;
        }
        let board = app.store.project.active_board_id.clone();
        app.store
            .add_annotation(&board, text_card("l", 0.0, 0.0, 300.0, LIEN));
        render_frame(&mut app);
        app
    }

    /// Il existe un point de la carte rendue où le clic trouve l'adresse.
    ///
    /// Le test balaie la première ligne plutôt que de viser un pixel : viser demanderait de
    /// recalculer ici la mise en page, donc de refaire le travail qu'on veut justement
    /// vérifier. Ce qui compte est l'existence, pas la coordonnée exacte.
    #[test]
    fn test_a_click_somewhere_on_the_link_finds_its_address() {
        let app = app_avec_lien();
        let y = 300.0 + 12.0;
        let trouve = (400..700)
            .map(f64::from)
            .filter_map(|x| app.link_under((x, y)))
            .next();
        assert_eq!(
            trouve.as_deref(),
            Some("https://exemple.fr"),
            "aucun point de la ligne du lien ne rend son adresse"
        );
    }

    /// Et le texte autour, lui, n'en rend aucune : le lien a des bords.
    #[test]
    fn test_the_words_around_the_link_open_nothing() {
        let app = app_avec_lien();
        let y = 300.0 + 12.0;
        // Très à droite de la carte : hors du texte, donc hors du lien.
        assert_eq!(app.link_under((399.0, y)), None);
    }
}

/// **🐞 153** (fiche 390) : rien de ce qu'on confie à Windows n'y devient une commande. Chaque
/// charge vise un chemin qui n'existe pas (rien ne s'ouvre à l'écran), puis tente de lancer un
/// script de l'épreuve (`pN.cmd`, qui crée `preuveN`) par un métacaractère de `cmd` — `&`, `|`,
/// des guillemets refermés, `^`, `%`. La charge n'a pas d'espace : Rust ne la met donc pas entre
/// guillemets. Par `cmd /C start`, des dossiers de preuve naissent ; par `ShellExecuteExW`,
/// aucun. Sous Wine ici (`essai_wine.sh bug_153`), et sur la tâche Windows de la CI.
#[cfg(target_os = "windows")]
#[test]
fn test_bug_153_aucun_metacaractere_ne_lance_de_commande() {
    let base = std::env::temp_dir().join(format!("glucose-153-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).expect("le dossier de l'épreuve");
    let vise = base.join("nexiste-pas").display().to_string();
    let preuve = |n: usize| base.join(format!("preuve{n}"));
    let liaisons = ["&", "|", "\"\"&", "^&&", "%PATH%&"];
    let charges: Vec<String> = (0..liaisons.len())
        .map(|n| {
            let script = base.join(format!("p{n}.cmd"));
            let corps = format!("@md \"{}\"\r\n", preuve(n).display());
            std::fs::write(&script, corps).expect("le script de preuve");
            format!("{vise}{}{}", liaisons[n], script.display())
        })
        .collect();
    for charge in &charges {
        assert!(
            !charge.contains(' '),
            "la charge doit rester sans espace : {charge}"
        );
    }
    let ouverts: Vec<&String> = charges
        .iter()
        .filter(|c| super::confier_a_windows(c, "open"))
        .collect();
    // `cmd` aurait lancé le script sans attendre : on lui laisse le temps de finir.
    std::thread::sleep(std::time::Duration::from_millis(500));
    let nes: Vec<&String> = (0..charges.len())
        .filter(|&n| preuve(n).exists())
        .map(|n| &charges[n])
        .collect();
    let _ = std::fs::remove_dir_all(&base);
    assert!(nes.is_empty(), "une commande est partie : {nes:?}");
    assert!(
        ouverts.is_empty(),
        "un chemin qui n'existe pas s'est ouvert : {ouverts:?}"
    );
}
