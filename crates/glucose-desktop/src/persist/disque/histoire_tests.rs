//! **L'histoire gardée ouverte** (fiche 183) : la Time Machine et les IA relisent l'histoire à
//! chaque appel ; elle se prolonge des gestes neufs au lieu de se relire entière.

use super::tests::{application, dossier, image_suivante, noter};
use crate::app::GlucoseApp;
use glucose_core::persist::histoire;
#[cfg(not(windows))]
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

fn relue(chemin: &Path) -> histoire::Ouvert {
    let fichier = std::fs::File::open(chemin).expect("le fichier existe");
    histoire::ouvrir(&mut std::io::BufReader::new(fichier)).expect("le fichier se relit")
}

fn un_document(d: &Path, nom: &str, notes: usize) -> (GlucoseApp, PathBuf) {
    let chemin = d.join(nom);
    let mut app = application(d);
    app.save_to(chemin.clone());
    for i in 0..notes {
        noter(
            &mut app,
            &format!("{nom}-{i}"),
            &format!("la note {i} de {nom}"),
        );
        image_suivante(&mut app);
    }
    (app, chemin)
}

/// Chaque geste neuf paraît, et l'histoire relue est celle du fichier entier.
#[test]
fn test_histoire_ouverte_suit_chaque_geste() {
    let d = dossier("histoire-ouverte");
    let (mut app, chemin) = un_document(&d, "suivie.glucose", 1);
    let mut avant = app
        .lire_l_histoire()
        .expect("l'histoire se relit")
        .gestes
        .len();
    for i in 0..3 {
        noter(&mut app, &format!("neuve-{i}"), "écrite après la lecture");
        let o = app.lire_l_histoire().expect("l'histoire se relit");
        assert_eq!(o.gestes.len(), avant + 1, "le geste neuf paraît");
        assert_eq!(*o, relue(&chemin), "prolongée, elle est le fichier entier");
        avant = o.gestes.len();
    }
}

/// **Ce qui est déjà lu ne se relit pas** : un octet abîmé dans le premier geste, après la
/// lecture, ne la change pas — une relecture entière y arrêterait son rejeu (fiche 328).
/// Windows tient lui-même le fichier ouvert sans partage : personne d'autre ne l'abîme ni ne le
/// remplace, et l'épreuve, qui joue cet autre acteur, ne peut pas s'y jouer (Wine, 01/12 : code 32).
#[cfg(not(windows))]
#[test]
fn test_histoire_ouverte_ne_relit_pas_ce_qu_elle_a_lu() {
    let d = dossier("histoire-deja-lue");
    let (mut app, chemin) = un_document(&d, "lue.glucose", 2);
    let o = app.lire_l_histoire().expect("l'histoire se relit");
    let n = o.gestes.len();
    let premier = o.gestes[0].tranche;
    drop(o);
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .open(&chemin)
        .expect("le fichier s'ouvre");
    f.seek(SeekFrom::Start(premier.offset + premier.longueur / 2))
        .expect("le geste est là");
    f.write_all(&[0xA5]).expect("l'octet s'écrit");
    drop(f);
    assert_eq!(
        relue(&chemin).geste_en_echec,
        Some(0),
        "relu entier, son rejeu s'arrête"
    );
    noter(&mut app, "apres", "écrite après l'octet abîmé");
    let o = app.lire_l_histoire().expect("l'histoire se relit");
    // Relue entière, elle aurait enjambé l'octet abîmé (fiche 328), et compterait autant de gestes : c'est ce qui la trahit.
    assert_eq!(o.gestes.len(), n + 1);
    let relu = (o.geste_en_echec, o.abimees.len());
    assert_eq!(relu, (None, 0), "prolongée, rien de relu");
}

/// **Un fichier remplacé se relit entier** : ce qui suit l'histoire déjà lue ne suit plus sa
/// chaîne — c'est un autre fichier.
/// Windows tient lui-même le fichier ouvert sans partage : personne d'autre ne l'abîme ni ne le
/// remplace, et l'épreuve, qui joue cet autre acteur, ne peut pas s'y jouer (Wine, 01/12 : code 32).
#[cfg(not(windows))]
#[test]
fn test_histoire_ouverte_un_fichier_remplace_se_relit() {
    let d = dossier("histoire-remplacee");
    let (_, autre) = un_document(&d, "b.glucose", 4);
    let entier = std::fs::read(&autre).expect("b s'écrit");
    // Entier, il laisse derrière la place déjà lue de quoi voir qu'il en est un autre ; coupé dix octets après elle, rien
    // qu'une fin déchirée.
    for coupe in [false, true] {
        let (mut app, chemin) = un_document(&d, &format!("a-{coupe}.glucose"), 1);
        let lu = app.lire_l_histoire().expect("l'histoire se relit").fin;
        let fin = match coupe {
            true => usize::try_from(lu).expect("petit") + 10,
            false => entier.len(),
        };
        assert!(fin <= entier.len(), "b est le plus long");
        std::fs::write(&autre, &entier[..fin]).expect("b");
        std::fs::write(&chemin, &entier[..fin]).expect("a remplacé");
        let o = app.lire_l_histoire().expect("l'histoire se relit");
        assert_eq!(*o, relue(&autre), "celle du fichier d'aujourd'hui");
    }
}
