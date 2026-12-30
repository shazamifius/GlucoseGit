use super::{
    avec_l_image, chercher_la_page, chercher_par_etapes, du_site, image_venue, page_de, vainqueur,
    Arrivee, Candidat, Course, Decision, Issue, Moisson, Recu,
};

/// **Une adresse collée rend sa page : l'aperçu et l'image déclarée** (fiche 202), la page
/// lue une seule fois ; sans image annoncée, la page quand même ; une image directe, elle.
#[test]
fn page_202_une_adresse_rend_sa_page_et_son_image() {
    let html = br#"<meta property="og:title" content="Titre"><meta property="og:image" content="https://cdn.exemple.fr/apercu?id=7">"#;
    let mut demandees = Vec::new();
    let m = page_de("https://exemple.fr/a", html.to_vec(), |file| {
        demandees = file.into_iter().collect();
        Recu::nouveau("apercu", vec![0xFF, 0xD8, 0xFF])
    })
    .unwrap();
    // Sans extension, l'image annoncée s'essaie quand même : la page l'a dite sienne.
    assert_eq!(
        demandees,
        [Candidat::Image("https://cdn.exemple.fr/apercu?id=7".into())]
    );
    assert_eq!(m.recus.len(), 1);
    let page = m.page.unwrap();
    assert_eq!(
        (page.adresse.as_str(), page.titre.as_deref()),
        ("https://exemple.fr/a", Some("Titre"))
    );

    let muette = page_de("https://exemple.fr/b", b"<title>B</title>".to_vec(), |_| {
        panic!("aucune image annoncée : rien ne se cherche")
    })
    .unwrap();
    assert!(muette.recus.is_empty());
    assert_eq!(muette.page.unwrap().titre.as_deref(), Some("B"));

    let jpeg = vec![0xFF, 0xD8, 0xFF, 0xE0];
    let directe = page_de("https://exemple.fr/c.jpg", jpeg, |_| None).unwrap();
    assert_eq!((directe.recus.len(), directe.page), (1, None));
}

fn image(nom: &str) -> Result<Recu, String> {
    Recu::nouveau(nom, vec![1, 2, 3]).ok_or_else(|| "vide".into())
}

fn nom(decision: &Decision) -> String {
    match decision {
        Decision::Attendre => "attendre".into(),
        Decision::Montrer(r) => format!("montrer {}", r.nom),
        Decision::Gagne(i, Arrivee::Nouvelle(r)) => format!("gagne {i} nouvelle {}", r.nom),
        Decision::Gagne(i, Arrivee::Meilleure(r)) => format!("gagne {i} meilleure {}", r.nom),
        Decision::Gagne(i, Arrivee::DejaMontree) => format!("gagne {i} deja montree"),
        Decision::Perdu(i, raison) => format!("perdu {i} {raison}"),
    }
}

/// **La copie se montre tout de suite, et l'original la remplace** (fiche 53 § 9) : la
/// copie reçue arrive la première pendant que l'original se fait attendre — elle se
/// montre ; l'original absent sous `.jpg` échoue, celui en `.png` arrive — il gagne,
/// comme « meilleure ».
#[test]
fn test_la_copie_se_montre_puis_l_original_la_remplace() {
    let mut c = Course::nouvelle(3, true);
    assert_eq!(nom(&c.recevoir(2, image("236x.jpg"))), "montrer 236x.jpg");
    assert_eq!(nom(&c.recevoir(0, Err("403".into()))), "attendre");
    assert_eq!(
        nom(&c.recevoir(1, image("o.png"))),
        "gagne 1 meilleure o.png"
    );
}

