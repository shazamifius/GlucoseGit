//! 🐞 221 — un fichier d'un autre encodage garde ses signes en entrant, et dit vrai en ressortant.

use super::*;

/// Lu puis récrit : le texte, la remarque, les octets qui sortent.
fn tour(nom: &str, octets: &[u8]) -> (String, Option<Remarque>, Vec<u8>) {
    let (texte, remarque) = lire(nom, octets, false);
    let sortie = ecrire(nom, &texte).into_owned();
    (texte, remarque, sortie)
}

#[test]
fn bug_221_un_vieux_script_garde_ses_accents() {
    let (texte, remarque, sortie) = tour("a.mel", b"// \xe9t\xe9 \x80 \x9c \x81");
    assert_eq!(texte, "// été € œ \u{81}");
    assert_eq!(remarque, Some(Remarque::Converti("Windows-1252")));
    assert_eq!(sortie, texte.as_bytes(), "il ressort en UTF-8");
    // Un accent tout à la fin ressemble à un signe UTF-8 commencé.
    assert_eq!(tour("a.txt", b"caf\xe9").0, "café");
}

#[test]
fn bug_221_l_utf_16_se_reconnait_a_sa_marque() {
    for gros in [false, true] {
        let unites = "\u{feff}é😀\r\n".encode_utf16();
        let octets: Vec<u8> = unites
            .flat_map(|u| {
                if gros {
                    u.to_be_bytes()
                } else {
                    u.to_le_bytes()
                }
            })
            .collect();
        let (texte, remarque, _) = tour("a.txt", &octets);
        assert_eq!(texte, "é😀\r\n");
        assert_eq!(remarque, Some(Remarque::Converti("UTF-16")));
    }
}

/// Tout octet, dans chaque encodage déclaré, ressort tel qu'il est entré — même quand Glucose ne sait pas l'afficher.
#[test]
fn bug_221_un_encodage_declare_ressort_au_bit_pres() {
    let tous: Vec<u8> = (0..=255).collect();
    for (nom, tete, inconnu) in [
        ("a.py", "# -*- coding: latin-1 -*-\n", None),
        (
            "a.py",
            "#!/usr/bin/python\r\n# vim: set fileencoding=cp1252 :\r\n",
            None,
        ),
        ("a.rb", "# coding: iso-8859-1\n", None),
        ("a.py", "# coding: shift_jis\n", Some("shift_jis")),
        (
            "a.xml",
            "<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?>\n",
            None,
        ),
        ("a.html", "<html><META CHARSET='windows-1252'>\n", None),
    ] {
        let octets = [tete.as_bytes(), &tous].concat();
        let (texte, remarque, sortie) = tour(nom, &octets);
        assert_eq!(sortie, octets, "{tete}");
        assert!(texte.contains('é'), "{tete}");
        assert_eq!(remarque, inconnu.map(|n: &str| Remarque::Inconnu(n.into())));
    }
}

/// Un signe neuf que l'encodage déclaré n'a pas : le fichier passe en UTF-8, et le dit.
#[test]
fn bug_221_la_declaration_ne_ment_jamais() {
    let ecrit = |t: &str| String::from_utf8(ecrire("a.py", t).into_owned()).expect("de l'UTF-8");
    assert_eq!(ecrit("# coding: latin-1\n'œ'"), "# coding: utf-8\n'œ'");
    assert_eq!(ecrit("# coding: cp1252\n'→'"), "# coding: utf-8\n'→'");
    // U+0080 n'est pas « € » : son octet, en Windows-1252, l'est.
    assert_eq!(
        ecrit("# coding: cp1252\n'\u{80}'"),
        "# coding: utf-8\n'\u{80}'"
    );
    assert_eq!(
        &*ecrire("a.py", "# coding: cp1252\n'œ'"),
        b"# coding: cp1252\n'\x9c'"
    );
    let large = "<?xml version='1.0' encoding='UTF-16'?><a/>";
    let sorti = ecrire("a.xml", large).into_owned();
    assert_eq!(sorti, large.replace("UTF-16", "utf-8").as_bytes());
}

/// Ce qui est de l'UTF-8 ne change pas : la marque du début l'emporte sur une déclaration, comme pour Python.
#[test]
fn bug_221_l_utf_8_reste_l_utf_8() {
    for (nom, texte) in [
        ("a.py", "# coding: utf-8\n'été'"),
        ("a.py", "\u{feff}# coding: latin-1\n'été'"),
        ("a.py", "x = 'coding: latin-1'\n'été'"),
        ("a.py", "\n\n# coding: latin-1\n'été'"),
        ("a.txt", "# coding: latin-1\nété"),
        ("a.html", "\u{feff}<meta charset=latin-1>été"),
    ] {
        let attendu = (texte.to_string(), None, texte.as_bytes().to_vec());
        assert_eq!(tour(nom, texte.as_bytes()), attendu);
    }
}

/// Coupé au milieu d'un signe, un fichier UTF-8 reste de l'UTF-8.
#[test]
fn bug_221_la_coupe_ne_change_pas_l_encodage() {
    let octets = "aé".as_bytes();
    assert_eq!(lire("a.txt", &octets[..2], true), ("a".into(), None));
}
