//! **Une faute de Glucose n'arrête plus le fil d'écriture** (🐞 286, fiche 545 § 10). Elle l'arrêtait pour de bon : tout ce
//! qu'on lui confiait ensuite se perdait, sous un document qui se croyait enregistré.
//!
//! **Une écriture qui tombe est une écriture refusée.** Le scribe sait déjà ne laisser ni la moitié d'une entrée ni une chaîne
//! avancée d'un pas (🐞 278) : tombé, il revient où il en était, et rejoue une fois. Une faute qui ne se répète pas ne se voit
//! donc pas, et ce qui l'entoure retrouve toujours un fichier d'aplomb.
//! - **Un changement** qui tombe encore garde la tête de sa file, comme devant un disque plein : ceux d'après supposent le
//!   sien. Le témoin dit « pas enregistré », et « Enregistrer sous » écrit ce qu'on voit.
//! - **Une image**, une frappe, un instantané n'arrêtent personne : ils se disent, et la suite passe.
//! - **Un travail long** (alléger, réparer) lâche sa réponse en tombant : qui l'attend l'apprend aussitôt.
//!
//! Entre deux essais, un repos, du simple au double : une faute qui revient toujours n'occupe pas la machine. Une demande
//! (`Ctrl+S`, la croix) le lève.
//!
//! # Tombé pendant que le fichier se remplace
//!
//! Alléger lâche le fichier, le temps d'un renommage. Le scribe tient alors **la copie de l'original**, octet pour octet la
//! même : sa fin, sa chaîne et ses images y restent justes, quoi qu'il arrive. Ce qu'on lui confie attend, et il reprend le
//! fichier par son nom dès qu'il peut — si c'est encore l'ancien ou le neuf, jamais celui d'un autre (🐞 281).

use super::refus::Refus;
use super::{Objets, Plume};
use crate::plateforme::numero;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::atomic::Ordering;

/// Un changement tombe à chaque fois.
pub(crate) const NE_S_ECRIT_PAS: &str =
    "Glucose n'arrive pas à écrire un de tes derniers changements";
/// À qui attendait un travail qui n'a pas abouti : alléger, réparer, changer de nom.
pub const SANS_SUITE: &str = "Glucose n'a pas pu aller au bout ; le document est intact";

/// Ce pas est tombé.
pub(crate) struct Chute;

/// Joue ce pas ; une faute s'y arrête. Ce qu'il tenait est à remettre d'aplomb par qui l'appelle.
pub(crate) fn tenter<T>(pas: impl FnOnce() -> T) -> Result<T, Chute> {
    catch_unwind(AssertUnwindSafe(pas)).map_err(|_| Chute)
}

/// **Le fichier est lâché, le temps d'être remplacé** : de quoi le reconnaître en le reprenant.
pub(super) struct Remplace {
    /// L'ancien fichier, puis le neuf.
    pub numeros: [Option<String>; 2],
    /// Le neuf tant qu'il n'a pas pris sa place.
    pub voisin: PathBuf,
    /// Pourquoi il n'est pas encore repris.
    pub raison: String,
}

impl Remplace {
    pub(super) fn est_a_nous(&self, numero: &Option<String>) -> bool {
        numero.is_some() && self.numeros.contains(numero)
    }
}

impl Plume {
    /// **Joue cette écriture sous un filet** : tombée, rien d'elle ne reste, et elle se rejoue une fois.
    pub(super) fn sous_filet<T>(&mut self, pas: impl Fn(&mut Self) -> T) -> Result<T, Chute> {
        for _ in 0..2 {
            let avant = self.point();
            let neufs = self.attente.neufs.len();
            if let Ok(fait) = tenter(|| pas(self)) {
                return Ok(fait);
            }
            self.revenir_a(avant);
            while self.attente.neufs.len() > neufs {
                if let Some(e) = self.attente.neufs.pop() {
                    self.objets.remove(&e);
                }
            }
        }
        Err(Chute)
    }

