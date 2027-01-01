//! 🐞 562 — **Ce qu'on écrit n'attend jamais une image** (fiche 721). Une photo qu'on n'a pas fini de lire est jouée par un
//! tube nommé : le scribe y reste, comme sur une grosse photo, jusqu'à ce qu'on le remplisse.

use super::coller_tests::poser_l_image;
use super::tests::{application, dossier, noter};
use crate::app::GlucoseApp;
use crate::persist::ecriture::Ecriture;
use crate::persist::objets::{Parole, Promesse, Source};
use crate::persist::scribe::chemin_de_saisie;
use glucose_core::persist::histoire;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub(super) fn e(app: &GlucoseApp) -> &Ecriture {
    app.disque.ecriture.as_ref().expect("il s'écrit")
}

pub(super) fn nomme(nom: &str) -> (GlucoseApp, PathBuf, PathBuf) {
    let d = dossier(nom);
    let mut app = application(&d);
    let chemin = d.join("photos.glucose");
    app.save_to(chemin.clone());
    (app, d, chemin)
}

/// Un PNG qui n'est qu'à ce numéro.
pub(super) fn png(numero: u8) -> Vec<u8> {
    let mut octets = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(8, 6, image::Rgb([numero, 1, 2]))
        .write_to(&mut octets, image::ImageFormat::Png)
        .unwrap();
    octets.into_inner()
}

/// Colle une image que l'atelier n'a pas fini d'encoder.
fn coller_a_moitie(app: &mut GlucoseApp, cle: &str) -> Parole {
    let (promesse, parole) = Promesse::nouvelle();
    app.disque.objets.poser(cle, Source::Promise(promesse));
    poser_l_image(app, cle);
    parole
}

fn attendre(quoi: &str, vrai: impl Fn() -> bool) {
    let fin = Instant::now() + Duration::from_secs(20);
    while !vrai() {
        assert!(Instant::now() < fin, "{quoi}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

pub(super) fn relu(chemin: &Path) -> histoire::Ouvert {
    histoire::ouvrir(&mut std::fs::File::open(chemin).unwrap()).unwrap()
}

/// **Une image collée n'arrête ni les gestes ni la frappe** ; ses octets là, elle entre d'elle-même, sans que rien d'autre
/// n'arrive au scribe.
#[test]
fn neuves_562_une_image_promise_laisse_passer_ce_qu_on_ecrit() {
    let (mut app, d, chemin) = nomme("neuves-562-promise");
    let parole = coller_a_moitie(&mut app, "collee:lente");
    noter(&mut app, "apres", "écrit juste après");
    app.start_text_edit("apres".into(), "écrit juste après".into());
    app.apply_text_command(
        crate::interactions::text_edit::keys::Command::Insert(" zorglub".into()),
        false,
    );
    app.consigner();
    let frappe = chemin_de_saisie(&d.join("brouillons"), &chemin);
    attendre("la frappe est sur le disque", || {
        std::fs::read(&frappe).is_ok_and(|o| o.windows(7).any(|m| m == b"zorglub"))
    });
    assert!(!app.disque.objets.est_scellee("collee:lente"));
    let suivante = coller_a_moitie(&mut app, "collee:suivante");
    suivante.tenir(png(2));
    app.consigner();
    attendre("la suivante n'attend pas la lente", || {
        app.disque.objets.est_scellee("collee:suivante")
    });
    assert!(!app.disque.objets.est_scellee("collee:lente"));
    parole.tenir(png(1));
    attendre("elle entre d'elle-même", || {
        app.disque.objets.est_scellee("collee:lente")
    });
    assert_eq!(app.disque.objets.lire("collee:lente"), Some(png(1)));
    assert!(e(&app).synchroniser().is_ok());
    let o = relu(&chemin);
    let lente = o.objets[&o.liens["collee:lente"]].offset;
    let gestes = o.gestes.iter().all(|g| g.tranche.offset < lente);
    assert!(gestes, "chaque geste est devant ses octets");
}

/// **Qui demande que tout soit écrit attend les images d'avant, jamais celles d'après** : des photos qui arrivent sans cesse
/// ne le feraient jamais répondre.
#[test]
fn neuves_562_on_attend_les_images_d_avant_pas_celles_d_apres() {
    let (mut app, _d, _) = nomme("neuves-562-rang");
    let avant = coller_a_moitie(&mut app, "collee:avant");
    app.consigner();
    let demande = e(&app).synchroniser_plus_tard();
    let apres = coller_a_moitie(&mut app, "collee:apres");
    app.consigner();
    assert!(
        demande.recv_timeout(Duration::from_millis(100)).is_err(),
        "celle d'avant n'y est pas"
    );
    avant.tenir(png(1));
    assert_eq!(demande.recv_timeout(Duration::from_secs(20)), Ok(Ok(())));
    assert!(app.disque.objets.est_scellee("collee:avant"));
    assert!(!app.disque.objets.est_scellee("collee:apres"));
    apres.tenir(png(2));
    assert!(e(&app).synchroniser().is_ok());
    assert!(app.disque.objets.est_scellee("collee:apres"));
}

/// **Fermer attend les images promises** : rien de ce qu'on a posé ne se perd en quittant.
#[test]
fn neuves_562_fermer_attend_l_image_promise() {
    let (mut app, _d, chemin) = nomme("neuves-562-fermer");
    let parole = coller_a_moitie(&mut app, "collee:tard");
    app.consigner();
    let atelier = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(50));
        parole.tenir(png(3));
    });
    drop(app.disque.ecriture.take());
    atelier.join().unwrap();
    assert!(relu(&chemin).liens.contains_key("collee:tard"));
}

