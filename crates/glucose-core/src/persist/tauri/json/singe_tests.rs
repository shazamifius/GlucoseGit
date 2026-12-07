//! Les épreuves du singe : chaque échappement, chaque refus et chaque position du lecteur JSON.

use super::*;

fn texte(s: &str) -> Valeur {
    Valeur::Texte(s.into())
}

fn carte(paires: &[(&str, Valeur)]) -> Valeur {
    Valeur::Carte(
        paires
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect(),
    )
}

fn refus(source: &str) -> String {
    format!("{:?}", lire(source).expect_err(source))
}

#[test]
fn test_chaque_echappement_donne_son_caractere() {
    for (source, voulu) in [
        (r#""\"""#, "\""),
        (r#""\\""#, "\\"),
        (r#""\/""#, "/"),
        (r#""\b""#, "\u{8}"),
        (r#""\f""#, "\u{c}"),
        (r#""\n""#, "\n"),
        (r#""\r""#, "\r"),
        (r#""\t""#, "\t"),
        (r#""a\nb\tc""#, "a\nb\tc"),
    ] {
        assert_eq!(lire(source).unwrap(), texte(voulu), "{source}");
    }
}

#[test]
fn test_les_echappements_unicode_et_les_paires_de_substitution() {
    for (source, voulu) in [
        (r#""\u0041""#, "A"),
        (r#""\u00e9""#, "é"),
        (r#""\u00E9""#, "é"),
        (r#""\u20ac""#, "€"),
        (r#""\ud83d\ude00""#, "\u{1F600}"),
        (r#""\ud800\udc00""#, "\u{10000}"),
        (r#""\udbff\udfff""#, "\u{10FFFF}"),
        (r#""\ud801\udc37""#, "\u{10437}"),
        // Deux échappements de suite : chacun consomme exactement ses quatre chiffres.
        (r#""\u0041\u0042x""#, "ABx"),
    ] {
        assert_eq!(lire(source).unwrap(), texte(voulu), "{source}");
    }
}

#[test]
fn test_les_unicodes_malformes_se_refusent_en_disant_pourquoi() {
    for (source, mot) in [
        (r#""\ud800""#, "demi-paire"),
        (r#""\ud800x""#, "demi-paire"),
        (r#""\ud800\u0041""#, "paire de substitution invalide"),
        (r#""\ud800\ue000""#, "paire de substitution invalide"),
        (r#""\udc00""#, "point de code invalide"),
        (r#""\u12""#, "tronqué"),
        (r#""\u""#, "tronqué"),
        (r#""\uzzzz""#, "invalide"),
        (r#""\u12g4""#, "invalide"),
    ] {
        let e = refus(source);
        assert!(e.contains(mot), "{source} : {e}");
    }
}

#[test]
fn test_les_echappements_tronques_ou_inconnus() {
    assert!(refus("\"\\").contains("échappement tronqué"));
    assert!(refus(r#""\x""#).contains("échappement inconnu"));
    assert!(refus(r#""abc"#).contains("non fermée"));
}

#[test]
fn test_les_caracteres_de_controle_se_refusent_mais_pas_l_espace() {
    assert_eq!(lire("\" \"").unwrap(), texte(" "));
    assert_eq!(lire("\"\u{7f}\"").unwrap(), texte("\u{7f}"));
    for c in ['\u{0}', '\u{1}', '\u{1f}', '\n', '\t'] {
        let source = format!("\"a{c}b\"");
        assert!(refus(&source).contains("contrôle"), "{c:?}");
    }
}

#[test]
fn test_les_mots_se_lisent_en_entier_et_la_suite_reste_lisible() {
    assert_eq!(
        lire("[true, false, null]").unwrap(),
        Valeur::Liste(vec![
            Valeur::Booleen(true),
            Valeur::Booleen(false),
            Valeur::Nul
        ])
    );
    assert_eq!(lire(" true ").unwrap(), Valeur::Booleen(true));
    for source in ["tru", "nul", "fals", "truf", "nulle", "x", "?", ""] {
        assert!(lire(source).is_err(), "{source:?}");
    }
    for source in ["tru", "nul", "fals", "truf"] {
        assert!(refus(source).contains("valeur inconnue"), "{source}");
    }
    for source in ["x", "?", "", "]", "}", ","] {
        assert!(refus(source).contains("valeur attendue"), "{source:?}");
    }
    assert!(refus("true x").contains("après la fin"));
    assert!(refus("truee").contains("après la fin"));
}

#[test]
fn test_les_conteneurs_vides_et_imbriques() {
    assert_eq!(lire("{}").unwrap(), carte(&[]));
    assert_eq!(lire(" { } ").unwrap(), carte(&[]));
    assert_eq!(lire("[]").unwrap(), Valeur::Liste(vec![]));
    assert_eq!(lire(" [ ] ").unwrap(), Valeur::Liste(vec![]));
    assert_eq!(
        lire(r#"[[], {}, [[1]], {"a": {"b": []}}]"#).unwrap(),
        Valeur::Liste(vec![
            Valeur::Liste(vec![]),
            carte(&[]),
            Valeur::Liste(vec![Valeur::Liste(vec![Valeur::Entier(1)])]),
            carte(&[("a", carte(&[("b", Valeur::Liste(vec![]))]))]),
        ])
    );
    assert_eq!(
        lire("{\"a\" : 1 ,\n\"b\"\t:\r2}").unwrap(),
        carte(&[("a", Valeur::Entier(1)), ("b", Valeur::Entier(2))])
    );
}

#[test]
fn test_un_conteneur_se_ferme_par_sa_propre_fermeture() {
    for source in [
        "[1}",
        r#"{"a":1]"#,
        "[1",
        r#"{"a":1"#,
        "[1 2]",
        "[1,]",
        r#"{"a":1,}"#,
    ] {
        assert!(lire(source).is_err(), "{source}");
    }
    assert!(refus("[1}").contains("« ] » attendu"));
    assert!(refus(r#"{"a":1]"#).contains("« } » attendu"));
    assert!(refus(r#"{a:1}"#).contains("clé attendue"));
    assert!(refus(r#"{"a" 1}"#).contains("« : » attendu"));
}

#[test]
fn test_les_nombres() {
    assert_eq!(lire("-12").unwrap(), Valeur::Entier(-12));
    assert_eq!(lire("0").unwrap(), Valeur::Entier(0));
    assert_eq!(lire("1.5").unwrap(), Valeur::Flottant(1.5));
    assert_eq!(lire("2e3").unwrap(), Valeur::Flottant(2000.0));
    assert_eq!(lire("1E2").unwrap(), Valeur::Flottant(100.0));
    assert_eq!(
        lire("[1,-2,3.5]").unwrap(),
        Valeur::Liste(vec![
            Valeur::Entier(1),
            Valeur::Entier(-2),
            Valeur::Flottant(3.5)
        ])
    );
    // Un entier qui ne tient pas dans 64 bits devient un flottant.
    assert_eq!(
        lire("9223372036854775808").unwrap(),
        Valeur::Flottant(9223372036854775808.0)
    );
    assert!(lire("-").is_err());
    assert!(lire("1.2.3").is_err());
}
