//! **Une main donne un pas, et les pas s'ajoutent. Une machine donne une place, et cette place ne vaut que pour ce qu'elle a lu**
//! (RANGER-A-DEUX, 🐞 380). Deux « Ranger » au même moment : un déplacement voyage comme un pas, les deux pas s'ajoutaient, et la
//! discussion rangée se retrouvait éparpillée, chez tous. Tout ce qui donne une place ([`Placeur`]) suit
//! ici la même règle, une IA qui déplace un nœud aussi (🐞 382).
//!
//! **La règle** : ma lettre revient numérotée. Si celles que la salle a mises avant elle ont déplacé un nœud que mon rangement
//! déplace, il part d'une place qui n'est plus la bonne : il se retire, tout entier. À trois, le premier numéroté reste.
//!
//! **Il emporte ceux d'après** : un « Revenir » a lu les places de mon « Ranger ». Ils se retirent ensemble, le dernier d'abord, et
//! rendent ce qu'on voyait avant, plus le pas de l'autre.
//!
//! **La lettre ne se relit pas autrement** : celui qui a rangé envoie une lettre de plus, que toutes les versions jouent pareil.
//!
//! Ce que j'ai fait après mon rangement reste : un glisser s'ajoute, et un cadre retaillé garde sa taille.

use super::file::EnAttente;
use super::Arrivee;
use crate::monde::pas::PAS;
use crate::store::journal::par_propriete::ParPropriete;
use crate::store::journal::partage::{EditionPartagee, GestePartage};
use crate::store::journal::reste_ici::tableaux_d_ici;
use crate::store::journal::{Edit, Main, Placeur, Slot};
use crate::store::Store;
use crate::types::{Annotation, Project};
use std::collections::{HashMap, HashSet, VecDeque};

/// De combien chaque nœud a bougé, par son tableau et son nom.
type LesPas = HashMap<(String, String), (f64, f64)>;

/// Un de mes rangements, parti et pas encore numéroté.
#[derive(Debug, Clone)]
struct EnRoute {
    lettre: String,
    par: (Placeur, Main),
    pas: LesPas,
    /// Ce que les lettres d'avant la mienne ont fait à ces nœuds, depuis.
    depuis: LesPas,
    /// Mon `Ctrl+Z` l'a déjà défait : la lettre qui le défait est en route.
    defait: bool,
}

/// **Un rangement qui vient de se retirer**, tel que l'écran l'apprend.
#[derive(Debug, Clone, PartialEq)]
pub struct Retire {
    pub par: Placeur,
    /// La main qui l'avait fait : une IA l'apprend à son appel suivant.
    pub main: Main,
    /// Les nœuds qu'il rend, chacun sur son tableau : l'écrit qui le défait les nomme.
    pub rendus: Vec<(String, String)>,
    /// De ma main, pas d'une IA, et ce que je voulais n'est pas là : c'est sur ce bouton qu'il faut recliquer.
    pub a_refaire: bool,
    /// Un rangement d'avant l'a emporté avec lui.
    pub emporte: bool,
}

/// Mes rangements en route, et ceux qui se sont retirés sans qu'on l'ait encore dit.
#[derive(Debug, Clone, Default)]
pub struct Rangements {
    en_route: Vec<EnRoute>,
    pub retires: Vec<Retire>,
}

/// Un rangement à retirer : ce qui le défait, et ce qu'il y a à en dire.
pub(super) struct Perime {
    retour: GestePartage,
    pas: LesPas,
    main: Main,
    dit: Retire,
}

/// Ce geste déplace-t-il quelque chose ? Un nœud change de place par un pas, ou par sa case quand sa taille change aussi.
pub(super) fn les_pas(geste: &GestePartage) -> LesPas {
    let mut pas = LesPas::new();
    let mut ajouter = |board: &str, id: &str, (x, y): (f64, f64)| {
        let p = pas.entry((board.into(), id.into())).or_insert((0.0, 0.0));
        *p = (p.0 + x, p.1 + y);
    };
    for e in &geste.editions {
        match e {
            EditionPartagee::Deplacement(d) => {
                for id in (d.images.iter()).chain(&d.annotations).chain(&d.folders) {
                    ajouter(&d.board, id, d.delta);
                }
            }
            EditionPartagee::Telle(Edit::Image { board, slot }) => {
                if let (Some(a), Some(b)) = (&slot.before, &slot.after) {
                    ajouter(board, &a.id, (b.x - a.x, b.y - a.y));
                }
            }
            EditionPartagee::Telle(Edit::Folder { board, slot }) => {
                if let (Some(a), Some(b)) = (&slot.before, &slot.after) {
                    ajouter(board, &a.id, (b.x - a.x, b.y - a.y));
                }
            }
            EditionPartagee::Telle(Edit::Annotation { board, slot }) => {
                let boite = |a: &Option<Box<Annotation>>| a.as_ref().and_then(|a| a.rect());
                if let (Some(a), Some(b), Some(id)) = (
                    boite(&slot.before),
                    boite(&slot.after),
                    slot.before.as_ref().map(|a| a.id()),
                ) {
                    ajouter(board, id, (b.left - a.left, b.top - a.top));
                }
            }
            EditionPartagee::Telle(_) => {}
        }
    }
    pas.retain(|_, p| bouge(*p));
    pas
}

