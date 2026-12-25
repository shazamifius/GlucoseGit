//! **Le nom d'une photo reste chez soi** (fiche 329) : sa clé, que chaque geste porte, ne le dit pas ; le fichier le garde à
//! côté, après une réouverture, un allègement, un ajout dans un autre document.

use super::alleger_331_tests::attendre;
use super::tests::{application, dossier, image_suivante, png, rouvrir};
use crate::app::GlucoseApp;

const NOM: &str = "plan-facade-v3.png";

/// La clé de la première photo du document, et le nom que Glucose lui donne.
fn photo(app: &GlucoseApp) -> (String, Option<String>) {
    let img = (app.store.project.toutes_les_images().next()).expect("une photo");
    let noms = app.disque.objets.noms();
    let cle = img.src.clone().expect("sa clé");
    (cle, noms.de(img).map(str::to_string))
}

fn dit(octets: &[u8]) -> usize {
    let nom = b"plan-facade";
    octets.windows(nom.len()).filter(|f| f == nom).count()
}

#[test]
fn nom_329_le_nom_reste_dans_le_fichier_et_ne_part_dans_aucun_geste() {
    let d = dossier("nom-329");
    let chemin = d.join("a.glucose");
    let mut app = application(&d);
    app.save_to(chemin.clone());
    app.importer_des_fichiers(&[png(&d, NOM, 90)]);
    image_suivante(&mut app);
    let (cle, nom) = photo(&app);
    assert!(
        cle.ends_with("/image.png") && dit(cle.as_bytes()) == 0,
        "{cle}"
    );
    assert_eq!(nom.as_deref(), Some(NOM));
    // Le document et ses gestes : ce que la salle d'un canevas partagé reçoit.
    let document = glucose_core::persist::encode_document(&app.store.project);
    assert_eq!(dit(&document), 0);
    assert!(app.fermer_le_document());
    let ecrit = std::fs::read(&chemin).expect("le fichier");
    assert_eq!(dit(&ecrit), 1, "une entrée, et rien d'autre ne le dit");

    let mut app = rouvrir(&d, &chemin);
    assert_eq!(photo(&app), (cle.clone(), Some(NOM.into())), "rouvert");
    app.alleger_le_fichier();
    attendre(&mut app);
    assert!(app.fermer_le_document());
    let app = rouvrir(&d, &chemin);
    assert_eq!(photo(&app), (cle, Some(NOM.into())), "allégé");

    // Ajouté à un autre, qui l'écrit à son tour.
    let autre = d.join("b.glucose");
    let mut app = application(&d);
    app.save_to(autre.clone());
    app.ajouter_un_document(&chemin);
    image_suivante(&mut app);
    assert_eq!(photo(&app).1.as_deref(), Some(NOM), "ajouté");
    assert!(app.fermer_le_document());
    assert_eq!(photo(&rouvrir(&d, &autre)).1.as_deref(), Some(NOM));
}

/// **Un autre document ne garde pas les noms du précédent.**
#[test]
fn nom_329_un_document_quitte_emporte_ses_noms() {
    let d = dossier("nom-329-quitte");
    let mut app = application(&d);
    app.save_to(d.join("a.glucose"));
    app.importer_des_fichiers(&[png(&d, NOM, 90)]);
    image_suivante(&mut app);
    let (cle, _) = photo(&app);
    app.quitter_le_document();
    assert_eq!(app.disque.objets.noms().retenu(&cle), None);
}
