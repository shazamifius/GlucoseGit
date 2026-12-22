//! 🐞 221 — un fichier d'un autre encodage garde ses signes en entrant, et dit vrai en ressortant.

use super::*;

/// Lu puis récrit : le texte, la remarque, les octets qui sortent.
fn tour(nom: &str, octets: &[u8]) -> (String, Option<Remarque>, Vec<u8>) {
    let lu = lire(nom, octets, false);
    let sortie = ecrire(nom, &lu.texte, lu.marque).0.into_owned();
    (lu.texte, lu.remarque, sortie)
}

#[test]
fn bug_221_un_vieux_script_garde_ses_accents() {
    let octets = b"// \xe9t\xe9 \x80 \x9c \x81";
    let (texte, remarque, sortie) = tour("a.mel", octets);
    assert_eq!(texte, "// été € œ \u{81}");
    assert_eq!(remarque, None, "il ressort tel quel : rien à dire");
    assert_eq!(sortie, octets);
    // Des notes en Markdown n'ont pas de bloc où le retenir.
    let (_, remarque, sortie) = tour("a.md", b"\xe9t\xe9");
    assert_eq!(remarque, Some(Remarque::Converti("windows-1252")));
    assert_eq!(sortie, "été".as_bytes());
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
        let (texte, remarque, sortie) = tour("a.txt", &octets);
        assert_eq!(texte, "é😀\r\n");
        assert_eq!((remarque, sortie), (None, octets.clone()));
        // Un octet de trop ne se récrirait pas : le dire.
        let (_, remarque, _) = tour("a.txt", &[octets, vec![7]].concat());
        assert!(matches!(remarque, Some(Remarque::Converti(_))));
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
    let ecrit =
        |t: &str| String::from_utf8(ecrire("a.py", t, None).0.into_owned()).expect("de l'UTF-8");
    assert_eq!(ecrit("# coding: latin-1\n'œ'"), "# coding: utf-8\n'œ'");
    assert_eq!(ecrit("# coding: cp1252\n'→'"), "# coding: utf-8\n'→'");
    // U+0080 n'est pas « € » : son octet, en Windows-1252, l'est.
    assert_eq!(
        ecrit("# coding: cp1252\n'\u{80}'"),
        "# coding: utf-8\n'\u{80}'"
    );
    assert_eq!(
        &*ecrire("a.py", "# coding: cp1252\n'œ'", None).0,
        b"# coding: cp1252\n'\x9c'"
    );
    let large = "<?xml version='1.0' encoding='UTF-16'?><a/>";
    let sorti = ecrire("a.xml", large, None).0.into_owned();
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
    assert_eq!(
        lire("a.txt", &octets[..2], true),
        Lu::sans_marque("a".into(), None)
    );
    let coupe = lire("a.mel", b"\xe9t\xe9", true);
    assert_eq!(coupe, Lu::sans_marque("été".into(), None), "ne ressort pas");
}

/// **La carte retient l'encodage sur la ligne qui ouvre son bloc** : le script ressort au bit près, chacun des 256 octets
/// compris, et ce qu'on y ajoute sort dans le même encodage — sauf un signe qu'il n'a pas, et cela se dit.
#[test]
fn bug_221_la_carte_retient_l_encodage() {
    use crate::file_kind::{as_markdown_in, code_range, sortir};
    let octets: Vec<u8> = (0..=255).collect();
    let lu = lire("a.mel", &octets, false);
    let carte = as_markdown_in("a.mel", &lu.texte, lu.marque, false);
    assert!(carte.starts_with("### a.mel\n\n```mel windows-1252\n"));
    assert_eq!(&carte[code_range(&carte).expect("un script")], lu.texte);
    let sorti = sortir(&carte).expect("un fichier");
    assert_eq!((&*sorti.octets, sorti.quitte), (&octets[..], None));

    let ecrite = |ajout: &str| as_markdown_in("a.mel", ajout, Some(Marque::Windows1252), false);
    let (accent, fleche) = (ecrite("é"), ecrite("é→"));
    let (accent, fleche) = (sortir(&accent).unwrap(), sortir(&fleche).unwrap());
    assert_eq!((&*accent.octets, accent.quitte), (&b"\xe9"[..], None));
    assert_eq!(&*fleche.octets, "é→".as_bytes());
    assert_eq!(fleche.quitte.as_deref(), Some("windows-1252"));
    for ouvre in ["mel koi8-r", "mel  windows-1252", "melwindows-1252"] {
        assert!(sortir(&format!("### a.mel\n\n```{ouvre}\nx\n```")).is_none());
    }
}
