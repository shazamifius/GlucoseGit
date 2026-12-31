use super::{bouts, comptes, cosinus, peser};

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
    // L'empreinte est FNV-1a sur 32 bits (ses vecteurs d'épreuve) : la même sur toute machine.
    assert_eq!(super::empreinte(b"a"), 0xE40C_292C);
    assert_eq!(super::empreinte(b"foobar"), 0xBF9C_F968);
}

#[test]
fn lettres_1_une_faute_garde_une_parente_et_un_bout_de_tout_le_document_pese_peu() {
    let v = peser(&[
        comptes("les membranes"),
        comptes("les membrane"),
        comptes("xyz"),
    ]);
    assert!((cosinus(&v[0], &v[0]) - 1.0).abs() < 1e-5);
    assert!(cosinus(&v[0], &v[1]) > 0.5);
    assert_eq!(cosinus(&v[0], &v[2]), 0.0);
    // Ce que tous les textes répètent (« (le guide, heure lue) ») pèse moins que ce qui distingue :
    // deux textes qui ne partagent que la formule se ressemblent moins quand un troisième la porte.
    let formule = |t: &str| comptes(&format!("(le guide, heure lue) {t}"));
    let deux = peser(&[formule("tarte"), formule("pluie")]);
    let trois = peser(&[formule("tarte"), formule("pluie"), formule("orage")]);
    let (a, b) = (cosinus(&deux[0], &deux[1]), cosinus(&trois[0], &trois[1]));
    assert!(b < a - 0.05, "{a} {b}");
}

#[test]
fn lettres_1_les_comptes_sont_adoucis_et_le_melange_est_la_moyenne() {
    // « ␣ab␣ab␣ » : « ␣ab », « ab␣ », « ␣ab␣ » deux fois, le reste une fois : 1 + ln 2 et 1.
    let c = comptes("ab ab");
    let (bas, haut) = c
        .iter()
        .fold((f32::MAX, 0f32), |(b, h), &(_, x)| (b.min(x), h.max(x)));
    assert_eq!((bas, haut), (1.0, 1.0 + 2f32.ln()));
    // Les lettres brutes d'un texte ne dépendent que de lui.
    assert_eq!(comptes("ab ab"), c);
    // Le mélange : la moyenne du cosinus des sens (ici 1) et de celui des lettres (ici 0).
    let sens = vec![vec![1.0, 0.0], vec![1.0, 0.0]];
    let l = peser(&[comptes("membrane"), comptes("xyz")]);
    assert!((super::ressemblances(&sens, &l).de_paire(0, 1) - 0.5).abs() < 1e-6);
}

/// 🐞 547 — **retrouver qui partage un bout rend les mêmes nombres** que comparer chaque paire, au bit près.
#[test]
fn bug_547_l_index_rend_le_meme_cosinus_au_bit_pres() {
    let mots = [
        "membrane", "lumière", "un", "texte", "nu", "ranger", "la", "grille", "sa", "ces",
    ];
    let texte = |i: usize| -> String {
        let choisis = (0..i % 13).map(|k| mots[(i * 7 + k * k * 3) % mots.len()]);
        choisis.collect::<Vec<_>>().join(" ")
    };
    let v = peser(&(0..60).map(|i| comptes(&texte(i))).collect::<Vec<_>>());
    let sens = vec![vec![0.0f32; 4]; v.len()];
    let r = super::ressemblances(&sens, &v);
    let mut semblables = 0;
    for i in 0..v.len() {
        for j in i + 1..v.len() {
            let attendu = 0.5 * (0.0 + cosinus(&v[i], &v[j]));
            assert_eq!(r.de_paire(i, j).to_bits(), attendu.to_bits(), "{i}, {j}");
            semblables += usize::from(attendu > 0.0);
        }
    }
    assert!(
        semblables > 500,
        "{semblables} paires ont des bouts communs"
    );
}
