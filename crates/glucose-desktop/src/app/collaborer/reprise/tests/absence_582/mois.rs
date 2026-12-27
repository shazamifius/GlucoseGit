//! **Ce que coûte le retour d'une longue absence**, par la vraie application : les lettres de `mesurer_une_salle`, d'une copie.
//!
//! ```text
//! LETTRES=<lettres.tsv> cargo test --profile essai -p glucose-desktop --lib -- --ignored --nocapture mesure_582_un_mois
//! ```

use super::*;
use glucose_core::salle::morceaux::Reassemblage;
use glucose_core::store::journal::fusion_projet::rebatir_avec;
use std::io::BufRead;
use std::time::Instant;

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

#[test]
#[ignore = "une mesure, sur les lettres d'une copie"]
fn mesure_582_un_mois() {
    let (base, gestes) = les_lettres(&std::env::var("LETTRES").expect("LETTRES=<lettres.tsv>"));
    for part in [0.0, 0.5, 0.9, 0.99] {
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
        let t = Instant::now();
        la_salle_donne(&mut app, salle, gestes.clone());
        let retour = t.elapsed();
        let t = Instant::now();
        image_suivante(&mut app);
        let image = t.elapsed();
        let t = Instant::now();
        app.attendre_la_borne();
        let disque = t.elapsed();
        let s = souvenir(&d, &chemin).unwrap();
        let ecrits: usize = s.absences.iter().map(|a| a.combien).sum();
        let gagne = std::fs::metadata(&chemin).unwrap().len() - avant;
        println!(
            "{} lettres manquées : {ecrits} gestes écrits ; le retour {retour:.1?}, l'image d'après {image:.1?}, le disque \
             {disque:.1?} ; le fichier gagne {:.1} Mo",
            gestes.len() as u64 + 1 - connus,
            gagne as f64 / 1e6
        );
    }
}
