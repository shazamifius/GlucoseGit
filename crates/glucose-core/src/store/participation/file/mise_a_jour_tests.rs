//! **Passer de la version d'avant à celle-ci** (🐞 385) : deux appareils d'une même salle, l'un mis à jour, puis l'autre plus tard. Ce que
//! chacun a écrit reste, un mot que la version d'avant avait perdu revient, et les deux finissent pareils.

use super::super::retour_tests::{ferme, revenir_de};
use super::super::tests::Salle;
use super::cases_tests::{ecrire, glisser, mots, noms, scene};
use crate::hasard::Hasard;
use crate::store::journal::par_propriete::Lecture;
use crate::store::revenir::Revenu;
use crate::store::Store;
use std::collections::BTreeMap;

struct Appareil {
    store: Store,
    lit: Lecture,
}

impl Appareil {
    fn fait<R>(&mut self, geste: impl FnOnce(&mut Store) -> R) -> R {
        // Une version d'avant ne répare pas non plus une suite croisée (🐞 384).
        if let Some(p) = &mut self.store.partage {
            p.suites.d_avant = self.lit == Lecture::EnBlocs;
        }
        self.lit.chez_qui_lit_ainsi(|| geste(&mut self.store))
    }

    fn poster(&mut self, salle: &mut Salle) {
        self.fait(|s| salle.poster(s));
    }

    fn recevoir(&mut self, salle: &Salle) {
        self.fait(|s| drop(salle.livrer(s)));
    }

    /// Fermé, mis à jour, rouvert : son fichier contient la salle jusqu'à `vu`, lue comme la version d'avant la lisait.
    fn mettre_a_jour(&mut self, salle: &Salle, vu: usize, marque: &str) -> Revenu {
        self.store = ferme(&self.store);
        self.lit = Lecture::ParChamp;
        let lu = Some((vu as u64, Lecture::EnBlocs));
        let revenu = self.fait(|s| revenir_de(salle, s, lu, marque));
        assert_eq!(revenu.gardes, 0, "un geste du retour a été refusé");
        revenu
    }
}

/// Alice et Bob, sur la version d'avant, et le dernier mot que la salle a numéroté pour chaque case.
struct Partie {
    h: Hasard,
    salle: Salle,
    tous: [Appareil; 2],
    sb: String,
    voulus: BTreeMap<String, String>,
    combien: usize,
}

impl Partie {
    fn neuve(graine: u64) -> Self {
        let (salle, tous, sb) = scene();
        let voulus = mots(&tous[0]);
        Self {
            h: Hasard::de(graine),
            salle,
            tous: tous.map(|store| Appareil {
                store,
                lit: Lecture::EnBlocs,
            }),
            sb,
            voulus,
            combien: 0,
        }
    }

    /// Un geste de cet appareil : il glisse une case, ou écrit dans l'une de celles-ci.
    fn geste(&mut self, qui: usize, ou: &[String]) {
        let (h, sb) = (&mut self.h, &self.sb);
        let suite = noms(&self.tous[qui].store, sb);
        if h.sous(2) == 0 {
            let (id, vers) = (&suite[h.sous(suite.len())], h.sous(suite.len()));
            return self.tous[qui].fait(|s| glisser(s, sb, (id, vers)));
        }
        self.combien += 1;
        // Jamais un mot qui y est déjà : le récrire n'est pas un geste.
        let (id, mot) = (&ou[h.sous(ou.len())], format!("neuf {}", self.combien));
        self.tous[qui].fait(|s| ecrire(s, id, &mot));
        self.voulus.insert(id.clone(), mot);
    }

    /// Chacun fait un geste sans rien savoir de l'autre, puis les lettres passent.
    fn au_meme_moment(&mut self, tours: usize) {
        let ids = noms(&self.tous[0].store, &self.sb);
        for _ in 0..tours {
            let premier = self.h.sous(2);
            for qui in [premier, 1 - premier] {
                self.geste(qui, &ids);
            }
            for qui in [premier, 1 - premier] {
                self.tous[qui].poster(&mut self.salle);
            }
            self.livrer();
        }
    }

    fn livrer(&mut self) {
        for a in &mut self.tous {
            a.recevoir(&self.salle);
        }
    }

    /// Celui-ci perd le réseau et travaille ; l'autre continue dans la salle, sur d'autres cases. Rend ce que le premier en avait lu.
    fn sans_reseau(&mut self, qui: usize) -> usize {
        let vu = self.salle.lettres.len();
        let ids = noms(&self.tous[0].store, &self.sb);
        for _ in 0..4 {
            self.geste(qui, &ids[..3]);
            self.geste(1 - qui, &ids[3..]);
            self.tous[1 - qui].poster(&mut self.salle);
            self.tous[1 - qui].recevoir(&self.salle);
        }
        vu
    }

    fn cases(&self, qui: usize) -> &[crate::types::StoryboardPanel] {
        &self.tous[qui].store.project.boards[0].panels
    }
}

/// **L'un aujourd'hui, l'autre demain**, chacun avec des lettres en attente : aucun mot ne manque, et les deux finissent pareils.
#[test]
fn case_385_la_mise_a_jour_l_un_puis_l_autre() {
    let mut perdus_avant = 0;
    for graine in 0..150 {
        let mut p = Partie::neuve(graine);
        p.au_meme_moment(12);
        assert_eq!(p.cases(0), p.cases(1), "{graine} : deux d'avant");
        perdus_avant += usize::from(mots(&p.tous[0].store) != p.voulus);

        let vu = p.sans_reseau(0);
        let revenu = p.tous[0].mettre_a_jour(&p.salle, vu, "z8");
        assert!(revenu.conflits.is_empty(), "{graine} : {revenu:?}");
        p.tous[0].poster(&mut p.salle);
        p.livrer();
        assert_eq!(mots(&p.tous[0].store), p.voulus, "{graine} : le premier");

        // Une journée ensemble, l'un à jour, l'autre non.
        p.au_meme_moment(6);
        assert_eq!(mots(&p.tous[0].store), p.voulus, "{graine} : la journée");

        let vu = p.sans_reseau(1);
        p.tous[1].mettre_a_jour(&p.salle, vu, "z9");
        p.tous[1].poster(&mut p.salle);
        p.livrer();
        assert_eq!(p.cases(0), p.cases(1), "{graine} : tous deux à jour");
        assert_eq!(mots(&p.tous[1].store), p.voulus, "{graine} : le second");
    }
    assert!(perdus_avant > 0, "la version d'avant ne perdait rien ?");
}

/// **Sans rien en attente, la mise à jour n'écrit rien dans la salle** : ce que la version d'avant a lu autrement n'est pas un geste d'ici.
#[test]
fn case_385_la_mise_a_jour_n_envoie_rien() {
    for graine in 0..150 {
        let mut p = Partie::neuve(graine);
        p.au_meme_moment(12);
        let vu = p.salle.lettres.len();
        let revenu = p.tous[0].mettre_a_jour(&p.salle, vu, "z8");
        let rencontres = (revenu.conflits, revenu.croises);
        assert_eq!(rencontres, (Vec::new(), Vec::new()), "graine {graine}");
        p.tous[0].poster(&mut p.salle);
        assert_eq!(p.salle.lettres.len(), vu, "graine {graine} : il écrit");
        assert_eq!(mots(&p.tous[0].store), p.voulus, "graine {graine}");
    }
}
