//! **Le registre des accès d'un canevas** (REGISTRE-1, fiche 625 § 6) : ce que ses administrateurs ont donné aux IA, et
//! repris. Chacun en tient un ; la salle les joint sans pouvoir les lire.
//!
//! # Il ne fait que grandir
//!
//! Une entrée ne se change ni ne s'efface : elle dit la clé dont elle parle, et ce qui en est décidé. Son nom est l'empreinte
//! de ses octets. Joindre deux registres, c'est tout garder ; l'ordre, les doubles et les retards ne changent donc rien.
//!
//! # Ce qui vaut
//!
//! * **Une clé reprise est morte pour toujours**, quoi qu'un autre ait écrit en même temps. Redonner l'accès donne une clé neuve.
//! * **Un réglage nomme ceux qu'il remplace** : ceux que l'administrateur avait sous les yeux. Il vaut tant qu'aucun autre ne le
//!   remplace. Il en reste un, ou plusieurs si deux administrateurs ont écrit sans se voir : alors une IA n'a que ce que
//!   **chacun** permet. Un réglage de plus ne peut donc que réduire.
//! * Un nom est une empreinte : aucun réglage n'en remplace un écrit après lui, et aucune boucle n'est possible.
//!
//! # Une panne n'élargit jamais
//!
//! Une entrée d'une version plus neuve garde la même tête, sa version puis la clé : on sait donc à quelle IA elle ferme la
//! porte, sans savoir ce qu'elle dit. Si même la clé ne se lit pas, aucune IA n'a rien.

use super::morceaux::{associees, ouvrir_un, sceller_un};
use crate::chiffre::{CLE, NONCE, SCEAU};
use crate::error::CoreResult;
use crate::hash::{hex_of, sha256};
use crate::persist::bytes::{Reader, Writer};
use crate::types::Id;
use std::collections::{BTreeMap, BTreeSet};

/// L'empreinte SHA-256 d'une clé d'accès, ou d'une entrée : son nom.
pub type Empreinte = [u8; 32];

/// La version de ce qui suit la tête. Une entrée d'une autre version ferme l'accès dont elle parle.
const VERSION: u8 = 1;
const REGLE: u8 = 1;
const REPRIS: u8 = 2;

/// **La plus grosse entrée que la salle garde**, scellée (`outils/porte/src/registre.js`).
pub const ENTREE_MAX: usize = 8192;
/// La même, en clair : nonce et sceau ôtés.
const ENTREE_CLAIRE: usize = ENTREE_MAX / 4 * 3 - NONCE - SCEAU;

/// **Une membrane donnée** : la lire, ou y écrire aussi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Permis {
    pub tableau: Id,
    pub membrane: Id,
    pub ecrire: bool,
}

/// **Ce qu'un administrateur a donné à une IA.**
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reglage {
    /// Comment elle s'est présentée à la porte.
    pub client_id: String,
    /// Le nom qu'elle se donne.
    pub nom: String,
    /// L'adresse d'où elle vient, vérifiée.
    pub hote: String,
    /// Quand, en secondes depuis 1970.
    pub depuis: u64,
    pub membranes: Vec<Permis>,
}