/// Au moins un pas du monde : en dessous, c'est la même place.
fn bouge((x, y): (f64, f64)) -> bool {
    x.abs().max(y.abs()) >= PAS
}

/// Ces deux gestes déplacent-ils les mêmes nœuds, l'un de `sens` fois l'autre ? Ceux qu'un autre a retirés n'y sont plus.
fn les_memes(a: &LesPas, b: &LesPas, sens: f64) -> bool {
    let pareil = |(cle, p): (&(String, String), &(f64, f64))| {
        (b.get(cle)).is_some_and(|q| !bouge((p.0 - sens * q.0, p.1 - sens * q.1)))
    };
    !a.is_empty() && a.iter().all(pareil)
}

impl Rangements {
    /// Mon rangement part sous ce nom.
    pub(super) fn partir(&mut self, lettre: &str, par: (Placeur, Main), geste: &GestePartage) {
        self.en_route.push(EnRoute {
            lettre: lettre.to_string(),
            par,
            pas: les_pas(geste),
            depuis: LesPas::new(),
            defait: false,
        });
    }

    /// Mon `Ctrl+Z` vient de jouer ce pas de ma pile, ou mon `Ctrl+Y` : était-ce un rangement en route ? La pile défait le dernier
    /// d'abord, et refait dans l'autre sens.
    pub(super) fn suivre_la_pile(&mut self, joue: &GestePartage, en_arriere: bool) {
        if self.en_route.is_empty() {
            return;
        }
        let pas = les_pas(joue);
        let sens = if en_arriere { -1.0 } else { 1.0 };
        let est = |r: &&mut EnRoute| r.defait != en_arriere && les_memes(&pas, &r.pas, sens);
        let r = match en_arriere {
            true => self.en_route.iter_mut().rev().find(est),
            false => self.en_route.iter_mut().find(est),
        };
        if let Some(r) = r {
            r.defait = en_arriere;
        }
    }

    /// La lettre d'un autre s'applique avant les miennes.
    pub(super) fn croiser(&mut self, geste: &GestePartage) {
        if self.en_route.is_empty() {
            return;
        }
        for (cle, p) in les_pas(geste) {
            for r in &mut self.en_route {
                if r.pas.contains_key(&cle) {
                    let d = r.depuis.entry(cle.clone()).or_insert((0.0, 0.0));
                    *d = (d.0 + p.0, d.1 + p.1);
                }
            }
        }
    }

    /// Ma lettre repart sous un autre nom.
    pub(super) fn renommer(&mut self, vieux: &str, neuf: &str) {
        for r in self.en_route.iter_mut().filter(|r| r.lettre == vieux) {
            r.lettre = neuf.to_string();
        }
    }

    /// Cette lettre à moi revient numérotée. Était-ce un rangement, et l'a-t-on croisé ? Rend tout ce qui se retire, le dernier
    /// d'abord. `file` : mes lettres en attente, elle comprise ; `poses` : ce que chacune a vraiment fait ici.
    pub(super) fn revenu(
        &mut self,
        lettre: &Arrivee,
        file: &VecDeque<EnAttente>,
        poses: &HashMap<String, GestePartage>,
    ) -> Vec<Perime> {
        let Some(k) = self.en_route.iter().position(|r| r.lettre == lettre.id) else {
            return Vec::new();
        };
        let r = self.en_route.remove(k);
        if !r.depuis.values().any(|p| bouge(*p)) {
            return Vec::new();
        }
        let chaine = self.avec_ceux_d_apres(k, r);
        let a_refaire = a_refaire(&chaine);
        let retour = |r: &EnRoute| {
            let envoye = || file.iter().find(|l| l.0 == r.lettre).map(|l| &l.3);
            // Déjà défait par mon `Ctrl+Z`, il n'y a rien de plus à retirer : la lettre qui le défait est en route.
            let pose = (poses.get(&r.lettre).or_else(envoye)).filter(|_| !r.defait);
            pose.map(GestePartage::inverse).unwrap_or_default()
        };
        (chaine.into_iter().enumerate().rev())
            .map(|(rang, r)| Perime {
                retour: retour(&r),
                dit: Retire {
                    par: r.par.0,
                    main: r.par.1.clone(),
                    rendus: r.pas.keys().cloned().collect(),
                    a_refaire: a_refaire == Some(rang),
                    emporte: rang > 0,
                },
                pas: r.pas,
                main: r.par.1,
            })
            .collect()
    }

