//! **Les secrets d'un code** (cargo-mutants, 04/12 : cinq survivants dans `code.rs`) : ce qu'un
//! code dit de lui dans un journal, ce qui le fait écrire, et les secrets qu'il présente à la salle.

use super::code::Code;

fn hasard(graine: u8) -> [u8; 32] {
    std::array::from_fn(|i| graine.wrapping_mul(17).wrapping_add(i as u8))
}

#[test]
fn un_code_ne_dit_dans_un_journal_que_son_pouvoir() {
    let admin = Code::neuf_administre(hasard(1));
    let ecrire = Code::neuf(hasard(2));
    let lire = Code::lire_le_texte(&ecrire.texte_lire()).expect("le code lire");
    assert_eq!(format!("{admin:?}"), "Code(administrer)");
    assert_eq!(format!("{ecrire:?}"), "Code(écrire)");
    assert_eq!(format!("{lire:?}"), "Code(lire)");
}

#[test]
fn chaque_pouvoir_ouvre_ce_qu_il_doit_et_rien_de_plus() {
    let admin = Code::neuf_administre(hasard(3));
    let ecrire = Code::neuf(hasard(4));
    let lire = Code::lire_le_texte(&ecrire.texte_lire()).expect("le code lire");
    assert!(admin.peut_ecrire() && ecrire.peut_ecrire() && !lire.peut_ecrire());
    assert!(admin.peut_administrer() && !ecrire.peut_administrer() && !lire.peut_administrer());
    // Les secrets présentés à la salle : l'administrateur seul a le sien, et il n'est pas celui
    // d'écriture ; un code qui ne lit que n'a ni l'un ni l'autre.
    let s_admin = admin.secret_d_admin().expect("le secret d'administration");
    assert_eq!(s_admin.len(), 43);
    assert_ne!(Some(&s_admin), admin.secret_d_ecriture().as_ref());
    assert_eq!(
        Some(s_admin),
        Code::neuf_administre(hasard(3)).secret_d_admin()
    );
    assert!(ecrire.secret_d_admin().is_none());
    assert!(lire.secret_d_admin().is_none() && lire.secret_d_ecriture().is_none());
}

#[test]
fn le_secret_d_un_appareil_est_a_lui_et_a_cette_salle() {
    let a = Code::neuf(hasard(5));
    let b = Code::neuf(hasard(6));
    let (g1, g2) = (hasard(7), hasard(8));
    let s = a.secret_d_appareil(&g1);
    assert_eq!(s.len(), 43, "un secret de trente-deux octets, en base64");
    assert_eq!(s, a.secret_d_appareil(&g1), "stable pour un même appareil");
    assert_ne!(s, a.secret_d_appareil(&g2), "deux appareils, deux secrets");
    assert_ne!(
        s,
        b.secret_d_appareil(&g1),
        "deux salles ne reconnaissent pas le même appareil"
    );
}
