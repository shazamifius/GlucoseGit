//! **Un rangement ne vaut que pour ce qu'il a lu** (RANGER-A-DEUX, 🐞 380). Deux « Ranger » au même moment : un déplacement voyage
//! comme un pas, les deux pas s'ajoutaient, et la discussion rangée se retrouvait éparpillée, chez tous.
//!
//! **La règle** : ma lettre revient numérotée. Si celles que la salle a mises avant elle ont déplacé un nœud que mon rangement
//! déplace, il part d'une place qui n'est plus la bonne : il se retire, tout entier. À trois, le premier numéroté reste.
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
use crate::store::journal::{Edit, Main, Slot};
use crate::store::Store;
use crate::types::{Annotation, Project};
use std::collections::{HashMap, VecDeque};

/// De combien chaque nœud a bougé, par son tableau et son nom.
type LesPas = HashMap<(String, String), (f64, f64)>;

/// Un de mes rangements, parti et pas encore numéroté.
#[derive(Debug, Clone)]
struct EnRoute {
    lettre: String,
    pas: LesPas,
    /// Ce que les lettres d'avant la mienne ont fait à ces nœuds, depuis.
    depuis: LesPas,
}

/// Mes rangements en route, et ce qu'il reste à dire de ceux qui se sont retirés.
#[derive(Debug, Clone, Default)]
pub struct Rangements {
    en_route: Vec<EnRoute>,
    /// Les nœuds qu'un rangement retiré vient de rendre : l'écrit qui le défait les nomme.
    pub rendus: Vec<String>,
    /// Un de ceux-là était de ma main, pas d'une IA.
    pub de_ma_main: bool,
}

/// Un rangement à retirer : ce qui le défait, et qui l'avait fait.
pub(super) struct Perime {
    retour: GestePartage,
    pas: LesPas,
    main: Main,
}

/// Ce geste déplace-t-il quelque chose ? Un nœud change de place par un pas, ou par sa case quand sa taille change aussi.
fn les_pas(geste: &GestePartage) -> LesPas {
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
    pub(super) fn partir(&mut self, lettre: &str, geste: &GestePartage) {
        self.en_route.push(EnRoute {
            lettre: lettre.to_string(),
            pas: les_pas(geste),
            depuis: LesPas::new(),
        });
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

    /// Cette lettre à moi revient numérotée. Était-ce un rangement, et l'a-t-on croisé ? `file` : mes lettres en attente, elle
    /// comprise ; `pose` : ce qu'elle a vraiment fait ici.
    ///
    /// Déjà défait par mon `Ctrl+Z`, il n'y a rien de plus à retirer : la lettre qui le défait est en route.
    pub(super) fn revenu(
        &mut self,
        lettre: &Arrivee,
        file: &VecDeque<EnAttente>,
        pose: Option<&GestePartage>,
    ) -> Option<Perime> {
        let k = self.en_route.iter().position(|r| r.lettre == lettre.id)?;
        let r = self.en_route.remove(k);
        if !r.depuis.values().any(|p| bouge(*p)) {
            return None;
        }
        let (mut defaits, mut refaits) = (0, 0);
        for part in file.iter().skip_while(|l| l.0 != lettre.id).skip(1) {
            let pas = les_pas(&part.3);
            defaits += usize::from(les_memes(&pas, &r.pas, -1.0));
            refaits += usize::from(les_memes(&pas, &r.pas, 1.0));
        }
        let main = file.iter().find(|l| l.0 == lettre.id)?.1.clone();
        let retour = match defaits > refaits {
            true => GestePartage::default(),
            false => pose.unwrap_or(&lettre.geste).inverse(),
        };
        Some(Perime {
            retour,
            pas: r.pas,
            main,
        })
    }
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
            p.rangements.de_ma_main |= perime.main == Main::Humain;
            (p.rangements.rendus).extend(perime.pas.into_keys().map(|(_, id)| id));
            let nom = p.envoyer(
                perime.main.clone(),
                realisee.a_partager(project),
                (&ici, (appareil, proprietaire.as_deref())),
            );
            journal.publier_tel(realisee, perime.main, nom);
            self.settle_navigation();
            self.bump_version();
        }
    }
}

#[cfg(test)]
#[path = "../participation_rangements_tests.rs"]
mod tests;
