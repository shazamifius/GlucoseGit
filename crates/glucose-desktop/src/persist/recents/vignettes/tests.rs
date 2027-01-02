//! Ce que garantissent les vignettes : quand elles se refont, ce qu'elles suivent, ce qu'elles taisent.

use super::*;
use crate::epreuve::Dossier;
use glucose_core::curtain_model::CurtainOwner;
use glucose_core::persist;
use glucose_core::store::Store;
use glucose_core::types::{Annotation, AssetStore, BoardImage, Project};
use std::time::Duration;

/// Le côté d'une case, au bureau.
const CASE: u32 = 36;

/// Un document de tant de nœuds ; un sur dix montre une photo si on en donne une.
fn document(chemin: &Path, noeuds: usize, photo: Option<&[u8]>) {
    let mut projet = Project::new("essai");
    let mut objets = AssetStore::new();
    for i in 0..noeuds {
        let (x, y) = ((i % 50) as f64 * 320.0, (i / 50) as f64 * 240.0);
        match photo.filter(|_| i % 10 == 0) {
            Some(octets) => {
                let mut image = BoardImage::new(format!("i{i}"), x, y, 300.0, 200.0);
                let cle = format!("{i}.png");
                objets.insert(cle.clone(), octets.to_vec());
                image.src = Some(cle);
                projet.boards[0].images.push(image);
            }
            None => projet.boards[0].annotations.push(Annotation::text(
                format!("a{i}"),
                x,
                y,
                "une note, quelques mots",
            )),
        }
    }
    std::fs::write(chemin, persist::encode(&projet, &objets, 0)).expect("un document");
}

/// Les vignettes de ce dossier, leur fil lancé.
fn lancees(d: &Path) -> Vignettes {
    let mut v = Vignettes::default();
    v.habiter(d.join("vignettes"));
    relancer(&mut v);
    v
}

fn relancer(v: &mut Vignettes) {
    v.brancher(Arc::new(|| {}));
}

fn rangee(v: &Vignettes, document: &Path) -> PathBuf {
    v.dossier.join(nom(document))
}

/// Écrit cette date sur ce fichier : deux écritures d'affilée pourraient porter la même.
fn dater(fichier: &Path, date: SystemTime) {
    let ouvert = std::fs::File::options().write(true).open(fichier);
    (ouvert.expect("ouvert").set_modified(date)).expect("daté");
}

fn vieillir(fichier: &Path) {
    dater(fichier, SystemTime::now() - Duration::from_secs(3600));
}

/// **Quitter un document range sa vignette**, 256 pixels au plus, dans le dossier de Glucose et nulle
/// part ailleurs, lisible de son seul utilisateur. Un document qui n'a pas changé ne se redessine pas ;
/// changé, si.
#[test]
fn recents_3_quitter_un_document_range_sa_vignette_une_fois() {
    let d = Dossier::nouveau("vignettes");
    let doc = d.join("ici").join("Carnet.glucose");
    std::fs::create_dir_all(d.join("ici")).expect("le dossier");
    document(&doc, 6, None);
    vieillir(&doc);
    let mut v = lancees(&d);
    v.quitter(Some(&doc));
    v.quitter(None);
    v.finir();

    let fichier = rangee(&v, &doc);
    let png = std::fs::read(&fichier).expect("la vignette est rangée");
    let image = image::load_from_memory(&png).expect("un PNG");
    let cote = image.width().max(image.height());
    assert!((COTE / 2..=COTE).contains(&cote), "{cote} pixels");
    let voisins = std::fs::read_dir(d.join("ici")).expect("lu").count();
    assert_eq!(voisins, 1, "rien à côté du document");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let droits = std::fs::metadata(&fichier).expect("là").permissions();
        assert_eq!(droits.mode() & 0o077, 0, "à son utilisateur seul");
    }

    let date = date_de(&doc).expect("une date");
    let datee = date_de(&fichier).expect("une date");
    assert_eq!(en_ms(datee), en_ms(date), "elle porte celle du document");

    // Un témoin à sa place, de la même date : s'il reste, rien ne s'est redessiné.
    std::fs::write(&fichier, b"temoin").expect("le témoin");
    dater(&fichier, date);
    relancer(&mut v);
    v.quitter(Some(&doc));
    v.finir();
    assert_eq!(std::fs::read(&fichier).expect("lu"), b"temoin");

    vieillir(&doc);
    relancer(&mut v);
    v.quitter(Some(&doc));
    v.finir();
    let refaite = std::fs::read(&fichier).expect("lue");
    assert_eq!(refaite, png, "changé, il se refait");
}