/// **Où en est une clé.**
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Etat<'a> {
    /// Personne ne lui a rien donné.
    Inconnue,
    /// Un administrateur l'a reprise : elle ne vaudra plus jamais rien.
    Reprise,
    /// Ce qui la concerne ne se lit pas tout entier ici : elle n'ouvre rien.
    Illisible,
    /// Les réglages qui valent, chacun sous son nom ; elle n'a que ce que **chacun** permet.
    Vaut(Vec<(Empreinte, &'a Reglage)>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Dit {
    Regle {
        reglage: Reglage,
        remplace: Vec<Empreinte>,
    },
    Repris,
    Illisible,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Entree {
    octets: Vec<u8>,
    /// Aucune si même la tête ne se lit pas.
    cle: Option<Empreinte>,
    dit: Dit,
}

/// **Un registre**, tel qu'on le connaît ici.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Registre {
    entrees: BTreeMap<Empreinte, Entree>,
    /// Une entrée est arrivée qu'on n'a pas pu ouvrir : elle reprenait peut-être un accès.
    abime: bool,
}

impl Registre {
    /// **Garde une entrée.** Dit si elle est neuve ici.
    pub fn recevoir(&mut self, octets: Vec<u8>) -> bool {
        let nom = sha256(&octets);
        if self.entrees.contains_key(&nom) {
            return false;
        }
        self.entrees.insert(nom, Entree::lire(octets));
        true
    }

    /// **Une entrée ne s'ouvre pas** : plus aucune IA n'a rien, jusqu'à ce que le registre se relise en entier.
    pub fn abimer(&mut self) {
        self.abime = true;
    }

    /// **Joint un autre registre à celui-ci** : tout se garde.
    pub fn joindre(&mut self, autre: &Registre) {
        for (nom, e) in &autre.entrees {
            self.entrees.entry(*nom).or_insert_with(|| e.clone());
        }
        self.abime |= autre.abime;
    }

    /// Les entrées, telles qu'elles se gardent et s'envoient.
    pub fn entrees(&self) -> impl Iterator<Item = &[u8]> {
        self.entrees.values().map(|e| e.octets.as_slice())
    }

    /// Les clés dont ce registre parle, chacune une fois.
    pub fn cles(&self) -> BTreeSet<Empreinte> {
        self.entrees.values().filter_map(|e| e.cle).collect()
    }

    /// Combien d'entrées parlent de cette clé : ce nombre monte à chaque changement de son accès.
    pub fn changements(&self, cle: &Empreinte) -> usize {
        self.entrees
            .values()
            .filter(|e| e.cle == Some(*cle))
            .count()
    }

    /// **Ce que vaut une clé**, maintenant.
    pub fn etat(&self, cle: &Empreinte) -> Etat<'_> {
        let siennes = || self.entrees.iter().filter(|(_, e)| e.cle == Some(*cle));
        if siennes().any(|(_, e)| e.dit == Dit::Repris) {
            return Etat::Reprise;
        }
        let sans_tete = self.entrees.values().any(|e| e.cle.is_none());
        if self.abime || sans_tete || siennes().any(|(_, e)| e.dit == Dit::Illisible) {
            return Etat::Illisible;
        }
        let regles = || {
            siennes().filter_map(|(nom, e)| match &e.dit {
                Dit::Regle { reglage, remplace } => Some((nom, reglage, remplace)),
                Dit::Repris | Dit::Illisible => None,
            })
        };
        let remplaces: BTreeSet<&Empreinte> = regles().flat_map(|(_, _, r)| r).collect();
        let valent: Vec<_> = regles()
            .filter(|(nom, ..)| !remplaces.contains(nom))
            .map(|(nom, reglage, _)| (*nom, reglage))
            .collect();
        match valent.is_empty() {
            true => Etat::Inconnue,
            false => Etat::Vaut(valent),
        }
    }

    /// **Donne un accès, ou le change.** `vus` : les réglages que l'administrateur avait sous les yeux, et que celui-ci
    /// remplace ; un autre, arrivé entre-temps, garde son mot à dire. Rend l'entrée à envoyer ; rien si la salle la refuserait,
    /// trop grosse, et alors rien n'a changé.
    pub fn regler(
        &mut self,
        cle: &Empreinte,
        reglage: &Reglage,
        vus: &[Empreinte],
    ) -> Option<Vec<u8>> {
        let mut w = tete(cle, REGLE);
        for t in [&reglage.client_id, &reglage.nom, &reglage.hote] {
            w.text(t);
        }
        w.u64(reglage.depuis);
        w.seq(&reglage.membranes, |w, p| {
            w.text(&p.tableau);
            w.text(&p.membrane);
            w.flag(p.ecrire);
        });
        w.seq(vus, |w, nom| w.raw(nom));
        let octets = w.into_bytes();
        if octets.len() > ENTREE_CLAIRE {
            return None;
        }
        self.recevoir(octets.clone());
        Some(octets)
    }

    /// **Reprend un accès**, pour toujours. Rend l'entrée à envoyer.
    pub fn reprendre(&mut self, cle: &Empreinte) -> Vec<u8> {
        let octets = tete(cle, REPRIS).into_bytes();
        self.recevoir(octets.clone());
        octets
    }
}

fn tete(cle: &Empreinte, sorte: u8) -> Writer {
    let mut w = Writer::new();
    w.u8(VERSION);
    w.raw(cle);
    w.u8(sorte);
    w
}

impl Entree {
    fn lire(octets: Vec<u8>) -> Self {
        let mut r = Reader::new(&octets);
        let debut = (|| CoreResult::Ok((r.u8()?, r.digest()?)))().ok();
        let dit = match debut {
            Some((VERSION, _)) => suite(&mut r).unwrap_or(Dit::Illisible),
            _ => Dit::Illisible,
        };
        Self {
            cle: debut.map(|(_, cle)| cle),
            dit,
            octets,
        }
    }
}

/// Ce qui suit la tête ; une sorte inconnue ou des octets de trop ne se lisent pas.
fn suite(r: &mut Reader<'_>) -> Option<Dit> {
    let dit = match r.u8().ok()? {
        REPRIS => Dit::Repris,
        REGLE => regle(r).ok()?,
        _ => return None,
    };
    r.finish().ok()?;
    Some(dit)
}

fn regle(r: &mut Reader<'_>) -> CoreResult<Dit> {
    Ok(Dit::Regle {
        reglage: Reglage {
            client_id: r.text()?,
            nom: r.text()?,
            hote: r.text()?,
            depuis: r.u64()?,
            membranes: r.seq(|r| {
                Ok(Permis {
                    tableau: r.text()?,
                    membrane: r.text()?,
                    ecrire: r.flag()?,
                })
            })?,
        },
        remplace: r.seq(|r| r.digest())?,
    })
}

/// **Le nom sous lequel la salle garde une entrée.** Il se tire aussi de la clé du registre : le relais voit passer les clés des
/// IA, et reconnaîtrait sans cela l'entrée qui en reprend une.
fn nom_pour_la_salle(cle: &[u8; CLE], octets: &[u8]) -> String {
    let mut m = b"glucose/registre/nom".to_vec();
    m.extend_from_slice(cle);
    m.extend_from_slice(octets);
    hex_of(&sha256(&m))
}

/// **Scelle une entrée** pour la salle : son nom, et ce qu'elle garde.
pub fn sceller(
    cle: &[u8; CLE],
    salle: &str,
    octets: &[u8],
    nonce: [u8; NONCE],
) -> (String, String) {
    let nom = nom_pour_la_salle(cle, octets);
    let o = sceller_un(cle, nonce, &associees(salle, &nom), octets);
    (nom, o)
}

/// **Ouvre une entrée** rendue par la salle ; rien si elle est abîmée, d'une autre salle, ou sous un autre nom que le sien : le
/// sceau couvre les deux.
pub fn ouvrir(cle: &[u8; CLE], salle: &str, nom: &str, o: &str) -> Option<Vec<u8>> {
    ouvrir_un(cle, &associees(salle, nom), o)
}
