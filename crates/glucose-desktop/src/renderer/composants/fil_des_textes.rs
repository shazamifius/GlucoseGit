//! **Les textes se rendent sur un autre fil, l'image les attend jusqu'à son heure** (🐞 423, fiche 621).
//!
//! Le fil qui dessine prévoyait ce que coûterait un texte, et le reportait s'il ne tenait pas. Il le
//! **demande** maintenant, puis attend ce qui arrive jusqu'à l'heure où son image doit partir : ce
//! temps-là, il le dormait. Un texte long ne retient plus l'image ; en retard, il se pose à la suivante.
//!
//! **Chaque image dit tout ce qui lui manque**, dans son ordre : sa liste remplace celle d'avant. Ce que
//! l'écran ne veut plus s'oublie donc de lui-même, et une seule demande attend par texte.
//!
//! **Sans autre fil** — le navigateur, une machine à un cœur — la même boucle : celui qui attend un texte le rend.
//!
//! Rien ici ne sait ce qu'est un texte : ce qu'on demande, ce qui revient et de quoi le faire sont à
//! l'appelant. La file s'éprouve sans police ni carte graphique.

pub mod outils;

use crate::plateforme::Reveil;
use std::collections::{HashMap, VecDeque};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

/// Un texte à rendre : qui il est, ce qu'il doit montrer, et de quoi le faire.
#[derive(Debug, Clone)]
pub struct Demande<D> {
    pub identite: String,
    pub cle: String,
    pub travail: D,
}

/// Un texte rendu. **Le plus grand numéro est le plus neuf** : un ancien ne remplace jamais ce qui l'est plus que lui.
#[derive(Debug)]
pub struct Rendu<P> {
    pub identite: String,
    pub cle: String,
    pub numero: u64,
    pub pixels: P,
}

/// Ce que l'image et les fils se partagent.
struct Etat<D, P> {
    attendent: VecDeque<(u64, Demande<D>)>,
    /// Ce que chaque fil tient en ce moment.
    en_main: Vec<(String, String)>,
    rendus: VecDeque<Rendu<P>>,
    /// Ce que pèsent les rendus que l'image n'a pas encore pris.
    octets: usize,
    /// **Ce qui n'a pas pu se rendre**, sous cette clé : redemandé à chaque image, il échouerait sans fin.
    echoues: HashMap<String, String>,
    /// L'image attend en ce moment : la réveiller serait la réveiller deux fois.
    attendue: bool,
    /// La boucle est déjà prévenue qu'un texte l'attend.
    prevenue: bool,
    fermee: bool,
}

struct Commun<D, P> {
    etat: Mutex<Etat<D, P>>,
    /// Il y a de quoi faire, ou de la place pour le garder.
    au_travail: Condvar,
    /// Un texte est rendu, ou n'a pas pu l'être.
    a_poser: Condvar,
    /// Au-delà, les fils attendent que l'image prenne ce qui est prêt. Un texte se pèse une fois rendu : elle peut être dépassée
    /// d'un texte par fil.
    borne: usize,
    poids: fn(&P) -> usize,
    reveil: Option<Reveil>,
}

impl<D, P> Commun<D, P> {
    /// Un fil tombé en tenant la file ne la rend pas fausse : chaque geste la laisse entière.
    fn ouvrir(&self) -> MutexGuard<'_, Etat<D, P>> {
        self.etat.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Range ce qui vient d'être fait, et le dit à qui l'attend.
    fn rendre(&self, numero: u64, (identite, cle): (String, String), pixels: Option<P>) {
        let mut etat = self.ouvrir();
        etat.en_main.retain(|(i, c)| (i, c) != (&identite, &cle));
        let prevenir = match pixels {
            Some(pixels) => {
                etat.octets += (self.poids)(&pixels);
                etat.rendus.push_back(Rendu {
                    identite,
                    cle,
                    numero,
                    pixels,
                });
                !etat.attendue && !std::mem::replace(&mut etat.prevenue, true)
            }
            None => {
                etat.echoues.insert(identite, cle);
                false
            }
        };
        drop(etat);
        self.a_poser.notify_all();
        if let Some(reveil) = self.reveil.as_ref().filter(|_| prevenir) {
            reveil();
        }
    }
}

