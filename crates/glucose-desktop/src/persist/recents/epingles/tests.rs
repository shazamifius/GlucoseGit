//! Ce que garantissent les épingles : l'ordre, ce qu'elles suivent, et la liste d'à côté intacte.

use super::*;
use crate::epreuve::Dossier;
use crate::persist::atomic::renommer_sans_ecraser;
use std::time::UNIX_EPOCH;

/// Les épingles de ce dossier ; aucun fil : les vignettes ne se font pas.
fn dans(d: &Path) -> Recents {
    let mut r = Recents::default();
    r.habiter(d);
    r
}

fn poser(d: &Path, nom: &str) -> PathBuf {
    let chemin = d.join(nom);
    std::fs::write(&chemin, b"glucose").expect("un document");
    chemin
}

/// La ligne d'un document, là où il est.
fn ligne(chemin: &Path) -> Document {
    Document {
        chemin: chemin.to_path_buf(),
        sorte: Sorte::Recent,
        touche: Some(UNIX_EPOCH),
        epingle: false,
        pas_envoye: None,
    }
}

fn noms(documents: &[Document]) -> Vec<(String, Sorte, bool)> {
    let nom = |d: &Document| crate::persist::documents::nom_de(&d.chemin);
    (documents.iter())
        .map(|d| (nom(d), d.sorte, d.epingle))
        .collect()
}

/// **Les épinglés en tête, dans l'ordre des récents** — non dans celui des étoiles ; un épinglé
/// disparu reste montré, introuvable. Une étoile allumée depuis l'ouverture ne déplace rien.
#[test]
fn recents_3_les_epingles_en_tete_dans_l_ordre_des_recents() {
    let d = Dossier::nouveau("epingles");
    let r = dans(&d);
    let [a, b, c] = ["a", "b", "c"].map(|n| poser(&d, &format!("{n}.glucose")));
    let parti = poser(&d, "parti.glucose");
    for p in [&parti, &c, &b] {
        assert!(r.basculer(p).expect("écrite"), "épinglé");
    }
    std::fs::remove_file(&parti).expect("effacé");
    let liste = || [&a, &b, &c].map(|p| ligne(p)).to_vec();
    let gardes = r.epingles(&liste());
    let tete: HashSet<PathBuf> = gardes.iter().map(|e| e.chemin.clone()).collect();
    let vue = noms(&en_tete(liste(), &gardes, &tete));
    let attendue = [
        ("b".to_string(), Sorte::Recent, true),
        ("c".to_string(), Sorte::Recent, true),
        ("parti".to_string(), Sorte::Introuvable, true),
        ("a".to_string(), Sorte::Recent, false),
    ];
    assert_eq!(vue, attendue);

    assert!(!r.basculer(&b).expect("écrite"), "détaché");
    assert!(r.basculer(&a).expect("écrite"), "épinglé");
    let vue = noms(&en_tete(liste(), &r.epingles(&liste()), &tete));
    let places: Vec<(&str, bool)> = vue.iter().map(|(n, _, e)| (n.as_str(), *e)).collect();
    assert_eq!(
        places,
        [("b", false), ("c", true), ("parti", true), ("a", true)],
        "les étoiles changent, les lignes restent"
    );
}

/// **L'épingle suit son document** : renommé par Glucose, qui le lui dit ; renommé dehors, par son
/// numéro. Oublié, il n'en reste rien.
#[test]
fn recents_3_l_epingle_suit_un_document_renomme() {
    let d = Dossier::nouveau("epingles-suivre");
    let r = dans(&d);
    let chemins = |r: &Recents, liste: &[Document]| -> Vec<PathBuf> {
        r.epingles(liste).into_iter().map(|e| e.chemin).collect()
    };
    let a = poser(&d, "a.glucose");
    r.basculer(&a).expect("écrite");
    let b = d.join("b.glucose");
    renommer_sans_ecraser(&a, &b).expect("renommé");
    r.suivre(&a, &b);
    assert_eq!(chemins(&r, &[]), std::slice::from_ref(&b));

    // Renommé hors de Glucose : la liste le montre sous son nouveau nom, à côté d'un autre.
    let (autre, c) = (poser(&d, "autre.glucose"), d.join("c.glucose"));
    renommer_sans_ecraser(&b, &c).expect("renommé dehors");
    assert_eq!(
        chemins(&r, &[ligne(&autre), ligne(&c)]),
        std::slice::from_ref(&c)
    );
    assert_eq!(
        chemins(&r, &[]),
        std::slice::from_ref(&c),
        "et les épingles s'en souviennent"
    );

    r.oublier(&c);
    assert!(chemins(&r, &[ligne(&c)]).is_empty());
}

/// Une liste d'épingles qui ne se lit pas ne se récrit pas : elle perdrait les autres.
#[test]
fn recents_3_des_epingles_illisibles_ne_s_effacent_pas() {
    let d = Dossier::nouveau("epingles-illisibles");
    let r = dans(&d);
    let fichier = d.join(crate::chemins::EPINGLES);
    std::fs::write(&fichier, b"/a\xff\xfe.glucose\n").expect("pas de l'UTF-8");
    let a = poser(&d, "a.glucose");
    assert!(r.basculer(&a).is_err());
    assert_eq!(
        std::fs::read(&fichier).expect("lu"),
        b"/a\xff\xfe.glucose\n"
    );
}
