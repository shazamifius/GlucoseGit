//! **L'histoire rend le document** : ce qui s'écrit au journal, rejoué, donne ce qu'on voit, au nœud près. La Time Machine est le
//! dernier secours d'un mot perdu : un changement qui n'y serait pas écrit n'y serait pas retrouvé.
//!
//! La salle simulée le vérifie à chaque envoi et à chaque livraison, chez chacun : toutes les épreuves et tous les singes d'un
//! canevas partagé y passent, à deux comme à trois.

use super::singe_tests::arrondir;
use crate::store::Store;
use crate::types::{Project, Viewport};

/// Le document tel qu'on l'a vu la dernière fois, et combien de gestes son histoire comptait alors.
#[derive(Debug, Clone)]
pub(in crate::store) struct Temoin {
    projet: Project,
    identite: String,
    gestes: usize,
}

/// Ce que l'histoire porte d'un document : sans ce que chacun regarde.
fn sans_les_vues(p: &Project) -> Project {
    let mut p = p.clone();
    for b in &mut p.boards {
        b.viewport = Viewport::default();
        b.bookmarks.clear();
    }
    p
}

/// Un geste glissé puis repris se recalcule : au dernier chiffre près, le même document.
fn dit(p: &Project) -> String {
    arrondir(&format!("{:?} {:?} {:?}", p.name, p.boards, p.domains))
}

/// **Depuis la dernière fois, l'histoire de ce Glucose mène à son document.**
pub(super) fn l_histoire_suit(qui: &mut Store) {
    if qui.journal.is_open() {
        return; // Un geste ouvert ne s'écrit qu'à son lâcher.
    }
    let avant = qui.temoin.take().filter(|t| t.identite == qui.identite);
    let (gestes, depuis) = qui
        .journal
        .ecrits_depuis(avant.as_ref().map_or(0, |t| t.gestes));
    let vu = sans_les_vues(&qui.project);
    if let Some((mut t, ecrits)) = avant.zip(depuis) {
        for tx in &ecrits {
            assert!(tx.apply(&mut t.projet), "l'histoire se rejoue");
        }
        if t.projet.boards != vu.boards || t.projet.domains != vu.domains {
            assert_eq!(dit(&t.projet), dit(&vu), "l'histoire rend le document");
        }
    }
    qui.temoin = Some(Temoin {
        projet: vu,
        identite: qui.identite.clone(),
        gestes,
    });
}