    /// Le même, pour une image : celle qui tombe toujours ne s'attend pas, elle se dit.
    pub(super) fn une_image_sous_filet(
        &mut self,
        cle: &str,
        pas: impl Fn(&mut Self) -> Result<(), Refus>,
    ) -> Result<(), Refus> {
        self.sous_filet(pas).unwrap_or_else(|Chute| {
            let dit = format!("image non incorporée, {cle} : Glucose n'arrive pas à l'écrire");
            Err(Refus::Lui(dit))
        })
    }

    /// **La fin du tour, rejouée une fois** si elle tombe.
    pub(super) fn finir_sous_filet(
        &mut self,
        objets: &Objets,
        dire: impl Fn(&str),
        maintenant: bool,
    ) -> Result<(), String> {
        self.attente.tour_tombe = false;
        for _ in 0..2 {
            if let Ok(fait) = tenter(|| self.finir_le_tour(objets, &dire, maintenant)) {
                return fait;
            }
        }
        self.attente.tour_tombe = true;
        self.attente.se_reposer();
        self.tombe.store(true, Ordering::Release);
        if self.attente.c_est_nouveau(2) {
            dire(NE_S_ECRIT_PAS);
        }
        Err(NE_S_ECRIT_PAS.to_string())
    }

    /// **Reprend par son nom le fichier qu'on remplaçait.** Rien à reprendre : tout va bien.
    pub(super) fn rouvrir(&mut self, objets: &Objets) -> Result<(), String> {
        let Some(r) = &self.attente.remplace else {
            return Ok(());
        };
        if self.attente.en_repos() {
            return Err(r.raison.clone());
        }
        // Le renommage n'a pas eu lieu : le neuf ne sert plus, l'original et sa copie ont tout.
        if r.numeros[1].is_some() && numero::de(&r.voisin) == r.numeros[1] {
            let _ = std::fs::remove_file(&r.voisin);
        }
        let fait = tenter(|| self.reprendre(objets));
        let fait = fait.unwrap_or_else(|Chute| Err(SANS_SUITE.to_string()));
        // Pas repris : un autre l'a peut-être (🐞 281).
        let pris = (self.attente.remplace.as_ref())
            .is_some_and(|r| !r.est_a_nous(&numero::de(&self.chemin)));
        self.nom.pris.store(pris, Ordering::Release);
        let fait = fait.map_err(|e| if pris { self.dire_l_autre() } else { e });
        if let (Err(e), Some(r)) = (&fait, &mut self.attente.remplace) {
            r.raison.clone_from(e);
            self.attente.se_reposer();
        }
        fait
    }
}

/// **Les épreuves seules** : où tomber.
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lieu {
    /// Avant d'écrire une entrée, au milieu de ses octets, une fois écrite.
    Avant,
    Milieu,
    Apres,
    /// Entre une image et le lien qui la nomme.
    Lien,
    Frappe,
    Abri,
    /// À la fin d'un tour, et dans le retour en arrière.
    Tour,
    Retour,
    /// Autour du renommage qui remplace le fichier ; en le relisant.
    AvantLeNom,
    ApresLeNom,
    Relu,
    /// Entre deux morceaux d'une réparation défaite.
    EnTete,
    /// Une fois sous son nouveau nom.
    Ailleurs,
    /// En écrivant tout ce qu'on voit.
    Base,
}

#[cfg(test)]
thread_local! {
    /// Où tomber, et combien de fois encore.
    static CHUTES: std::cell::RefCell<Vec<(Lieu, usize)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Ce fil tombera là, tant de fois ; zéro : plus jamais.
#[cfg(test)]
pub fn preparer(ici: Lieu, fois: usize) {
    CHUTES.with_borrow_mut(|c| {
        c.retain(|(ou, _)| *ou != ici);
        c.push((ici, fois));
    });
}

/// Sans crochet de panique : l'épreuve ne remplit pas la sortie.
#[cfg(test)]
pub fn tomber_a(ici: Lieu) {
    let tombe = CHUTES.with_borrow_mut(|c| {
        let ici = c.iter_mut().find(|(ou, n)| *ou == ici && *n > 0);
        ici.map(|(_, n)| *n -= 1).is_some()
    });
    if tombe {
        std::panic::resume_unwind(Box::new("une chute, en épreuve"));
    }
}