/// **Quand la copie montrée était la meilleure, rien ne la remplace** ; et sans droit de
/// montrer, aucune copie ne se montre — le vainqueur arrive d'un tenant.
#[test]
fn test_la_copie_deja_meilleure_reste_et_sans_droit_rien_ne_se_montre() {
    let mut c = Course::nouvelle(2, true);
    assert_eq!(nom(&c.recevoir(1, image("736x.jpg"))), "montrer 736x.jpg");
    assert_eq!(
        nom(&c.recevoir(0, Err("403".into()))),
        "gagne 1 deja montree"
    );

    let mut c = Course::nouvelle(2, false);
    assert_eq!(nom(&c.recevoir(1, image("736x.jpg"))), "attendre");
    assert_eq!(
        nom(&c.recevoir(0, Err("403".into()))),
        "gagne 1 nouvelle 736x.jpg"
    );
}

/// **La meilleure variante gagne dès qu'elle le peut, et jamais avant** : une copie qui
/// répond pendant que l'original n'a rien dit attend ; l'original qui répond gagne sans
/// attendre les autres ; un original absent cède à la suivante.
#[test]
fn test_la_course_rend_la_meilleure_variante_des_qu_elle_le_peut() {
    let ok = || Some(Ok::<(), ()>(()));
    let ko = || Some(Err::<(), ()>(()));
    assert_eq!(vainqueur(&[None, ok(), ok()]), Issue::Attendre);
    assert_eq!(vainqueur(&[ok(), None, None]), Issue::Gagne(0));
    assert_eq!(vainqueur(&[ko(), ko(), ok(), None]), Issue::Gagne(2));
    assert_eq!(vainqueur(&[ko(), None, ok()]), Issue::Attendre);
    assert_eq!(vainqueur(&[ko(), ko()]), Issue::Perdu);
}

/// **Le titre partagé avec une page arrive avec son image** (PARTAGE-3), au même point ; le lien,
/// lui, ne se pose que si elle ne vient pas.
#[test]
fn partage_3_l_image_d_une_page_garde_le_titre_qui_l_annonce() {
    let repli = Moisson {
        liens: vec!["https://v.fr/7".into()],
        origine: Some("https://v.fr/7".into()),
        texte: Some("Le pain".into()),
        ou: Some((3.0, 4.0)),
        ..Moisson::default()
    };
    let m = avec_l_image(&repli, image("pain").expect("une image"));
    assert_eq!(m.recus.len(), 1);
    assert!(m.liens.is_empty());
    assert_eq!(
        (m.texte, m.origine, m.ou),
        (repli.texte, repli.origine, repli.ou)
    );
}

/// **Une adresse ne laisse au journal que son site** (🐞 425) : un mot reconnaissable à chaque place, et aucun ne ressort — ni
/// d'une image venue, ni d'un échec, ni du refus d'une adresse qui porte un mot de passe.
#[test]
fn bug_425_le_journal_ne_garde_que_le_site() {
    let publique = "https://exemple.fr:8443/CHEMIN/IMAGE.png?CLE=VALEUR#DIESE";
    let secrete = "https://NOM:PASSE@exemple.fr/CHEMIN/IMAGE.png?CLE=VALEUR#DIESE";
    let Err(page) = chercher_la_page(&[secrete.into()]) else {
        panic!("une adresse à mot de passe se lit");
    };
    let Err(image) = chercher_par_etapes(&[secrete.into()], None) else {
        panic!("une image se cherche à une adresse à mot de passe");
    };
    let dits = [
        image_venue(publique, 12, 1),
        du_site(publique, "delai depasse"),
        image_venue(secrete, 12, 1),
        page,
        image,
    ];
    for dit in &dits {
        for mot in ["NOM", "PASSE", "CHEMIN", "IMAGE", "CLE", "VALEUR", "DIESE"] {
            assert!(!dit.contains(mot), "« {mot} » dans « {dit} »");
        }
    }
    assert!(dits[0].contains("exemple.fr : image rapatriee en 12 ms"));
    assert_eq!(dits[1], "exemple.fr : delai depasse");
    assert_eq!(dits[3], "adresse refusee", "sans un « : » en tête");
}