/// De quoi rendre un texte, propre à un fil : ses polices, ses lettres déjà dessinées.
type Outils<D, P> = Box<dyn FnMut(&D) -> Option<P>>;

/// La file des textes, et les fils qui la vident.
pub struct FilDesTextes<D, P> {
    commun: Arc<Commun<D, P>>,
    /// Aucun fil n'a pu partir : celui qui attend rend lui-même.
    ici: Option<Outils<D, P>>,
    numero: u64,
}

impl<D, P> Drop for FilDesTextes<D, P> {
    fn drop(&mut self) {
        self.commun.ouvrir().fermee = true;
        self.commun.au_travail.notify_all();
    }
}

impl<D: Send + 'static, P: Send + 'static> FilDesTextes<D, P> {
    /// `outils` se joue une fois sur chaque fil. `borne` : ce que les rendus en attente peuvent peser, selon `poids`.
    /// `reveil` : la boucle, quand un texte arrive et qu'aucune image ne l'attend. Sans
    /// un seul fil, celui qui prend un texte le rend.
    pub fn nouveau(
        fils: usize,
        outils: impl Fn() -> Outils<D, P> + Send + Sync + 'static,
        (borne, poids): (usize, fn(&P) -> usize),
        reveil: Option<Reveil>,
    ) -> Self {
        let commun = Arc::new(Commun {
            etat: Mutex::new(Etat {
                attendent: VecDeque::new(),
                en_main: Vec::new(),
                rendus: VecDeque::new(),
                octets: 0,
                echoues: HashMap::new(),
                attendue: false,
                prevenue: false,
                fermee: false,
            }),
            au_travail: Condvar::new(),
            a_poser: Condvar::new(),
            borne,
            poids,
            reveil,
        });
        let outils = Arc::new(outils);
        let partis = (0..fils).filter(|_| {
            let (commun, outils) = (Arc::clone(&commun), Arc::clone(&outils));
            let fil = std::thread::Builder::new().name("textes".into());
            fil.spawn(move || travailler(&commun, outils())).is_ok()
        });
        let ici = (partis.count() == 0).then(|| outils());
        Self {
            commun,
            ici,
            numero: 0,
        }
    }

    /// **Tout ce qui manque à cette image**, dans son ordre. Ce qu'un fil tient déjà, ce qui attend d'être posé et ce qui
    /// n'a pas pu se rendre ne se redemandent pas.
    pub fn demander(&mut self, manquent: impl IntoIterator<Item = Demande<D>>) {
        let mut etat = self.commun.ouvrir();
        etat.attendent.clear();
        for d in manquent {
            let deja = (etat
                .en_main
                .iter()
                .any(|(i, c)| (i, c) == (&d.identite, &d.cle)))
                || (etat.rendus.iter()).any(|r| (&r.identite, &r.cle) == (&d.identite, &d.cle));
            if deja {
                continue;
            }
            match etat.echoues.get(&d.identite) {
                Some(cle) if *cle == d.cle => continue,
                Some(_) => drop(etat.echoues.remove(&d.identite)),
                None => {}
            }
            let numero = self.numero + 1;
            self.numero = numero;
            etat.attendent.push_back((numero, d));
        }
        drop(etat);
        self.commun.au_travail.notify_all();
    }

