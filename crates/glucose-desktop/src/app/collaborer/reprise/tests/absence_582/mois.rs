//! **Ce que coûte le retour d'une longue absence**, par la vraie application : les lettres de `mesurer_une_salle`, d'une copie.
//!
//! ```text
//! LETTRES=<lettres.tsv> cargo test --profile essai -p glucose-desktop --lib -- --ignored --nocapture mesure_582_un_mois
//! ```
//!
//! Sans `LETTRES`, un mois inventé : quatre cents textes, trente-huit mille gestes.

use super::*;
use glucose_core::salle::morceaux::Reassemblage;
use glucose_core::store::journal::fusion_projet::rebatir_avec;
use std::io::BufRead;
use std::time::{Duration, Instant};

fn les_lettres(tsv: &str) -> (Project, Vec<(String, GestePartage)>) {
    let (mut r, mut base, mut gestes) = (Reassemblage::default(), None, Vec::new());
    let lu = std::io::BufReader::new(std::fs::File::open(tsv).expect("les lettres"));
    for ligne in lu.lines().map(|l| l.expect("une ligne")) {
        if ligne.starts_with("base-fin") {
            continue;
        }
        let c: Vec<&str> = ligne.split('\t').collect();
        let Some((_, clair)) = r.recevoir(&[7; 32], "mesure", c[3], c[4]).expect("ouvert") else {
            continue;
        };
        match Lettre::lire(&clair).expect("lue").corps {
            Corps::Base(b) => base = Some(*b),
            Corps::Geste(g) => gestes.push((format!("b0b-{}", gestes.len()), g)),
            _ => {}
        }
    }
    (base.expect("une base"), gestes)
}

/// Un mois inventé : on récrit surtout, on déplace, on pose et on retire un peu.
fn un_mois_invente() -> (Project, Vec<(String, GestePartage)>) {
    let mut bob = Store::new("bob");
    let t = bob.project.active_board_id.clone();
    let texte = |id: &str, x: f64, y: f64| {
        let mut a = Annotation::text(id, x, y, "un texte ordinaire, d'une ligne ou deux");
        if let Annotation::Text { width, height, .. } = &mut a {
            (*width, *height) = (Some(240.0), Some(UNE_LIGNE));
        }
        a
    };
    for k in 0..400 {
        let (x, y) = (f64::from(k % 20) * 300.0, f64::from(k / 20) * 200.0);
        bob.add_annotation(&t, texte(&format!("n{k}"), x, y));
    }
    let base = bob.project.clone();
    assert!(bob.rejoindre("b0b", true, 1));
    let mut gestes = Vec::new();
    for i in 0..38_000u32 {
        let qui = format!("n{}", i.wrapping_mul(7919) % 400);
        match i % 20 {
            0 => bob.add_annotation(&t, texte(&format!("p{i}"), f64::from(i), -900.0)),
            1 => bob.remove_annotations(&t, &[&format!("p{}", i - 1)]),
            2..=6 => {
                bob.select_annotation(qui, false);
                bob.move_selected(&t, 3.0, f64::from(i % 3) - 1.0);
            }
            _ => bob.ecrire_le_texte(&t, &qui, &format!("un texte ordinaire, récrit {i} fois")),
        }
        bob.partager_les_gestes();
        gestes.extend(
            bob.prendre_les_sortants()
                .into_iter()
                .filter_map(|s| match s.envoi {
                    Envoi::Geste(g) => Some((s.id, g)),
                    _ => None,
                }),
        );
    }
    (base, gestes)
}

