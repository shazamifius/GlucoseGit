//! **Les textes se rendent sur un autre fil, l'image les attend jusqu'à son heure** (🐞 423, fiche 621).
//!
//! Le fil qui dessine prévoyait ce que coûterait un texte, et le reportait s'il ne tenait pas. Il le
//! **demande** maintenant, puis attend ce qui arrive jusqu'à l'heure où son image doit partir : ce
//! temps-là, il le dormait. Un texte long ne retient plus l'image ; en retard, il se pose à la suivante.
//!
//! **Chaque image dit tout ce qui lui manque**, dans son ordre : sa liste remplace celle d'avant. Ce que
//! l'écran ne veut plus s'oublie donc de lui-même, et une seule demande attend par texte.
//!
//! Rien ici ne sait ce qu'est un texte : ce qu'on demande, ce qui revient et de quoi le faire sont à
//! l'appelant. La file s'éprouve sans police ni carte graphique.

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
    /// Au-delà, les fils attendent que l'image prenne ce qui est prêt.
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

/// La file des textes, et les fils qui la vident — ou l'image elle-même, là où il n'y en a pas.
pub struct FilDesTextes<D, P> {
    commun: Arc<Commun<D, P>>,
    numero: u64,
    /// Sans autre fil, celui qui attend fait le travail.
    sur_place: Option<Outils<D, P>>,
}

impl<D, P> Drop for FilDesTextes<D, P> {
    fn drop(&mut self) {
        self.commun.ouvrir().fermee = true;
        self.commun.au_travail.notify_all();
    }
}

impl<D: Send + 'static, P: Send + 'static> FilDesTextes<D, P> {
    /// `outils` se joue une fois sur chaque fil. `borne` : ce que les rendus en attente peuvent peser, selon `poids`.
    /// `reveil` : la boucle, quand un texte arrive et qu'aucune image ne l'attend.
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
        let sur_place = (partis.count() == 0).then(|| outils());
        Self {
            commun,
            numero: 0,
            sur_place,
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
            self.numero += 1;
            etat.attendent.push_back((self.numero, d));
        }
        drop(etat);
        self.commun.au_travail.notify_all();
    }

    /// **Le prochain texte rendu**, attendu jusqu'à `heure`. Rien : l'heure est passée, ou plus rien ne viendra.
    ///
    /// Sans autre fil, il se rend ici : l'heure se regarde avant chacun, et `premier` en fait un quoi qu'il arrive —
    /// une scène finit ainsi par se compléter, même quand chaque image est déjà en retard.
    pub fn prendre(&mut self, heure: Instant, premier: bool) -> Option<Rendu<P>> {
        if let Some(outils) = &mut self.sur_place {
            return sur_place(&self.commun, outils, heure, premier);
        }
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

    /// **Il en viendra encore** : l'image qui part n'est pas finie.
    pub fn en_attend(&self) -> bool {
        let etat = self.commun.ouvrir();
        !(etat.attendent.is_empty() && etat.en_main.is_empty() && etat.rendus.is_empty())
    }
}

/// Un texte rendu ici même, s'il en reste et que l'heure le permet.
fn sur_place<D, P>(
    commun: &Commun<D, P>,
    outils: &mut Outils<D, P>,
    heure: Instant,
    mut premier: bool,
) -> Option<Rendu<P>> {
    loop {
        if !premier && Instant::now() >= heure {
            return None;
        }
        premier = false;
        let (numero, d) = commun.ouvrir().attendent.pop_front()?;
        match proteger(outils, &d.travail) {
            Some(pixels) => {
                return Some(Rendu {
                    identite: d.identite,
                    cle: d.cle,
                    numero,
                    pixels,
                })
            }
            None => drop(commun.ouvrir().echoues.insert(d.identite, d.cle)),
        }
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