    /// **Le prochain texte rendu**, attendu jusqu'à `heure`. Rien : l'heure est passée, ou plus rien ne viendra. Ce qui est déjà
    /// prêt se donne toujours. Sans autre fil, **un** texte se rend ici, l'heure passée ou non : c'est à l'appelant de la regarder.
    pub fn prendre(&mut self, heure: Instant) -> Option<Rendu<P>> {
        let commun = &self.commun;
        let mut etat = commun.ouvrir();
        etat.prevenue = false;
        loop {
            if let Some(rendu) = etat.rendus.pop_front() {
                etat.octets -= (commun.poids)(&rendu.pixels);
                drop(etat);
                commun.au_travail.notify_all();
                return Some(rendu);
            }
            if let Some(outils) = &mut self.ici {
                let (numero, d) = etat.attendent.pop_front()?;
                drop(etat);
                if let Some(pixels) = proteger(outils, &d.travail) {
                    return Some(Rendu {
                        identite: d.identite,
                        cle: d.cle,
                        numero,
                        pixels,
                    });
                }
                etat = commun.ouvrir();
                etat.echoues.insert(d.identite, d.cle);
                return None;
            }
            let reste = heure.saturating_duration_since(Instant::now());
            if reste.is_zero() || (etat.attendent.is_empty() && etat.en_main.is_empty()) {
                return None;
            }
            etat.attendue = true;
            let attente = commun.a_poser.wait_timeout(etat, reste);
            etat = attente.unwrap_or_else(PoisonError::into_inner).0;
            etat.attendue = false;
        }
    }

    /// Un numéro neuf, pour un texte rendu ailleurs qu'ici : plus neuf que tout ce qui est demandé.
    pub fn numeroter(&mut self) -> u64 {
        self.numero += 1;
        self.numero
    }

    /// **Ce texte n'a pas pu se rendre**, sous cette clé : le redemander ne servirait à rien.
    pub fn refuse(&self, identite: &str, cle: &str) -> bool {
        let etat = self.commun.ouvrir();
        etat.echoues.get(identite).is_some_and(|c| c == cle)
    }

    /// **Un échec s'oublie avec son texte** : effacé, ou sorti de l'écran, il ne se retient plus. Revenu, il s'essaie une fois.
    pub fn oublier_les_echecs_sauf(&mut self, voulu: impl Fn(&str) -> bool) {
        (self.commun.ouvrir().echoues).retain(|identite, _| voulu(identite));
    }

    /// **Combien de textes sont prêts** : une image les montrerait.
    pub fn prets(&self) -> usize {
        self.commun.ouvrir().rendus.len()
    }

    /// Personne d'autre ne rend : ce qui manque attend qu'une image le prenne.
    pub fn est_ici(&self) -> bool {
        self.ici.is_some()
    }

    /// Il en viendra encore, prêt ou pas.
    #[cfg(test)]
    fn en_attend(&self) -> bool {
        let etat = self.commun.ouvrir();
        !(etat.attendent.is_empty() && etat.en_main.is_empty() && etat.rendus.is_empty())
    }
}

/// **Un texte dont le rendu tombe ne tue pas le fil** : il n'aura pas de pixels, et les suivants se rendent.
fn proteger<D, P>(outils: &mut Outils<D, P>, travail: &D) -> Option<P> {
    catch_unwind(AssertUnwindSafe(|| outils(travail)))
        .ok()
        .flatten()
}

/// La vie d'un fil : prendre le premier de la liste, le rendre, le dire.
fn travailler<D, P>(commun: &Commun<D, P>, mut outils: Outils<D, P>) {
    loop {
        let mut etat = commun.ouvrir();
        let (numero, d) = loop {
            if etat.fermee {
                return;
            }
            let pris = (etat.octets < commun.borne)
                .then(|| etat.attendent.pop_front())
                .flatten();
            if let Some(pris) = pris {
                break pris;
            }
            let attente = commun.au_travail.wait(etat);
            etat = attente.unwrap_or_else(PoisonError::into_inner);
        };
        let nom = (d.identite, d.cle);
        etat.en_main.push(nom.clone());
        drop(etat);
        let pixels = proteger(&mut outils, &d.travail);
        commun.rendre(numero, nom, pixels);
    }
}

#[cfg(test)]
mod tests;
