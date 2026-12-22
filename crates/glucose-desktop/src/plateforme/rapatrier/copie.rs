//! **Le navigateur a livré l'image, et Glucose en cherche une plus grande** (fiche 462).
//!
//! Une page montre une image réduite et en garde souvent de plus grandes. Celle qu'elle montre se pose tout de suite ;
//! une plus grande, si le site en donne une, prend sa place. Un site qui refuse ne coûte donc rien.

use super::super::moisson::{Depot, Moisson, Recu};
use super::super::piste::Piste;
use super::{chercher_parmi, hote_de, numero_suivant, Arrivee, Candidat};
use crate::dimensions::dimensions_des_octets;
use std::sync::mpsc::Sender;

/// **Pose la copie que la page a livrée, puis cherche mieux** sur un fil à part.
pub fn ameliorer(
    file: Vec<Candidat>,
    copie: Moisson,
    (vers, reveil): (Sender<Depot>, crate::plateforme::Reveil),
) {
    let numero = numero_suivant();
    let livree = copie.recus.first().cloned();
    let avant = livree.as_ref().and_then(pixels);
    let annonce = Depot::EnChemin {
        numero,
        ou: copie.ou,
        hote: hote_de(&file),
    };
    let pose = Depot::Pose {
        numero: Some(numero),
        moisson: Moisson {
            apercu: Some(numero),
            ..copie
        }
        .into(),
    };
    if vers.send(annonce).is_err() || vers.send(pose).is_err() {
        return;
    }
    reveil();
    std::thread::spawn(move || {
        let trouvee = match chercher_parmi(file.into(), &Piste::neuve(), None) {
            Ok(Arrivee::Nouvelle(recu) | Arrivee::Meilleure(recu)) => Some(recu),
            _ => None,
        };
        // Rien de plus grand : la livrée est l'original, et reprend sa propre taille — une icône ne reste pas agrandie.
        let recu = trouvee.filter(|r| pixels(r) > avant).or(livree);
        if vers.send(Depot::Ameliore { numero, recu }).is_ok() {
            reveil();
        }
    });
}

/// Combien de pixels porte cette image ; rien si Glucose ne sait pas la lire.
fn pixels(recu: &Recu) -> Option<u64> {
    dimensions_des_octets(&recu.octets).map(|(l, h)| u64::from(l) * u64::from(h))
}

#[cfg(test)]
#[path = "copie_tests.rs"]
mod tests;
