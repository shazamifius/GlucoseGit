use super::*;

/// Les données de Chromium, écrites comme il les écrit.
fn donnees(paires: &[(&str, &str)]) -> Vec<u8> {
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

fn lus(offre: &[(&str, Vec<u8>)]) -> Vec<PathBuf> {
    let offerts: Vec<String> = offre.iter().map(|(t, _)| t.to_string()).collect();
    fichiers(&offerts, &mut |t| {
        offre.iter().find(|(o, _)| *o == t).map(|(_, o)| o.clone())
    })
}

const LISTE: &str =
    r#"["file:///p/main.rs","file:///p/un%20%C3%A9t%C3%A9.py#3,1","vscode-remote://ssh/x"]"#;

fn vscode() -> Vec<u8> {
    donnees(&[("codeeditors", "[]"), ("resourceurls", LISTE)])
}

#[test]
fn editeur_234_un_fichier_de_vscode_se_prend_seul_ou_a_plusieurs() {
    let un = (LIEN_DE_FIREFOX, b"file:///p/un%20%C3%A9t%C3%A9.py".to_vec());
    assert_eq!(lus(&[un]), [PathBuf::from("/p/un été.py")]);
    let premier = (LIEN_DE_FIREFOX, b"file:///p/main.rs".to_vec());
    let deux = ["/p/main.rs", "/p/un été.py"].map(PathBuf::from);
    assert_eq!(lus(&[premier, (DONNEES_DE_CHROMIUM, vscode())]), deux);
}

/// Un dossier n'est pas dans la liste de VS Code : il se prend quand même.
#[test]
fn editeur_234_un_dossier_glisse_avec_des_fichiers_se_prend() {
    let dossier = (LIEN_DE_FIREFOX, b"file:///p/sous".to_vec());
    let pris = lus(&[dossier, (DONNEES_DE_CHROMIUM, vscode())]);
    assert_eq!(pris.len(), 3);
    assert_eq!(pris[0], PathBuf::from("/p/sous"));
}

/// **Une page ne fait jamais entrer un fichier du disque** : ce que Firefox et Chromium ont vraiment livré d'une page
/// piégée.
#[test]
fn editeur_234_une_page_n_ouvre_aucun_fichier() {
    let large = |t: &str| -> Vec<u8> { t.encode_utf16().flat_map(u16::to_le_bytes).collect() };
    let secret = "file:///home/moi/secret.png";
    let par_firefox = [
        (LIEN_DE_FIREFOX, large(secret)),
        (MARQUE_DE_FIREFOX, secret.into()),
        (DONNEES_DE_CHROMIUM, vscode()),
    ];
    assert!(lus(&par_firefox).is_empty());
    let par_chromium = [
        (LIEN_DE_FIREFOX, b"about:blank#blocked".to_vec()),
        (DONNEES_DE_CHROMIUM, vscode()),
    ];
    assert!(lus(&par_chromium).is_empty());
    assert!(lus(&[(DONNEES_DE_CHROMIUM, vscode())]).is_empty());
}

/// **Un onglet de VS Code ne reste pas muet** : Glucose l'accepte pour dire comment faire, et n'ouvre rien.
#[test]
fn editeur_234_un_onglet_dit_comment_faire() {
    let dire = |donnees: Vec<u8>| {
        let offerts = [DONNEES_DE_CHROMIUM.to_string()];
        assert!(super::super::type_accepte(&offerts).is_some());
        let (m, essais) = super::super::recolter(&offerts, |_| Some(donnees.clone()));
        assert!(m.chemins.is_empty() && essais.is_empty());
        m.echec
    };
    assert_eq!(dire(vscode()), Some(UN_ONGLET.into()));
    assert_eq!(dire(donnees(&[("trello", "1")])), Some(ILLISIBLE.into()));
    let un_fichier = [(LIEN_DE_FIREFOX, b"file:///n/existe/pas".to_vec())];
    let offerts = un_fichier.each_ref().map(|(t, _)| t.to_string());
    let (m, _) = super::super::recolter(&offerts, |_| Some(un_fichier[0].1.clone()));
    assert_eq!(m.echec, None);
}

/// Des données coupées, ou qui annoncent plus qu'elles ne portent, ne rendent rien et n'arrêtent pas Glucose.
#[test]
fn editeur_234_des_donnees_coupees_ne_rendent_rien() {
    let entieres = vscode();
    for fin in 0..entieres.len() - 4 {
        assert_eq!(donnee_de(&entieres[..fin], LISTE_DE_VSCODE), None, "{fin}");
    }
    assert_eq!(donnee_de(&[0xFF; 64], LISTE_DE_VSCODE), None);
}
