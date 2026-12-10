use super::{bouts, cosinus, lettres, Idf, TABLE};

#[test]
fn lettres_1_la_table_embarquee_se_lit() {
    let idf = Idf::embarque().expect("donnees/lettres-idf.bin se lit");
    assert!(idf.textes >= 500 && idf.table.len() > 50_000);
    // Elle se relit à l'identique.
    assert_eq!(
        Idf::lire(&idf.en_octets()).map(|i| i.table.len()),
        Some(idf.table.len())
    );
    // Un bout courant du français pèse moins qu'un bout que le corpus n'a jamais vu.
    let courant = bouts(" de ")[0];
    assert!(idf.poids(courant) < idf.poids(bouts("qzxq")[0]) - 1.0);
    // Tronquée ou mal rangée, elle ne se lit pas.
    assert!(Idf::lire(&TABLE[..TABLE.len() - 1]).is_none());
    let mut melee = idf.en_octets();
    melee[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(Idf::lire(&melee).is_none());
}

#[test]
fn lettres_1_les_bouts_de_trois_a_cinq_lettres() {
    // « chat » : « ␣chat␣ », 6 lettres → 4 + 3 + 2 bouts.
    assert_eq!(bouts("Chat").len(), 9);
    // La casse et les blancs ne comptent pas.
    assert_eq!(bouts("Les  Chats\n"), bouts("les chats"));
    // Les lettres accentuées sont des lettres (pas des octets) : « été » a 5 lettres avec ses bords.
    assert_eq!(bouts("été").len(), 3 + 2 + 1);
    assert!(bouts("").is_empty());
    assert_eq!(bouts("a").len(), 1);
}

#[test]
fn lettres_1_une_faute_garde_une_parente_et_un_mot_commun_pese_peu() {
    let idf = Idf::embarque().expect("la table se lit");
    let v = |t: &str| lettres(t, idf);
    assert!((cosinus(&v("les membranes"), &v("les membranes")) - 1.0).abs() < 1e-5);
    assert!(cosinus(&v("les membranes"), &v("les membrane")) > 0.5);
    assert_eq!(cosinus(&v("membrane"), &v("xyz")), 0.0);
    // Deux textes qui ne partagent que « de la » se ressemblent moins par l'IDF fixe que sans IDF.
    let sans = Idf::de(&[]);
    let (a, b) = ("de la tarte", "de la pluie");
    assert!(cosinus(&v(a), &v(b)) < cosinus(&lettres(a, &sans), &lettres(b, &sans)) - 0.05);
}

#[test]
fn lettres_1_les_comptes_sont_adoucis_et_le_melange_est_la_moyenne() {
    // « ␣ab␣ab␣ » : « ␣ab », « ab␣ », « ␣ab␣ » deux fois, le reste une fois ; sans IDF, le poids
    // d'un bout répété est 1 + ln 2 fois celui d'un bout seul.
    let sans = Idf::de(&[]);
    let v = lettres("ab ab", &sans);
    let (bas, haut) = v
        .iter()
        .fold((f32::MAX, 0f32), |(b, h), &(_, x)| (b.min(x), h.max(x)));
    assert!(
        (haut / bas - (1.0 + 2f32.ln())).abs() < 1e-5,
        "{}",
        haut / bas
    );
    // Le mélange : la moyenne du cosinus des sens (ici 1) et de celui des lettres (ici 0).
    let idf = Idf::embarque().expect("la table se lit");
    let sens = vec![vec![1.0, 0.0], vec![1.0, 0.0]];
    let l = vec![lettres("membrane", idf), lettres("xyz", idf)];
    assert!((super::ressemblances(&sens, &l).de_paire(0, 1) - 0.5).abs() < 1e-6);
}
