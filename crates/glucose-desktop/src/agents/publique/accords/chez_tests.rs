//! ACCES-1 (fiche 559) — l'accord d'une membrane : relu tel quel, fermé dès qu'un mot n'y est plus, et
//! fermé aussi chez une version d'avant.

use super::*;

/// **Le code de lecture de la bêta 31, tel quel** (`eb308f15`) : ce que l'utilisateur rouvrirait en
/// revenant en arrière. Ne se corrige pas.
#[allow(dead_code)]
mod beta_31;

fn accord(client: &str, droits: Droits) -> Accord {
    Accord {
        client_id: client.into(),
        nom: "Meta".into(),
        hote: "meta.ai".into(),
        droits,
        empreinte: empreinte(client),
        depuis: 1_800_000_000,
        duree: Duree::JusquAuRetrait,
        servi: Passage::Jamais,
        retraits: 0,
    }
}

fn chez() -> Chez {
    let ou = ("main".into(), "missions".into());
    Chez::neuf("66-1234-99".into(), ou, vec!["regles".into()]).expect("du hasard")
}

/// Un accès à une membrane, et un autre à tout le document.
fn etat() -> Etat {
    let mut etat = Etat::neuf().expect("un état neuf");
    etat.accorder(accord("dans-sa-membrane", Droits::Membrane(chez())));
    etat.accorder(accord("partout", Droits::partout(true)));
    etat
}

#[test]
fn acces_559_un_accord_de_membrane_se_relit_tel_quel() {
    let etat = etat();
    assert_eq!(Etat::lire(&etat.ecrire()), Some(etat));
}

/// **La bêta 31 ferme la porte** : elle ne voit pas l'accord, et sa clé n'ouvre rien. Un accès d'avant, lui,
/// reste : le fichier se lit.
#[test]
fn acces_559_la_beta_31_ferme_la_porte() {
    let mut etat = etat();
    etat.accords[1].droits = Droits::Tout {
        ecrire: true,
        ou: Lesquels::DAvant,
    };
    let texte = etat.ecrire();
    let mut lu = beta_31::Etat::lire(&texte).expect("elle lit le fichier");
    let noms: Vec<&str> = lu.accords.iter().map(|a| a.client_id.as_str()).collect();
    assert_eq!(noms, ["partout"]);
    assert!(lu.passer("dans-sa-membrane", 1_800_000_001).is_none());
    assert!(lu.passer("partout", 1_800_000_001).is_some());
}

/// **Un accord qui ne se lit pas est fermé** : chaque champ absent, vide ou d'une autre sorte.
#[test]
fn acces_559_un_accord_illisible_est_ferme() {
    let texte = etat().ecrire();
    let entier = Json::lire(&texte).expect("du JSON");
    let essayer = |cle: Option<&str>, neuf: Option<Json>| {
        let mut j = entier.clone();
        let accord = champ(&mut j, "accords");
        let Json::Liste(accords) = accord else {
            panic!("une liste");
        };
        let (dans, cle) = match cle {
            Some(cle) => (champ(&mut accords[0], "chez"), cle),
            None => (&mut accords[0], "chez"),
        };
        let Json::Objet(champs) = dans else {
            panic!("un objet");
        };
        champs.retain(|(k, _)| k != cle);
        champs.extend(neuf.map(|n| (cle.to_string(), n)));
        let lu = Etat::lire(&j.ecrire()).expect("le fichier se lit");
        let noms: Vec<String> = lu.accords.into_iter().map(|a| a.client_id).collect();
        assert_eq!(noms, ["partout"], "{cle}");
    };
    essayer(None, None);
    essayer(None, Some(Json::from("missions")));
    for cle in ["document", "tableau", "membrane", "marque", "lues"] {
        for neuf in [
            None,
            Some(Json::from("")),
            Some(Json::Nombre(3.0)),
            Some(Json::Nul),
        ] {
            essayer(Some(cle), neuf);
        }
    }
    essayer(Some("marque"), Some(Json::from("k7:")));
    essayer(Some("marque"), Some(Json::from("k7.2")));
    for lue in [Json::from(""), Json::Nombre(1.0)] {
        essayer(Some("lues"), Some(Json::Liste(vec![Json::from("a"), lue])));
    }
}

fn champ<'a>(j: &'a mut Json, cle: &str) -> &'a mut Json {
    let Json::Objet(champs) = j else {
        panic!("un objet");
    };
    let la = champs.iter_mut().find(|(k, _)| k == cle);
    &mut la.expect(cle).1
}

/// Pour cette fois : il ne touche jamais le disque.
#[test]
fn acces_559_un_acces_d_une_fois_ne_s_ecrit_pas() {
    let mut etat = etat();
    etat.accords[0].duree = Duree::CetteFois;
    let texte = etat.ecrire();
    assert!(!texte.contains("membrane") && !texte.contains("missions"));
}

/// **L'accès suit son document** quand Glucose le change de fichier, et lui seul.
#[test]
fn acces_559_l_acces_suit_son_document() {
    let mut etat = etat();
    assert!(!etat.suivre_le_document("66-9-9", "66-5678-11"));
    assert!(etat.suivre_le_document("66-1234-99", "66-5678-11"));
    let Droits::Membrane(chez) = &etat.accords[0].droits else {
        panic!("sa membrane");
    };
    assert_eq!(chez.document, "66-5678-11");
}

/// Deux accès, donnés à la même IA pour la même membrane, n'ont pas la même marque.
#[test]
fn acces_559_chaque_acces_a_sa_marque() {
    let marques: std::collections::HashSet<String> = (0..64).map(|_| chez().acces.marque).collect();
    assert_eq!(marques.len(), 64);
}