/// **Une ligne qui se montre reçoit sa vignette**, réduite à sa case ; absente, elle se fait. Celle du
/// document ouvert, qui change à chaque geste, ne se refait pas tant qu'il en a une.
#[test]
fn recents_3_une_ligne_montree_recoit_sa_vignette_a_sa_taille() {
    let d = Dossier::nouveau("vignettes-montrer");
    let (doc, parti) = (d.join("Carnet.glucose"), d.join("Parti.glucose"));
    document(&doc, 6, None);
    let mut v = lancees(&d);
    assert_eq!(v.version(), 0);
    v.montrer(vec![doc.clone(), parti.clone()], None, CASE);
    v.finir();
    let (l, h) = v.de(&doc).expect("prête").taille();
    assert_eq!(l.max(h), CASE);
    assert!(v.version() > 0, "la palette le sait");
    assert_eq!(v.de(&parti), None, "un introuvable n'en a pas");

    let faite = date_de(&rangee(&v, &doc));
    vieillir(&doc);
    relancer(&mut v);
    v.montrer(vec![doc.clone()], Some(doc.clone()), CASE);
    v.finir();
    assert_eq!(date_de(&rangee(&v, &doc)), faite, "ouvert : il attend");
    relancer(&mut v);
    v.montrer(vec![doc.clone()], None, CASE);
    v.finir();
    assert_ne!(date_de(&rangee(&v, &doc)), faite, "fermé : il se rattrape");
}

/// **Elle suit un document renommé et s'efface avec lui** ; celles que la liste ne porte plus s'en
/// vont, celle d'un introuvable aussi : supprimé hors de Glucose, son image ne lui survit pas.
#[test]
fn recents_3_la_vignette_suit_s_efface_et_ne_s_entasse_pas() {
    let d = Dossier::nouveau("vignettes-suivre");
    let noms = ["a", "b", "c"].map(|n| d.join(format!("{n}.glucose")));
    let [a, b, c] = &noms;
    let mut v = lancees(&d);
    for p in &noms {
        document(p, 3, None);
        v.quitter(Some(p));
    }
    v.finir();
    let neuf = d.join("neuf.glucose");
    let image = std::fs::read(rangee(&v, a)).expect("celle de a");

    relancer(&mut v);
    v.suivre(a, &neuf);
    v.oublier(b);
    v.finir();
    assert!(!rangee(&v, a).exists(), "l'ancien nom n'en a plus");
    assert_eq!(std::fs::read(rangee(&v, &neuf)).expect("suivie"), image);
    assert!(!rangee(&v, b).exists(), "supprimé : effacée");
    assert!(rangee(&v, c).exists());

    let dans_la_liste = |chemin: &Path, sorte| Document {
        chemin: chemin.to_path_buf(),
        sorte,
        touche: None,
        epingle: false,
        pas_envoye: None,
    };
    relancer(&mut v);
    v.ranger(&[
        dans_la_liste(&neuf, Sorte::Recent),
        dans_la_liste(c, Sorte::Introuvable),
    ]);
    v.finir();
    let restent = std::fs::read_dir(&v.dossier).expect("lu").count();
    assert_eq!(restent, 1, "une seule reste");
    assert!(rangee(&v, &neuf).exists(), "celle du document connu");
}

/// **Un document vidé perd sa vignette** : elle montrerait ce qu'on en a retiré.
#[test]
fn recents_3_un_document_vide_perd_sa_vignette() {
    let d = Dossier::nouveau("vignettes-vide");
    let doc = d.join("Carnet.glucose");
    document(&doc, 6, None);
    let mut v = lancees(&d);
    v.montrer(vec![doc.clone()], None, CASE);
    v.finir();
    assert!(v.de(&doc).is_some());
    document(&doc, 0, None);
    vieillir(&doc);
    relancer(&mut v);
    v.quitter(Some(&doc));
    v.finir();
    assert!(!rangee(&v, &doc).exists() && v.de(&doc).is_none());
}