/// Les scènes qui arrêtent le scribe au milieu d'une photo : Windows n'a pas de tube nommé dans un dossier.
#[cfg(unix)]
mod par_un_tube {
    use super::super::tests::rouvrir;
    use super::*;
    use crate::persist::scribe::abri;
    use crate::persist::scribe::neuves::{chemin_des_dues, encore_dues};

    fn deposer(app: &mut GlucoseApp, fichier: &Path) -> String {
        let cle = app
            .disque
            .objets
            .poser_un_fichier(&fichier.to_string_lossy());
        poser_l_image(app, &cle);
        cle
    }

    /// Un tube nommé à la place d'une photo : la lire attend qu'on le remplisse.
    fn tube(d: &Path) -> PathBuf {
        let t = d.join("tube.png");
        assert!(std::process::Command::new("mkfifo")
            .arg(&t)
            .status()
            .unwrap()
            .success());
        t
    }

    /// **Entre deux photos, ce qu'on écrit passe** — et **Glucose tué là, la photo suivante revient de son fichier**.
    #[test]
    fn neuves_562_entre_deux_photos_et_tue_entre_les_deux() {
        let (mut app, d, chemin) = nomme("neuves-562-tue");
        let tube = tube(&d);
        let photo = d.join("photo.png");
        std::fs::write(&photo, png(5)).unwrap();
        app.disque
            .objets
            .poser("collee:tube", Source::Fichier(tube.clone()));
        let relache = e(&app).retenir();
        e(&app).confier_un_fichier("collee:tube", &tube);
        let cle = deposer(&mut app, &photo);
        noter(&mut app, "pendant", "écrit pendant la photo");
        app.consigner();
        drop(relache);
        let dues = chemin_des_dues(&chemin_de_saisie(&d.join("brouillons"), &chemin));
        attendre("les mots, pendant que la photo se lit", || {
            relu(&chemin).gestes.len() == 2
        });
        let (document, notees) = (
            std::fs::read(&chemin).unwrap(),
            std::fs::read(&dues).expect("la photo est notée avant le geste qui la pose"),
        );
        noter(&mut app, "entre", "arrivé pendant la première photo");
        app.consigner();
        std::fs::write(&tube, png(4)).unwrap();
        assert!(e(&app).synchroniser().is_ok());
        let o = relu(&chemin);
        let ou = |c: &str| o.objets[&o.liens[c]].offset;
        let entre = o.gestes.last().unwrap().tranche.offset;
        assert!(ou("collee:tube") < entre && entre < ou(&cle), "entre deux");
        assert!(!dues.exists(), "tout est entré : plus rien à noter");
        drop(app.disque.ecriture.take());

        // Tel que Glucose tué l'aurait laissé.
        std::fs::remove_file(&tube).unwrap();
        std::fs::write(&chemin, &document).unwrap();
        std::fs::write(&dues, &notees).unwrap();
        assert!(!relu(&chemin).liens.contains_key(&cle), "elle n'y est pas");
        let apres = rouvrir(&d, &chemin);
        assert!(e(&apres).synchroniser().is_ok());
        assert!(apres.disque.objets.est_scellee(&cle), "elle revient");
        assert_eq!(apres.disque.objets.lire(&cle), Some(png(5)));
        assert!(!dues.exists());
        drop(apres);

        // Un autre fichier sous le même nom n'est pas la photo posée.
        std::fs::write(&dues, &notees).unwrap();
        let frappe = chemin_de_saisie(&d.join("brouillons"), &chemin);
        assert_eq!(encore_dues(&frappe), vec![(cle.clone(), photo.clone())]);
        // Un octet abîmé dans son nom : elle ne revient pas sous le nom d'une autre.
        let mut abimees = notees.clone();
        let la = (notees.windows(cle.len())).position(|o| o == cle.as_bytes());
        abimees[la.expect("son nom y est") + cle.len() - 1] ^= 1;
        std::fs::write(&dues, &abimees).unwrap();
        assert_eq!(encore_dues(&frappe), vec![]);
        std::fs::write(&dues, &notees).unwrap();
        std::fs::write(
            &photo,
            b"une tout autre photo, plus longue que celle qu'il avait posee avant",
        )
        .unwrap();
        assert_eq!(encore_dues(&frappe), vec![]);
        // Une fin déchirée s'ignore.
        std::fs::write(&photo, png(5)).unwrap();
        std::fs::write(&dues, &notees[..notees.len() - 3]).unwrap();
        assert_eq!(encore_dues(&frappe), vec![]);
        // Le document fermé ne se renomme pas sans elles ; supprimé, il ne les laisse pas au suivant.
        assert!(abri::quelque_chose_attend(&frappe));
        abri::oublier(&frappe);
        assert!(!dues.exists() && !abri::quelque_chose_attend(&frappe));
    }