/// **Ce que l'écran paie**, image par image, de l'annonce au canevas revenu. Rend la durée du retour, ses tours, et les images les
/// plus longues : celle qui reçoit les lettres, celle qui annonce, celles où l'on attend, celle qui pose, et la suivante.
fn revenir_en_comptant(
    app: &mut GlucoseApp,
    salle: (String, Project),
    gestes: Vec<(String, GestePartage)>,
) -> (Duration, usize, String) {
    let chrono = |f: &mut dyn FnMut()| {
        let t = Instant::now();
        f();
        t.elapsed()
    };
    let ecran = (1600, 900);
    let froide = chrono(&mut || app.une_image_sans_fenetre(ecran));
    let dessine = chrono(&mut || app.une_image_sans_fenetre(ecran));
    let (_file, n) = la_salle_envoie(app, salle, gestes);
    let recoit = chrono(&mut || app.suivre_le_canevas_partage());
    let depuis = Instant::now();
    let annonce = chrono(&mut || app.annoncer_le_retour(n));
    let (mut attend, mut pose, mut tours) = (Duration::ZERO, Duration::ZERO, 0);
    while entree(app) == Some(Entree::Revient) {
        attend = attend.max(pose);
        let partage = app.lancement.agents.partage.as_ref();
        tours = (partage.and_then(|cp| cp.retour.as_ref())).map_or(0, |r| r.tours);
        std::thread::sleep(Duration::from_millis(4));
        pose = chrono(&mut || {
            app.suivre_le_canevas_partage();
            app.consigner();
        });
    }
    let retour = depuis.elapsed();
    let suivante = chrono(&mut || {
        app.suivre_le_canevas_partage();
        app.consigner();
    });
    let neuve = chrono(&mut || app.une_image_sans_fenetre(ecran));
    let images = format!(
        "reçoit {recoit:.1?}, annonce {annonce:.1?}, attend {attend:.1?}, pose {pose:.1?}, la suivante {suivante:.1?}, dessinée {neuve:.1?} \
         (avant : {dessine:.1?}, la toute première {froide:.1?})"
    );
    (retour, tours, images)
}

#[test]
#[ignore = "une mesure, sur les lettres d'une copie"]
fn mesure_582_un_mois() {
    let (base, gestes) = match std::env::var("LETTRES") {
        Ok(tsv) => les_lettres(&tsv),
        Err(_) => un_mois_invente(),
    };
    for part in [0.0, 0.99] {
        let connus = (gestes.len() as f64 * part) as u64 + 1;
        let numerotes: Vec<_> = (2..).zip(gestes.iter().map(|g| g.1.clone())).collect();
        let d = dossier("absence-582-mois");
        let (mut app, chemin, _) = document_partage(&d);
        let (ici, _) = rebatir_avec(&base, &numerotes, &|n, _| n <= connus, Lecture::ParChamp);
        app.store.quitter_le_partage();
        app.lancement.agents.partage = None;
        app.disque.ecriture = None;
        app.store.load_project(ici);
        app.save_to(chemin.clone());
        let trace = app.disque.ecriture.as_ref().map(Ecriture::trace);
        assert!(fermer(&mut app));
        drop(app);
        let mut s = souvenir(&d, &chemin).unwrap_or_default();
        (s.code, s.dedans, s.trace) = (Code::neuf([7; 32]).texte_ecrire().unwrap(), true, trace);
        (s.salle, s.retenu, s.lecture) = ("la-base".into(), connus, Lecture::ParChamp);
        (s.vu.n, s.vu.marque) = (connus, "a1b2".into());
        retenir(&d.join(FICHIER), &chemin.display().to_string(), Some(&s)).unwrap();
        let avant = std::fs::metadata(&chemin).unwrap().len();

        let mut app = relancer(&d);
        let salle = ("la-base".to_string(), base.clone());
        let (retour, tours, images) = revenir_en_comptant(&mut app, salle, gestes.clone());
        let t = Instant::now();
        image_suivante(&mut app);
        app.attendre_la_borne();
        let disque = t.elapsed();
        let s = souvenir(&d, &chemin).unwrap();
        let ecrits: usize = s.absences.iter().map(|a| a.combien).sum();
        let gagne = std::fs::metadata(&chemin).unwrap().len() - avant;
        println!(
            "{} lettres manquées : {ecrits} gestes écrits ; un retour de {retour:.1?}, {tours} tour(s) ; à l'écran : {images} ; le \
             disque {disque:.1?} ; le fichier gagne {:.1} Mo",
            gestes.len() as u64 + 1 - connus,
            gagne as f64 / 1e6
        );
    }
}
