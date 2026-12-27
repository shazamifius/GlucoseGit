//! **Un décodage ne commence que s'il tient dans ce que la machine laisse** (MEMOIRE-3,
//! fiche 66).
//!
//! # Ce qui n'était borné par rien
//!
//! Le magasin borne ce qu'il **garde** : la moitié de ce que le système laisse, relu à chaque
//! image (ADAPT-1). Mais un décodage prend sa mémoire **avant** d'entrer au magasin, et l'atelier
//! en lançait autant que la machine a de cœurs moins un — sept sur un téléphone. Sept photos de
//! cinquante mégapixels demandaient ensemble plus de trois gigaoctets, sans regarder ce qui
//! restait. Un téléphone qui manque de mémoire ne tue pas l'application qu'on regarde : il
//! compresse, il ralentit, puis il se fige — le récit exact du 13/10, à prouver par le
//! téléphone.
//!
//! # La règle, et pourquoi elle n'a pas de nombre
//!
//! Celle du cache, appliquée à ce qui est en vol : l'ensemble des décodages en cours ne prend
//! jamais plus que la moitié de ce que la machine laisse **maintenant**
//! ([`Memoire::part_pour_un_cache`]). Un décodage qui ne tient pas attend qu'un autre finisse —
//! le rendu, lui, n'attend jamais (DECODE-1). Et un décodage **seul** passe toujours : sinon une
//! image plus grande que la moitié de ce qui reste ne viendrait jamais.
//!
//! Ce que la machine laisse se relit à chaque question, et compte déjà ce que les décodages en
//! vol ont pris : la règle est donc prudente — elle compte deux fois ce qui est déjà alloué. Sur
//! un ordinateur qui a vingt gigaoctets de libres, elle ne retient rien ; sur un téléphone
//! serré, les grandes photos passent une à une.
//!
//! # Ce que la machine entière ne tiendrait pas
//!
//! Seul, un décodage passait toujours — même celui dont l'en-tête annonce quarante gigaoctets
//! sur une machine qui en a quatre. Le fuzz l'a montré le 17/12 (fiche 393) : un JPEG progressif
//! de 510 octets, son en-tête forgé à 65 399 × 65 279 pixels, faisait demander 8,5 Go d'un coup
//! au décodeur ; là où le système le refuse (Windows, qui ne promet pas plus qu'il n'a), une
//! allocation refusée arrête le processus. **Un décodage dont le pic dépasse toute la mémoire
//! de la machine est désormais refusé** : même seul, il ne tiendrait pas. Le seuil n'est pas un
//! nombre : c'est la machine (`Memoire::totale`, pas ce qui est libre — une photo qui tiendrait
//! sur la machine vidée garde sa chance, comme avant).
//!
//! # Une photo trop grande commence plus bas
//!
//! Entre ce qui reste et toute la mémoire, seul, un décodage passait encore — et prenait tout : un
//! téléphone de 2,5 Go y gardait 6 Mo (fiche 609). Une photo se lit désormais **au premier étage
//! qui tient** dans la part d'un cache ([`Admission::au_premier_etage`]) : c'est celle du magasin,
//! qui n'aurait pas pu garder davantage. Celle qui ne se lit qu'entière passe tant qu'elle tient
//! dans ce qui reste ; au-delà, elle attend que la mémoire revienne, et l'écran le dit.

use crate::memoire::Memoire;
use std::sync::{Condvar, Mutex, PoisonError};

/// **Ce que les décodages en cours tiendront au plus**, et la porte qui en admet un de plus.
pub struct Admission {
    en_vol: Mutex<u64>,
    libere: Condvar,
    /// Ce que la machine dit d'elle-même : le système pour l'atelier, une valeur choisie pour
    /// une épreuve — la règle se prouve sur des nombres fixés.
    machine: fn() -> Option<Memoire>,
}

/// **Pourquoi une image n'a rien donné.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refus {
    /// Son fichier manque, ou ses octets ne sont pas une image que Glucose lit.
    Illisible,
    /// La machine ne la tiendrait pas : ce qu'elle devrait laisser pour qu'on y revienne.
    TropGrande(u64),
}

/// **Un décodage admis** : ses octets restent comptés tant qu'il vit, et sa fin réveille ceux
/// qui attendent. Il ne sort jamais de [`Admission::pendant`] : le garder le temps exact du
/// travail ne dépend d'aucun nom de variable.
struct Jeton<'a> {
    admission: &'a Admission,
    octets: u64,
}

/// **La porte de tous les ateliers du processus**, qui lit la machine : la mémoire est celle du
/// processus, et deux fenêtres qui décoderaient chacune derrière sa propre porte en prendraient
/// le double.
pub fn de_la_machine() -> &'static Admission {
    static PORTE: std::sync::OnceLock<Admission> = std::sync::OnceLock::new();
    PORTE.get_or_init(|| Admission::avec(Memoire::du_systeme))
}

impl Admission {
    /// Une porte qui lit la machine par `machine`.
    pub fn avec(machine: fn() -> Option<Memoire>) -> Self {
        Self {
            en_vol: Mutex::new(0),
            libere: Condvar::new(),
            machine,
        }
    }

    /// **Fait `travail` une fois admis**, en comptant ses `octets` le temps qu'il dure — ni
    /// plus tôt, ni plus tard. `None`, sans rien faire, si la machine entière ne les tiendrait
    /// pas.
    ///
    /// Sur une machine qui ne dit pas sa mémoire, tout passe : la règle d'avant, qui ne
    /// demandait rien.
    pub fn pendant<T>(&self, octets: u64, travail: impl FnOnce() -> Option<T>) -> Option<T> {
        let _admis = self.entrer(octets)?;
        travail()
    }

