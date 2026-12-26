//! **PARTAGE-6 — le nom d'une lettre ne se devine pas** (🐞 356) : un autre, qui a le code « écrire », envoie d'avance un morceau
//! sous le nom que ma prochaine lettre devrait porter, en annonçant un autre total. Les vrais morceaux scellés, deux lecteurs.

use super::tests::depart;
use super::*;
use crate::chiffre::NONCE;
use crate::salle::morceaux::{sceller, Reassemblage, MORCEAU};

const CLE: [u8; 32] = [3; 32];
const SALLE: &str = "salle";

fn scelle(id: &str, clair: &[u8]) -> Vec<(String, String)> {
    let mut suite = 0_u8;
    let mut nonce = || {
        suite += 1;
        [suite; NONCE]
    };
    sceller(&CLE, SALLE, id, clair, &mut nonce)
}

/// Les noms des `combien` lettres qui suivent, un geste chacune.
fn lettres(alice: &mut Store, combien: usize) -> Vec<String> {
    for k in 0..combien {
        alice.update_image("main", "a", |i| i.x = 10.0 + k as f64);
        alice.partager_les_gestes();
    }
    let sortants = alice.prendre_les_sortants();
    sortants.into_iter().map(|s| s.id).collect()
}

/// Alice, dans une salle, sous ce secret.
fn alice_sous(secret: Option<[u8; 32]>) -> Store {
    let (_, bob, _) = depart();
    let mut alice = Store::new("x");
    alice.secret_des_lettres = secret;
    alice.load_project(bob.project.clone());
    assert!(alice.rejoindre("a7", true, 1));
    alice
}

/// Ce que lirait celui qui forge : le nom qui suit `vu`, le numéro d'après, le reste tel quel.
fn deviner(vu: &str) -> String {
    let (marque, suite) = vu.rsplit_once('-').expect("un nom de lettre");
    let fin = suite.find(|c: char| !c.is_ascii_digit());
    let (n, reste) = suite.split_at(fin.unwrap_or(suite.len()));
    let n: u64 = n.parse().expect("un numéro");
    format!("{marque}-{}{reste}", n + 1)
}

/// La lettre d'Alice se lit-elle chez un autre, un morceau forgé venu d'avance sous le nom deviné ?
fn se_lit(secret: Option<[u8; 32]>) -> bool {
    let noms = lettres(&mut alice_sous(secret), 2);
    let forgee = scelle(&deviner(&noms[0]), &vec![0; MORCEAU + 1]).remove(0);
    let vraie = scelle(&noms[1], b"bonjour").remove(0);
    let mut bob = Reassemblage::default();
    let recu = bob.recevoir(&CLE, SALLE, &forgee.0, &forgee.1);
    assert_eq!(recu, Ok(None), "le morceau forgé attend sa suite");
    let recu = bob.recevoir(&CLE, SALLE, &vraie.0, &vraie.1);
    recu.is_ok_and(|l| l.is_some_and(|(_, clair)| clair == b"bonjour"))
}

/// **Un morceau envoyé d'avance ne gâche plus ma lettre** ; sous un nom qui se devine, elle ne se lisait chez personne.
#[test]
fn partage_6_un_morceau_envoye_d_avance_ne_gache_pas_ma_lettre() {
    assert!(se_lit(Some([9; 32])));
    assert!(!se_lit(None), "l'attaque d'avant ne mord plus");
}

/// Deux lancements ne donnent pas les mêmes noms, la marque se lit toujours, et le relais les prend (`LOCAL`, 64 signes).
#[test]
fn partage_6_chaque_nom_est_neuf_et_passe_au_relais() {
    let noms = |secret| lettres(&mut alice_sous(Some(secret)), 40);
    let (ici, ailleurs) = (noms([1; 32]), noms([2; 32]));
    let tous: HashSet<&String> = ici.iter().chain(&ailleurs).collect();
    assert_eq!(tous.len(), 80);
    for nom in &ici {
        assert_eq!(nom.rsplit_once('-').map(|(m, _)| m), Some("a7"));
        let morceau = format!("{nom}_63");
        assert!(morceau.len() <= 64, "{morceau}");
        let permis = |c: char| c.is_ascii_alphanumeric() || "_-".contains(c);
        assert!(morceau.chars().all(permis), "{morceau}");
    }
}

/// Celui qui partage signe comme celui qui entre : sa première lettre après la base ne se devine pas non plus.
#[test]
fn partage_6_qui_partage_signe_comme_qui_entre() {
    let mut alice = Store::new("x");
    alice.secret_des_lettres = Some([5; 32]);
    alice.load_project(depart().1.project);
    assert!(alice.partager_ce_canevas("a7"));
    let noms = lettres(&mut alice, 1);
    let attendu = |n: &str| nom_imprevisible("a7", n, Some([5; 32]));
    assert_eq!(noms, [attendu("1"), attendu("2")]);
    assert_ne!(noms[1], "a7-2");
}
