use super::*;

/// Les données de Chromium, écrites comme il les écrit.
pub(crate) fn donnees(paires: &[(&str, &str)]) -> Vec<u8> {
    let mut corps = u32::try_from(paires.len()).unwrap().to_le_bytes().to_vec();
    for texte in paires.iter().flat_map(|(genre, valeur)| [genre, valeur]) {
        let mots: Vec<u16> = texte.encode_utf16().collect();
        corps.extend(u32::try_from(mots.len()).unwrap().to_le_bytes());
        corps.extend(mots.iter().flat_map(|m| m.to_le_bytes()));
        corps.resize(corps.len().next_multiple_of(4), 0);
    }
    let taille = u32::try_from(corps.len()).unwrap().to_le_bytes();
    [taille.to_vec(), corps].concat()
}

/// Des données coupées, ou qui annoncent plus qu'elles ne portent, ne rendent rien et n'arrêtent pas Glucose.
#[test]
fn editeur_234_des_donnees_coupees_ne_rendent_rien() {
    let entieres = donnees(&[("codeeditors", "[]"), ("resourceurls", "[\"file:///p/a\"]")]);
    assert!(donnee_de(&entieres, LISTE_DE_VSCODE).is_some());
    for fin in 0..entieres.len() - 4 {
        assert_eq!(donnee_de(&entieres[..fin], LISTE_DE_VSCODE), None, "{fin}");
    }
    assert_eq!(donnee_de(&[0xFF; 64], LISTE_DE_VSCODE), None);
}

/// Les adresses que VS Code a vraiment données sous Windows, et celles qu'une page pourrait écrire.
#[test]
fn editeur_234_une_adresse_de_windows_ne_designe_qu_un_lecteur_d_ici() {
    let lu = |a: &str| chemin_de_windows(a).map(|c| c.to_string_lossy().into_owned());
    for (adresse, chemin) in [
        ("file:///d%3A/a/projet/main.rs", r"d:\a\projet\main.rs"),
        ("file:///C:/un%20%C3%A9t%C3%A9.py#3,1", r"C:\un été.py"),
        ("file:///C:/100%25%23.txt\r\nun titre", r"C:\100%#.txt"),
    ] {
        assert_eq!(lu(adresse).as_deref(), Some(chemin), "{adresse}");
    }
    for adresse in [
        "file://machine/partage/a.png",
        "file:////machine/partage/a.png",
        "file:///%5C%5Cmachine%5Cpartage%5Ca.png",
        "file:///C:/a.txt:cache",
        "file:///C:a.txt",
        "file:///CON:/a",
        "file:///C:/a%00b",
        "file:///C:/%ZZ",
        "file:///C:/%C3",
        "about:blank#blocked",
        "https://ex.org/C:/a",
        "",
    ] {
        assert_eq!(lu(adresse), None, "{adresse}");
    }
}

/// **Une page n'ouvre que ce qu'elle connaît déjà** : le même contenu, à l'octet près.
#[test]
fn editeur_234_un_fichier_ne_se_prend_que_si_la_copie_a_son_contenu() {
    let ici = std::env::temp_dir().join(format!("glucose-234-{}", std::process::id()));
    std::fs::create_dir_all(&ici).unwrap();
    let secret = ici.join("secret.txt");
    std::fs::write(&secret, "mon secret").unwrap();
    assert!(meme_contenu(&secret, b"mon secret"));
    for autre in [&b"mon sucret"[..], b"mon secre", b"mon secret ", b""] {
        assert!(!meme_contenu(&secret, autre));
    }
    assert!(!meme_contenu(&ici, b""), "un dossier n'a pas de contenu");
    assert!(!meme_contenu(&ici.join("absent"), b""));
    std::fs::remove_dir_all(&ici).unwrap();
}

/// Un lien ne se suit pas, où qu'il soit sur le chemin : il pourrait mener chez une autre machine.
#[test]
#[cfg(unix)]
fn editeur_234_un_chemin_qui_passe_par_un_lien_est_refuse() {
    let ici = std::env::temp_dir().join(format!("glucose-234-lien-{}", std::process::id()));
    std::fs::create_dir_all(ici.join("vrai")).unwrap();
    let ici = ici.canonicalize().unwrap();
    std::fs::write(ici.join("vrai/a.txt"), "a").unwrap();
    std::os::unix::fs::symlink(ici.join("vrai"), ici.join("lien")).unwrap();
    std::os::unix::fs::symlink(ici.join("vrai/a.txt"), ici.join("vrai/b.txt")).unwrap();
    assert!(sans_lien(&ici.join("vrai/a.txt")));
    for chemin in ["lien/a.txt", "vrai/b.txt", "vrai/absent"] {
        assert!(!sans_lien(&ici.join(chemin)), "{chemin}");
    }
    std::fs::remove_dir_all(&ici).unwrap();
}

/// VS Code dit combien il en glisse, dossiers compris ; ses données seules sont un onglet, d'autres sont illisibles.
#[test]
fn editeur_234_les_donnees_de_vscode_se_reconnaissent() {
    let deux = "file:///d%3A/p/main.rs\r\nfile:///d%3A/p/sous\r\n";
    let de_vscode = donnees(&[
        ("application/vnd.code.uri-list", deux),
        ("resourceurls", "[]"),
    ]);
    assert_eq!(combien_de_vscode(&de_vscode), 2);
    assert_eq!(refus(&de_vscode), UN_ONGLET);
    let d_une_page = donnees(&[("trello", "1")]);
    assert_eq!(combien_de_vscode(&d_une_page), 0);
    assert_eq!(refus(&d_une_page), ILLISIBLE);
}