    /// **La moitié d'une photo au bout du fichier n'est pas une fin abîmée** : le scribe a répondu, il se met à la photo, et
    /// l'histoire se relit pendant ce temps. Entière ou prolongée, elle s'arrête où il a dit.
    #[test]
    fn neuves_562_l_histoire_se_relit_pendant_qu_une_photo_s_ecrit() {
        use std::io::Write;
        let (mut app, _d, chemin) = nomme("neuves-562-relire");
        app.consigner();
        let mut prolongee = (*app.lire_l_histoire().expect("elle se lit")).clone();
        noter(&mut app, "avant", "écrit avant");
        app.consigner();
        let ecrits = prolongee.gestes.len() + 1;
        let la = app.disque.ecriture.as_mut().unwrap().pret_a_relire();
        let la = la.expect("le scribe a répondu");
        let mut fichier = std::fs::OpenOptions::new()
            .append(true)
            .open(&chemin)
            .unwrap();
        fichier.write_all(&[7; 5000]).unwrap();
        assert!(
            relu(&chemin).fin_ignoree > 0,
            "vu d'ailleurs, une fin déchirée"
        );
        let entiere = histoire::ouvrir(&mut la.ouvrir().unwrap()).unwrap();
        histoire::prolonger(&mut la.ouvrir().unwrap(), &mut prolongee).unwrap();
        for (quoi, o) in [("entière", entiere), ("prolongée", prolongee)] {
            assert_eq!((o.fin_ignoree, o.gestes.len()), (0, ecrits), "{quoi}");
        }
    }

    /// **Tué avant que la photo n'entre, le nœud reste et le dit** : par son nom si on le sait, sinon qu'elle n'est pas là. Une
    /// version d'avant et une autre fenêtre lisent le même document entier.
    #[test]
    fn neuves_562_une_photo_perdue_se_dit() {
        let (mut app, d, chemin) = nomme("neuves-562-perdue");
        let photo = d.join("vacances.png");
        std::fs::write(&photo, png(6)).unwrap();
        // Le scribe reste sur ce tube : aucune des deux photos n'a eu son tour quand on relève le document.
        let tube = tube(&d);
        let relache = e(&app).retenir();
        e(&app).confier_un_fichier("collee:tube", &tube);
        deposer(&mut app, &photo);
        let parole = coller_a_moitie(&mut app, "collee:perdue");
        app.consigner();
        drop(relache);
        attendre("les deux nœuds sont sur le disque", || {
            relu(&chemin).gestes.len() == 2
        });
        let nues = chemin.with_file_name("tue.glucose");
        let octets = std::fs::read(&chemin).unwrap();
        std::fs::write(&tube, png(8)).unwrap();
        parole.tenir(png(7));
        drop(app.disque.ecriture.take());
        // Le document tel que la mort l'a laissé : les deux nœuds, aucune photo.
        std::fs::write(&nues, &octets).unwrap();
        std::fs::remove_file(&photo).unwrap();
        let o = relu(&nues);
        assert_eq!((o.gestes.len(), o.geste_en_echec), (2, None));
        assert!(o.liens.is_empty());

        let mut apres = rouvrir(&d, &nues);
        let images = apres.store.project.boards[0].images.clone();
        assert_eq!(images.len(), 2, "aucun nœud ne disparaît");
        for (img, dit) in images
            .iter()
            .zip(["Introuvable : vacances.png", "Image absente de ce document"])
        {
            let cle = img.src.clone().unwrap();
            apres.renderer.magasin.echoue(cle);
            assert_eq!(apres.renderer.magasin.cadre(img).texte, dit);
        }
    }
}