    /// Attend que ces octets tiennent, puis les compte jusqu'à la fin du jeton — ou rien, s'ils
    /// dépassent la machine.
    fn entrer(&self, octets: u64) -> Option<Jeton<'_>> {
        if (self.machine)().is_some_and(|m| octets > m.totale) {
            return None;
        }
        let mut en_vol = self.en_vol.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            let tient = *en_vol == 0
                || (self.machine)().is_none_or(|m| *en_vol + octets <= m.part_pour_un_cache());
            if tient {
                *en_vol += octets;
                return Some(Jeton {
                    admission: self,
                    octets,
                });
            }
            en_vol = self
                .libere
                .wait(en_vol)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// **Fait `travail` au premier étage qui tient**, sachant ce que chacun demanderait, du plus
    /// grand au plus petit, et lui dit lequel, et ce qu'il faudrait pour celui d'au-dessus.
    ///
    /// L'étage natif attend, comme partout, que les autres finissent : on ne lit pas en plus petit
    /// pour une affaire de voisins. Seule, l'image prend le premier qui tient dans la part d'un
    /// cache ; à défaut, le dernier s'il tient dans tout ce qui reste.
    pub fn au_premier_etage<T>(
        &self,
        pics: &[u64],
        travail: impl FnOnce(usize, Option<u64>) -> Option<T>,
    ) -> Result<T, Refus> {
        let (rang, _admis) = self.entrer_a(pics)?;
        // Une part est la moitié de ce qui reste.
        let au_dessus = rang.checked_sub(1).map(|r| pics[r].saturating_mul(2));
        travail(rang, au_dessus).ok_or(Refus::Illisible)
    }

    fn entrer_a(&self, pics: &[u64]) -> Result<(usize, Jeton<'_>), Refus> {
        let (Some(&natif), Some(&dernier)) = (pics.first(), pics.last()) else {
            return Err(Refus::Illisible);
        };
        let mut en_vol = self.en_vol.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            let machine = (self.machine)();
            let part = machine.map_or(u64::MAX, |m| m.part_pour_un_cache());
            let rang = if en_vol.saturating_add(natif) <= part {
                Some(0)
            } else if *en_vol > 0 {
                None
            } else if let Some(rang) = pics.iter().position(|&p| p <= part) {
                Some(rang)
            } else if machine.is_none_or(|m| dernier <= m.disponible) {
                Some(pics.len() - 1)
            } else {
                return Err(Refus::TropGrande(dernier));
            };
            if let Some(rang) = rang {
                *en_vol += pics[rang];
                let octets = pics[rang];
                return Ok((
                    rang,
                    Jeton {
                        admission: self,
                        octets,
                    },
                ));
            }
            en_vol = self
                .libere
                .wait(en_vol)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// La machine laisse-t-elle autant, maintenant ? Oui, si elle ne le dit pas.
    pub fn laisse(&self, octets: u64) -> bool {
        (self.machine)().is_none_or(|m| octets <= m.disponible)
    }

    /// Ce que les décodages admis tiennent en ce moment.
    pub fn en_vol(&self) -> u64 {
        *self.en_vol.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Jeton<'_> {
    fn drop(&mut self) {
        let mut en_vol = self
            .admission
            .en_vol
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *en_vol -= self.octets;
        self.admission.libere.notify_all();
    }
}

/// **Ce qu'un décodage tiendra au plus**, en octets : ses octets encodés, sa pyramide entière,
/// et ce que le décodeur garde pour travailler.
///
/// Une borne, et chaque terme dit d'où il vient. La pyramide se somme niveau par niveau,
/// exactement. Le travail du décodeur, au-delà de la pyramide, est **mesuré**
/// (`bench_decodage`, 50 mégapixels, chaque chemin dans son processus) : rien pour un JPEG
/// ordinaire — celui des appareils photo —, 0,8 octet par pixel pour un progressif 4:2:0, 3,8
/// pour un progressif 4:4:4, le plus gourmand. D'où quatre octets par pixel. Ma première borne,
/// tirée du papier (six octets : chaque coefficient sur seize bits), comptait 300 Mo de trop
/// pour cette photo — plus que sa pyramide.
pub fn pic(encodes: u64, (largeur, hauteur): (u32, u32)) -> u64 {
    let pyramide: u64 = (0..)
        .map_while(|rang| super::super::photo::dimensions_au_rang((largeur, hauteur), rang))
        .map(|(l, h)| (u64::from(l) * u64::from(h)).saturating_mul(4))
        .fold(0, u64::saturating_add);
    // Saturé : un en-tête de 2³¹ × 2³¹ pixels dépasserait les 64 bits — il dépasse surtout
    // toute machine, et la porte le refuse.
    let travail = (u64::from(largeur) * u64::from(hauteur)).saturating_mul(4);
    encodes.saturating_add(pyramide).saturating_add(travail)
}

/// **Ce JPEG a-t-il de quoi remplir sa taille ?** Chaque carré de huit points sur huit y prend au moins un bit. En deçà, le fichier
/// est abîmé, ou presque rien n'en est arrivé : ses points ne se réservent pas. Coupée au milieu, une vraie photo en a encore bien
/// plus, et montre ce qu'elle a.
///
/// Le codage arithmétique, rare, descend sous le bit par carré : ses marqueurs (T.81, tableau B.1) l'en dispensent.
pub fn porte_ses_carres(octets: &[u8], (largeur, hauteur): (u32, u32)) -> bool {
    let carres = u64::from(largeur.div_ceil(8)) * u64::from(hauteur.div_ceil(8));
    let arithmetique = |paire: &[u8]| matches!(paire, [0xFF, 0xC9..=0xCB | 0xCD..=0xCF]);
    octets.len() as u64 * 8 >= carres || octets.windows(2).any(arithmetique)
}

#[cfg(test)]
mod tests;
