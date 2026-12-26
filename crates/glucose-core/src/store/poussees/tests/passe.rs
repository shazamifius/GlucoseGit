//! Fermer, rouvrir : la table tirée du fichier vaut celle qu'on a suivie en direct.

use super::hasard::{deranger, ecrire_au_hasard, serre, Tirage};
use super::*;
use crate::persist::histoire::{contenu_geste, contenu_instantane, nature, ouvrir, Chaine, Geste};
use crate::types::AssetStore;
use std::io::Cursor;

/// Un fichier dont la base est ce document ; ses gestes s'y ajoutent à mesure.
struct Fichier {
    octets: Vec<u8>,
    chaine: Chaine,
    gestes: usize,
}

impl Fichier {
    fn de(s: &Store) -> Self {
        let octets = crate::persist::encode(&s.project, &AssetStore::new(), 0);
        let chaine = Chaine::de_la_base(&octets).expect("une base");
        Self {
            octets,
            chaine,
            gestes: 0,
        }
    }

    fn entree(&mut self, nature: u8, contenu: &[u8]) -> usize {
        let ici = self.octets.len();
        let e = self.chaine.encadrer(nature, contenu);
        self.octets.extend_from_slice(&e);
        ici
    }

    /// Écrit les gestes que la file du journal attend de donner.
    fn ecrire(&mut self, s: &mut Store) {
        s.suivre_les_poussees();
        for transaction in s.journal.prendre_les_ecrits() {
            self.gestes += 1;
            let g = Geste {
                instant: self.gestes as i64,
                auteur: 1,
                transaction,
            };
            self.entree(nature::GESTE, &contenu_geste(&g));
        }
    }

    /// Le même document rouvert, sa table tirée de ses `gestes` premiers gestes.
    fn rouvrir(&self, gestes: usize) -> Store {
        let mut r = Cursor::new(&self.octets);
        let o = ouvrir(&mut r).expect("un fichier lisible");
        let mut s = Store::new("rouvert");
        s.load_project(o.projet.clone());
        s.reprendre_les_poussees(Poussees::du_passe(&mut r, &o, gestes).expect("son passé"));
        s
    }
}

/// **Rouvert, il rend les mêmes places** — le passé lu tout de suite, ou après d'autres gestes du jour.
#[test]
fn poussees_23_le_fichier_rouvert_rend_les_memes_places() {
    let mut revenus = 0;
    for graine in 1..=300 {
        let mut d = Tirage::new(graine);
        let mut s = serre(&mut d, 2);
        s.journal.prendre_les_ecrits();
        let mut f = Fichier::de(&s);
        ecrire_au_hasard(&mut s, &mut d, "t0");
        deranger(&mut s, &mut d, 0);
        ecrire_au_hasard(&mut s, &mut d, "t0");
        glisser(&mut s, &["t0"], (0.0, -40.0));
        f.ecrire(&mut s);
        let mut rouvert = f.rouvrir(f.gestes);
        // Le jour continue pendant que le passé se lit.
        let mut tot = f.rouvrir(0);
        for store in [&mut s, &mut rouvert, &mut tot] {
            ecrire_au_hasard(store, &mut d.clone(), "t1");
        }
        let passe = f.rouvrir(f.gestes).poussees;
        tot.reprendre_les_poussees(passe);
        assert!(memes(&boites(&s), &boites(&rouvert)), "graine {graine}");
        let pousses = boites(&s);
        for qui in ["t0", "t1"] {
            for store in [&mut s, &mut rouvert, &mut tot] {
                retirer(store, qui);
            }
            assert!(
                memes(&boites(&s), &boites(&rouvert)),
                "graine {graine}, {qui}, rouvert"
            );
            assert!(
                memes(&boites(&s), &boites(&tot)),
                "graine {graine}, {qui}, lu après"
            );
        }
        revenus += usize::from(!memes(&boites(&s), &pousses[2..]));
    }
    assert!(
        revenus > 100,
        "{revenus} parties seulement font revenir un nœud"
    );
}

/// **Un geste abîmé** : ce qui a été poussé avant lui ne revient pas ; ce qui l'a été après l'instantané suivant, si.
#[test]
fn poussees_24_un_trou_dans_l_histoire_s_oublie() {
    for apres_le_trou in [false, true] {
        let (mut s, _) = tableau(&[
            ("t", r(0.0, 0.0, 200.0, 50.0)),
            ("n", r(0.0, 60.0, 200.0, 50.0)),
            ("loin", r(5000.0, 0.0, 200.0, 50.0)),
        ]);
        s.journal.prendre_les_ecrits();
        let mut f = Fichier::de(&s);
        if !apres_le_trou {
            ecrire(&mut s, "t", &[300.0]);
            f.ecrire(&mut s);
        }
        let ici = f.octets.len();
        glisser(&mut s, &["loin"], (100.0, 0.0));
        f.ecrire(&mut s);
        let milieu = (ici + f.octets.len()) / 2;
        f.entree(nature::INSTANTANE, &contenu_instantane(&s.project));
        if apres_le_trou {
            ecrire(&mut s, "t", &[300.0]);
        } else {
            glisser(&mut s, &["loin"], (100.0, 0.0));
        }
        f.ecrire(&mut s);
        f.octets[milieu] ^= 0x10;
        let mut rouvert = f.rouvrir(f.gestes);
        let pousse = boite(&rouvert, "n").top;
        assert!(pousse > 300.0);
        retirer(&mut rouvert, "t");
        let la = boite(&rouvert, "n").top;
        assert_eq!(la < pousse, apres_le_trou, "{la}");
    }
}