    /// Ce rangement, et ceux de rang `k` et plus qui ont lu une place qu'il retire. Déjà défait, il n'en retire aucune.
    fn avec_ceux_d_apres(&mut self, k: usize, premier: EnRoute) -> Vec<EnRoute> {
        let noeuds = |r: &EnRoute| match r.defait {
            true => Vec::new(),
            false => r.pas.keys().cloned().collect(),
        };
        let mut retires: HashSet<(String, String)> = noeuds(&premier).into_iter().collect();
        let mut chaine = vec![premier];
        for r in self.en_route.split_off(k) {
            if r.pas.keys().any(|n| retires.contains(n)) {
                retires.extend(noeuds(&r));
                chaine.push(r);
            } else {
                self.en_route.push(r);
            }
        }
        chaine
    }
}

/// Dans cette chaîne qui se retire, le rang de celui que je voulais voir à l'écran : un « Revenir » annule celui d'avant, et
/// ensemble ils n'ont rien à redire. Une IA n'a pas de bouton.
fn a_refaire(chaine: &[EnRoute]) -> Option<usize> {
    let mut voulus = Vec::new();
    for (rang, r) in chaine.iter().enumerate().filter(|(_, r)| !r.defait) {
        if r.par.0 != Placeur::Revenir || voulus.pop().is_none() {
            voulus.push(rang);
        }
    }
    (voulus.pop()).filter(|rang| chaine[*rang].par.1 == Main::Humain)
}

/// Cette case, si personne n'a changé depuis ce qu'elle rendrait.
fn intacte<T: ParPropriete>(slot: &Slot<T>, liste: &[T], nom: impl Fn(&T) -> String) -> bool {
    let (Some(a), Some(b)) = (&slot.before, &slot.after) else {
        return true;
    };
    let present = liste.iter().find(|e| nom(e) == nom(a));
    present.is_some_and(|p| T::fondre(p, a, b).1.is_empty())
}

/// Le retour, sans les cases qu'on a changées depuis : un cadre retaillé, une flèche raccrochée.
fn sans_ce_qui_a_change(mut retour: GestePartage, projet: &Project) -> GestePartage {
    let tableau = |id: &str| projet.boards.iter().find(|b| b.id == *id);
    retour.editions.retain(|e| match e {
        EditionPartagee::Telle(Edit::Annotation { board, slot }) => {
            tableau(board).is_some_and(|b| intacte(slot, &b.annotations, |a| a.id().to_string()))
        }
        EditionPartagee::Telle(Edit::Image { board, slot }) => {
            tableau(board).is_some_and(|b| intacte(slot, &b.images, |i| i.id.clone()))
        }
        _ => true,
    });
    retour
}

impl Store {
    /// **Mes rangements que la salle vient de mettre après un autre déplacement se retirent**, chacun par une lettre. Ma pile les
    /// oublie : ni `Ctrl+Z` ni `Ctrl+Y` n'y reviennent.
    pub(super) fn retirer_mes_rangements(&mut self, perimes: Vec<Perime>) {
        for perime in perimes {
            let Store {
                partage: Some(p),
                journal,
                project,
                proprietaire,
                appareil,
                ..
            } = self
            else {
                return;
            };
            p.oublier_ce_pas(|g| les_memes(&les_pas(g), &perime.pas, -1.0), true);
            p.oublier_ce_pas(|g| les_memes(&les_pas(g), &perime.pas, 1.0), false);
            let retour = sans_ce_qui_a_change(perime.retour, project);
            let realisee = retour.appliquer(project).realisee;
            if realisee.is_empty() {
                continue;
            }
            let ici = tableaux_d_ici(project, None);
            p.rangements.retires.push(perime.dit);
            let nom = p.envoyer(
                perime.main.clone(),
                realisee.a_partager(project),
                (&ici, (appareil, proprietaire.as_deref())),
            );
            journal.publier_de_la_salle(realisee, perime.main, nom);
            self.settle_navigation();
            self.bump_version();
        }
    }
}

#[cfg(test)]
mod tests;