/// **Un document sans image ne se relit pas à chaque lettre tapée** : le même état ne s'essaie qu'une
/// fois.
#[test]
fn recents_3_un_document_sans_image_ne_se_relit_pas() {
    let d = Dossier::nouveau("vignettes-sans-image");
    let doc = d.join("Vide.glucose");
    document(&doc, 0, None);
    let mut v = lancees(&d);
    v.montrer(vec![doc.clone()], None, CASE);
    let debut = Instant::now();
    while v.version() == 0 {
        assert!(debut.elapsed().as_secs() < 120, "jamais essayé");
        std::thread::sleep(Duration::from_millis(1));
    }
    v.montrer(vec![doc], None, CASE);
    v.finir();
    assert_eq!(v.version(), 1);
}

/// **Un rideau personnel ne se montre jamais**, même regardé en dernier : la vignette est celle du
/// premier onglet, tout en largeur, et non celle du rideau, tout en hauteur.
#[test]
fn recents_3_un_rideau_personnel_ne_s_y_voit_pas() {
    let d = Dossier::nouveau("vignettes-rideau");
    let mut store = Store::new("P");
    let tableau = store.project.active_board_id.clone();
    store.add_annotation(&tableau, Annotation::membrane("m", 0.0, 0.0, 4000.0, 300.0));
    let moi = CurtainOwner {
        id: "moi".into(),
        name: "Moi".into(),
        color: "#ff0d4b".into(),
    };
    let rideau = store.creer_un_rideau("m", moi, 7).expect("la membrane");
    let secret = Annotation::membrane("secret", 0.0, 0.0, 300.0, 4000.0);
    store.add_annotation(&rideau, secret);
    store
        .try_set_active_board_id(rideau)
        .expect("le rideau s'ouvre");
    let doc = d.join("Rideau.glucose");
    let octets = persist::encode(&store.project, &AssetStore::new(), 0);
    std::fs::write(&doc, octets).expect("un document");

    let mut v = lancees(&d);
    v.montrer(vec![doc.clone()], None, CASE);
    v.finir();
    let (l, h) = v.de(&doc).expect("une vignette").taille();
    assert!(l > h, "le rideau s'y voit : {l} × {h}");
}

/// Une vignette abîmée s'efface, et se refait à la ligne suivante qui se montre.
#[test]
fn recents_3_une_vignette_abimee_se_refait() {
    let d = Dossier::nouveau("vignettes-abimee");
    let doc = d.join("Carnet.glucose");
    document(&doc, 6, None);
    let mut v = lancees(&d);
    let fichier = rangee(&v, &doc);
    std::fs::create_dir_all(&v.dossier).expect("le dossier");
    std::fs::write(&fichier, b"pas une image").expect("abîmée");
    dater(&fichier, date_de(&doc).expect("une date"));
    v.montrer(vec![doc.clone()], None, CASE);
    v.finir();
    assert!(v.de(&doc).is_some(), "sa date la disait à jour");
}

/// **Ce que coûte une vignette** : au fil qui dessine — un envoi —, et en tout, sur le sien.
///
/// `cargo test --profile essai -p glucose-desktop --lib recents_3_mesure -- --ignored --nocapture`
#[test]
#[ignore = "mesure un temps : sensible à la charge de la machine"]
fn recents_3_mesure_du_fil_principal_et_du_total() {
    let bruit: Vec<u8> = (0..1600_u32 * 1200)
        .flat_map(|i| {
            let teintes = [i % 251, i / 1600 % 241, i % 13 * 19, 255];
            teintes.map(|t| t as u8)
        })
        .collect();
    let photo = crate::renderer::atelier::encoder_en_png(&bruit, (1600, 1200)).expect("une photo");
    for noeuds in [100, 3000] {
        for (sorte, photo) in [("textes", None), ("une photo sur dix", Some(&photo[..]))] {
            let d = Dossier::nouveau("vignettes-mesure");
            let doc = d.join("Mesure.glucose");
            document(&doc, noeuds, photo);
            let mut v = lancees(&d);
            let debut = Instant::now();
            v.quitter(Some(&doc));
            let principal = debut.elapsed();
            v.finir();
            let total = debut.elapsed();
            let poids = std::fs::metadata(rangee(&v, &doc)).map_or(0, |m| m.len());

            relancer(&mut v);
            let debut = Instant::now();
            v.montrer(vec![doc.clone()], None, 2 * CASE);
            let envoi = debut.elapsed();
            v.finir();
            println!(
                "{noeuds} nœuds, {sorte} : fil principal {principal:?}, en tout {total:?}, \
                 {poids} octets ; la montrer : fil principal {envoi:?}, en tout {:?}",
                debut.elapsed()
            );
        }
    }
}
