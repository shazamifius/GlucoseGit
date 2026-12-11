//! **Un en-tête abîmé, réparé sur place** (le chef, 11/12 10 h 45 ; fiche 330) : l'original rangé
//! entier dans `recuperation/` d'abord, puis seuls ses seize octets récrits, à l'ouverture, sous le
//! verrou du scribe — seulement si le fichier s'écrit sur place. Un seul message.

use super::futur_tests::{ajouter, document};
use super::tests::{application, dossier};
use super::Abime;
use glucose_core::persist::histoire::{self, nature, ENTETE};
use std::path::{Path, PathBuf};

/// **Rouvrir, « réparer seul » choisi** (fiche 334) : la réparation de la fiche 330, sans la
/// question qui la précède désormais.
fn rouvrir(d: &Path, chemin: &Path) -> crate::app::GlucoseApp {
    let mut app = application(d);
    app.lancement.reglages = d.join("reglages");
    crate::persist::reparer::retenir_sans_demander(&app.lancement.reglages, true).unwrap();
    app.open_from(chemin.to_path_buf());
    app
}

/// Un document intact : un geste, puis un jalon qui le confirme (une entrée sans suivante qu'on ne
/// peut pas vérifier serait une fin déchirée). Rend son chemin, ses octets, et la place de
/// l'en-tête de son premier geste.
pub(super) fn intact(nom: &str) -> (PathBuf, PathBuf, Vec<u8>, usize) {
    let d = dossier(nom);
    let chemin = document(&d);
    let jalon = histoire::Jalon {
        instant: 0,
        genre: histoire::Genre::Enregistrement,
        libelle: String::new(),
    };
    ajouter(&chemin, nature::JALON, &histoire::contenu_jalon(&jalon));
    let o = histoire::ouvrir(&mut std::fs::File::open(&chemin).unwrap()).unwrap();
    let t = o.gestes[0].tranche;
    let place = usize::try_from(t.offset).unwrap() - ENTETE;
    let octets = std::fs::read(&chemin).unwrap();
    (d, chemin, octets, place)
}

pub(super) fn ranges(d: &Path) -> Vec<Vec<u8>> {
    let dossier = d.join("brouillons").join("recuperation");
    let Ok(lus) = std::fs::read_dir(dossier) else {
        return Vec::new();
    };
    lus.flatten()
        .map(|e| std::fs::read(e.path()).unwrap())
        .collect()
}

pub(super) fn message(app: &crate::app::GlucoseApp) -> String {
    app.ui
        .current_toast
        .as_ref()
        .map(|t| t.message.clone())
        .unwrap_or_default()
}

/// **Chaque place de l'en-tête** du premier geste : abîmée, réparée à l'ouverture, relue égale à
/// l'octet près à la copie intacte ; l'original abîmé rangé entier ; dit une fois — rouverte,
/// plus rien.
#[test]
fn test_330_chaque_octet_de_l_en_tete_se_repare_sur_place() {
    let (d, chemin, octets, place) = intact("en-tete-330");
    for i in 0..ENTETE {
        let _ = std::fs::remove_dir_all(d.join("brouillons"));
        let mut abime = octets.clone();
        abime[place + i] ^= 0x5a;
        std::fs::write(&chemin, &abime).unwrap();

        let app = rouvrir(&d, &chemin);
        assert_eq!(
            std::fs::read(&chemin).unwrap(),
            octets,
            "l'octet {i} de l'en-tête : réparé à l'octet près"
        );
        assert_eq!(
            ranges(&d),
            vec![abime.clone()],
            "l'original abîmé, rangé entier"
        );
        let dit = message(&app);
        assert!(dit.contains("a été réparé"), "octet {i} : {dit}");
        assert_eq!(app.disque.abime, Abime::Intact);
        drop(app);

        let encore = rouvrir(&d, &chemin);
        let dit = message(&encore);
        assert!(!dit.contains("réparé") && !dit.contains("abîmé"), "{dit}");
        assert_eq!(ranges(&d).len(), 1, "rien de plus n'est rangé");
    }
}

/// Un fichier en lecture seule n'est pas touché d'un octet, et rien n'est rangé.
#[test]
fn test_330_lecture_seule_rien_n_est_touche() {
    let (d, chemin, octets, place) = intact("en-tete-330-lecture-seule");
    let mut abime = octets;
    abime[place] ^= 0x5a;
    std::fs::write(&chemin, &abime).unwrap();
    let mut droits = std::fs::metadata(&chemin).unwrap().permissions();
    droits.set_readonly(true);
    std::fs::set_permissions(&chemin, droits.clone()).unwrap();
    let app = rouvrir(&d, &chemin);
    assert_eq!(std::fs::read(&chemin).unwrap(), abime);
    assert!(ranges(&d).is_empty());
    assert!(!message(&app).contains("réparé"));
    drop(app);
    #[allow(clippy::permissions_set_readonly_false)]
    droits.set_readonly(false);
    std::fs::set_permissions(&chemin, droits).unwrap();
}

/// Un fichier qu'une autre fenêtre tient n'est pas touché d'un octet.
#[test]
fn test_330_tenu_ailleurs_rien_n_est_touche() {
    let (d, chemin, octets, place) = intact("en-tete-330-tenu");
    let mut abime = octets;
    abime[place + 5] ^= 0x5a;
    std::fs::write(&chemin, &abime).unwrap();
    let tient = crate::persist::verrou::ouvrir_seul(&mut std::fs::OpenOptions::new(), &chemin)
        .expect("une autre fenêtre le tient");
    let app = rouvrir(&d, &chemin);
    assert_eq!(std::fs::read(&chemin).unwrap(), abime);
    assert!(ranges(&d).is_empty());
    drop((app, tient));
}

/// **Un geste sauté n'est pas récrit** : son contenu abîmé, la bonne valeur n'est pas connue. Le
/// fichier s'écrit sur place (un instantané le suit), ses octets abîmés restent tels quels, et le
/// message revient à chaque ouverture — il dit vrai.
#[test]
fn test_330_un_geste_saute_n_est_pas_recrit() {
    let d = dossier("en-tete-330-saute");
    let chemin = document(&d);
    let o = histoire::ouvrir(&mut std::fs::File::open(&chemin).unwrap()).unwrap();
    let t = o.gestes[0].tranche;
    let instantane = histoire::contenu_instantane(&o.projet);
    ajouter(&chemin, nature::INSTANTANE, &instantane);
    let mut abime = std::fs::read(&chemin).unwrap();
    abime[usize::try_from(t.offset + t.longueur / 2).unwrap()] ^= 0x5a;
    std::fs::write(&chemin, &abime).unwrap();
    for _ in 0..2 {
        let app = rouvrir(&d, &chemin);
        assert_eq!(app.disque.abime, Abime::Saute);
        assert!(app.disque.intouchable.is_none(), "il s'écrit sur place");
        let lu = std::fs::read(&chemin).unwrap();
        assert_eq!(&lu[..abime.len()], &abime[..], "rien n'est récrit");
        assert!(ranges(&d).is_empty());
        assert!(message(&app).contains("abîmé à un endroit"));
    }
}
