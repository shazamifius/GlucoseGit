//! Un tableau entier en une livraison, sans réseau : la recherche est celle que l'épreuve fournit.

use super::*;

fn epingles(n: usize) -> Epingles {
    let epingle = |i| Epingle {
        image: format!("https://i.pinimg.com/236x/aa/{i}.jpg"),
        page: Some(format!("https://www.pinterest.com/pin/{i}/")),
    };
    Epingles {
        titre: Some("Salon".into()),
        epingles: (0..n).map(epingle).collect(),
    }
}

fn recu(epingle: &Epingle) -> Option<Recu> {
    Recu::nouveau(&sources::nom_pour(&epingle.image), vec![1])
}

#[test]
fn ensemble_les_images_gardent_l_ordre_du_tableau_et_leur_page() {
    let moisson = rassembler(epingles(9), |e| {
        // La première répond en dernier.
        if e.image.ends_with("/0.jpg") {
            std::thread::sleep(std::time::Duration::from_millis(60));
        }
        recu(e)
    })
    .expect("une moisson");
    let pages: Vec<_> = moisson.recus.iter().map(|r| r.page.clone()).collect();
    let attendues: Vec<_> = epingles(9).epingles.into_iter().map(|e| e.page).collect();
    assert_eq!(pages, attendues);
    assert_eq!(moisson.ensemble.as_deref(), Some("Salon"));
    assert_eq!(moisson.illisibles, 0);
}

#[test]
fn ensemble_une_image_qui_manque_se_compte_et_les_autres_viennent() {
    let moisson = rassembler(epingles(3), |e| {
        (!e.image.ends_with("/1.jpg")).then(|| recu(e)).flatten()
    })
    .expect("une moisson");
    assert_eq!((moisson.recus.len(), moisson.illisibles), (2, 1));
}

#[test]
fn ensemble_aucune_image_rend_la_main_au_chemin_ordinaire() {
    assert_eq!(rassembler(epingles(3), |_| None), None);
}

#[test]
fn ensemble_jamais_plus_de_quatre_recherches_a_la_fois() {
    let (en_cours, pire) = (AtomicUsize::new(0), AtomicUsize::new(0));
    rassembler(epingles(20), |e| {
        pire.fetch_max(
            en_cours.fetch_add(1, Ordering::SeqCst) + 1,
            Ordering::SeqCst,
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
        en_cours.fetch_sub(1, Ordering::SeqCst);
        recu(e)
    });
    assert!(pire.into_inner() <= A_LA_FOIS);
}
