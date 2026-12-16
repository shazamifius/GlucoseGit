//! **Les rideaux d'une membrane se fondent un par un** (🐞 145, fiche 380).
//!
//! La fiche d'un rideau personnel ne quitte pas l'appareil où il est né (PARTAGE-3) : ceux de la
//! salle ont la même membrane, sans elle. Fondre la liste d'un bloc (`champ`) aurait alors fait
//! d'un rideau que Bob pose dans la membrane le retrait de celui d'Alice, que la liste de Bob ne
//! porte pas — et deux rideaux posés au même instant ne gardaient que le dernier. Chacun est à son
//! propriétaire : **un geste ne touche que les rideaux qu'il nomme**, par leur identifiant ; ceux
//! qu'il ne nomme pas restent tels qu'ils sont là.
//!
//! **Un rideau qui part sans contenu** : son squelette (l'identifiant seul, sans nom, ni couleur, ni
//! tableau) dit son retrait à ceux qui l'auraient — un rideau personnel parti avant PARTAGE-3, que
//! son propriétaire rapatrie ([`crate::store::Store::rapatrier_mes_rideaux`]).

use crate::types::{CurtainEditable, CurtainVisibility, MembraneCurtain};

/// **Ce qui est là, plus ce que le geste a changé entre `avant` et `apres`**, rideau par rideau ;
/// `true` si l'un d'eux avait aussi changé là, autrement (le geste l'emporte).
pub fn fondre_les_rideaux(
    present: &[MembraneCurtain],
    avant: &[MembraneCurtain],
    apres: &[MembraneCurtain],
) -> (Vec<MembraneCurtain>, bool) {
    let mut fondu = present.to_vec();
    let mut croise = false;
    for a in avant.iter().filter(|a| rang(apres, &a.id).is_none()) {
        if let Some(i) = rang(&fondu, &a.id) {
            croise |= !est_un_squelette(a) && fondu[i] != *a;
            fondu.remove(i);
        }
    }
    for (k, z) in apres.iter().enumerate() {
        let a = avant.iter().find(|a| a.id == z.id);
        if a == Some(z) {
            continue;
        }
        match rang(&fondu, &z.id) {
            Some(i) => {
                croise |= fondu[i] != *z && a.is_none_or(|a| fondu[i] != *a);
                fondu[i] = z.clone();
            }
            // Retiré ici : il le reste, comme un nœud retiré qu'un autre change.
            None if a.is_some() => {}
            None => {
                let i = place(&fondu, apres, k);
                fondu.insert(i, z.clone());
            }
        }
    }
    (fondu, croise)
}

/// La place d'un rideau posé : après le dernier de ceux qui le précèdent dans le geste, sinon avant
/// le premier de ceux qui le suivent, sinon à la fin.
fn place(fondu: &[MembraneCurtain], apres: &[MembraneCurtain], k: usize) -> usize {
    let avant = (apres[..k].iter().rev()).find_map(|c| rang(fondu, &c.id).map(|i| i + 1));
    let apres = || (apres[k + 1..].iter()).find_map(|c| rang(fondu, &c.id));
    avant.or_else(apres).unwrap_or(fondu.len())
}

fn rang(liste: &[MembraneCurtain], id: &str) -> Option<usize> {
    liste.iter().position(|c| c.id == id)
}

/// **Le squelette d'un rideau** : son identifiant, rien de ce qu'il dit.
pub fn squelette(c: &MembraneCurtain) -> MembraneCurtain {
    MembraneCurtain {
        id: c.id.clone(),
        owner_id: String::new(),
        owner_name: String::new(),
        owner_color: String::new(),
        visibility: CurtainVisibility::Private,
        editable: CurtainEditable::Owner,
        collapsed_ratio: None,
        expanded_ratio: None,
        board_id: None,
        notes: Vec::new(),
        created_at: 0,
    }
}

fn est_un_squelette(c: &MembraneCurtain) -> bool {
    *c == squelette(c)
}
