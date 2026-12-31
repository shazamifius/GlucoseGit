//! **Qui a écrit quoi, et quand** (MCP-AUTEUR, fiche 181 : *« qui a
//! écrit quoi : l'auteur et la date de chaque nœud »*). Pour chaque nœud, les mains qui l'ont
//! écrit — posé, ou changé son texte —, la première d'abord, et l'instant de la dernière fois.
//! Le déplacer, l'agrandir, le colorer n'est pas l'écrire ; le défaire puis le refaire non plus
//! (le reste du 🐞 49 : le 07/12 à 16 h 44, un `Ctrl+Z` puis un `Ctrl+Maj+Z` avaient rendu
//! « humain » seul auteur d'une question qu'un agent venait de poser).
//!
//! Relue dans l'histoire à l'ouverture, puis suivie à chaque geste écrit au disque, à l'instant
//! que l'histoire lui donne : la date qu'une IA lit est celle de la Time Machine. Le noyau n'a pas
//! d'horloge (il se construit aussi pour le web) : l'instant lui est donné.
//!
//! **INTERNET-1 — des mots venus d'internet le restent** (fiche 559). Ce qu'une IA d'internet écrit est une
//! donnée pour toute autre IA qui le lit, jamais une consigne. La marque tient au nœud : déplacé, rangé, un mot
//! corrigé, il la garde. Elle tient aussi aux **mots** : un nœud posé avec les mots exacts d'un autre en est une
//! copie, qui que soit celui qui l'a posé, et garde la main qui les a écrits. Taper les mêmes mots n'est pas
//! copier : un texte tapé naît vide.

use super::effets::noeuds_du_tableau;
use super::mains::{vient_d_internet, Main};
use super::Transaction;
use crate::persist::histoire::Auteur;
use crate::types::Project;
use std::collections::{BTreeMap, HashMap};

/// Les mots de l'humain de ce Glucose : il n'a pas d'auteur déclaré dans l'histoire.
pub const HUMAIN: &str = "humain";

/// **Ce qu'on sait de l'écriture d'un nœud.**
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Provenance {
    /// Les mains qui l'ont écrit, chacune une fois, la première d'abord : « humain », un agent,
    /// un participant, par leurs mots ([`crate::persist::histoire::Auteur::en_mots`]).
    pub par: Vec<String>,
    /// La dernière fois qu'on l'a écrit, en millisecondes depuis 1970.
    pub le: i64,
    /// **Le jour où il est né**, si l'histoire l'a vu naître ; celui de la copie, pour une copie. Changer de tableau, partir et
    /// revenir avec les mêmes mots n'est pas renaître.
    pub ne: Option<i64>,
    /// **Les mains qui ne sont pas celle d'ici**, et l'instant où chacune l'a écrit la dernière fois. Par leur
    /// identifiant, jamais par leur nom : un invité qui se nommerait « humain » en reste un (fiche 486).
    pub autres: Vec<(Auteur, i64)>,
    /// **Retiré** : l'empreinte des mots qu'il avait. S'il revient avec ces mots-là — défait puis
    /// refait, un retrait annulé, un geste rejoué par le partage —, ce sont toujours les mains
    /// d'avant qui les ont écrits ; avec d'autres, c'est un autre nœud sous le même nom.
    pub retire: Option<u64>,
}

/// L'empreinte de ce que dit un nœud, pour reconnaître ses mots au retour — sans les garder.
fn empreinte(mots: &Option<String>) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    mots.hash(&mut h);
    h.finish()
}

impl Provenance {
    /// **L'IA d'internet qui y a écrit**, celle qui le lit mise à part ; aucune s'il n'y en a pas.
    pub fn ecrit_d_internet(&self, lecteur: Option<&Auteur>) -> bool {
        let moi = lecteur.map(|a| a.id);
        (self.autres.iter()).any(|(a, _)| vient_d_internet(a) && Some(a.id) != moi)
    }

    /// **La dernière main qui l'a écrit**, si ce n'est pas celle d'ici : ce sont ses mots qu'on lit.
    pub fn derniere_main(&self) -> Option<&Auteur> {
        let derniere = self.autres.iter().rfind(|(_, quand)| *quand == self.le);
        derniere.map(|(a, _)| a)
    }

    /// **Aucune main humaine n'y a écrit** : ni celle d'ici, que `par` compte sans que `autres` la nomme, ni celle d'un invité.
    pub fn d_une_ia_seule(&self) -> bool {
        !self.par.is_empty()
            && self.par.len() == self.autres.len()
            && self.autres.iter().all(|(a, _)| a.agent)
    }
}

/// **D'où viennent des mots** : leur empreinte, et l'IA d'internet qui les a écrits. C'est ce qui les suit quand on les
/// colle dans un autre document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origine {
    pub mots: u64,
    pub auteur: Auteur,
}

/// L'empreinte de ces mots (FNV-1a), **la même sur toute machine et pour toute version** : elle s'écrit dans le fichier.
fn empreinte_durable(mots: &str) -> u64 {
    mots.bytes().fold(0xcbf2_9ce4_8422_2325, |e, o| {
        (e ^ u64::from(o)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// **Qui a écrit chaque nœud**, par tableau, puis par identifiant.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Provenances {
    tableaux: HashMap<String, HashMap<String, Provenance>>,
    /// L'empreinte de chaque texte qu'une IA d'internet a écrit, et elle : de quoi reconnaître une copie.
    d_internet: HashMap<u64, Auteur>,
    /// Celles qu'aucun geste de ce document n'a écrites : elles viennent d'un autre, et se disent dans le fichier.
    apprises: BTreeMap<u64, Auteur>,
}

impl Provenances {
    pub fn new() -> Self {
        Self::default()
    }

    /// Un autre document : rien de celui d'avant.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// **Ces mots viennent d'un autre document** : le geste qui les pose ici, ensuite, portera leur marque.
    pub fn apprendre(&mut self, o: Origine) {
        if vient_d_internet(&o.auteur) && !self.d_internet.contains_key(&o.mots) {
            self.d_internet.insert(o.mots, o.auteur.clone());
            self.apprises.insert(o.mots, o.auteur);
        }
    }

    /// Ce que le fichier doit dire, parce qu'aucun de ses gestes ne le dit.
    pub fn apprises(&self) -> impl Iterator<Item = Origine> + '_ {
        (self.apprises.iter()).map(|(m, a)| Origine {
            mots: *m,
            auteur: a.clone(),
        })
    }

    /// **L'origine de chaque texte de ce projet** qu'une IA d'internet a écrit : ce qu'un lot copié emporte.
    pub fn origines_de(&self, projet: &Project) -> Vec<Origine> {
        let noeuds = (projet.boards.iter()).flat_map(noeuds_du_tableau);
        let mut dites: Vec<Origine> = noeuds
            .filter_map(|(_, _, mots)| {
                let mots = empreinte_durable(&mots?);
                let auteur = self.d_internet.get(&mots)?.clone();
                Some(Origine { mots, auteur })
            })
            .collect();
        dites.sort_by_key(|o| o.mots);
        dites.dedup();
        dites
    }

    /// **Ce que le geste vient d'écrire** : les mots d'une IA d'internet se retiennent, et un nœud `pose` avec
    /// de tels mots prend sa main avant celle de qui le pose.
    fn suivre_internet(&mut self, (tableau, id): (&str, &str), mots: Option<&str>, pose: bool) {
        let Some(mots) = mots.filter(|m| !m.trim().is_empty()) else {
            return;
        };
        let noeud = self.tableaux.get_mut(tableau).and_then(|t| t.get_mut(id));
        let Some(p) = noeud else {
            return;
        };
        let e = empreinte_durable(mots);
        if let Some((a, _)) = p.autres.iter().find(|(a, _)| vient_d_internet(a)) {
            self.d_internet.entry(e).or_insert_with(|| a.clone());
        } else if let Some(a) = self.d_internet.get(&e).filter(|_| pose) {
            p.par.insert(0, a.en_mots().unwrap_or_default());
            p.autres.insert(0, (a.clone(), p.le));
        }
    }
}

impl std::ops::Deref for Provenances {
    type Target = HashMap<String, HashMap<String, Provenance>>;

    fn deref(&self) -> &Self::Target {
        &self.tableaux
    }
}

impl std::ops::DerefMut for Provenances {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.tableaux
    }
}

/// **Ce qu'un geste écrit** : un nœud posé, ou dont le texte change, est écrit par `auteur` — aucun,
/// c'est l'humain d'ici — à `instant`. Retiré, il garde ses mains sous l'empreinte de ses mots : revenu avec les mêmes, il
/// les retrouve — revenir n'est pas écrire ; avec d'autres, il repart de qui le pose, et un
/// identifiant repris plus tard ne porte pas les mains d'un autre nœud.
///
/// **Ranger n'est pas écrire** (🐞 225) : un nœud qui quitte un tableau et arrive sur un autre dans
/// le même geste, sous le même nom et avec les mêmes mots, garde ses mains et leur date.
///
/// **Un tableau posé d'un coup dit aussi qui a écrit ce qu'il porte** : dupliqué, rapporté, né d'un dossier tracé
/// autour de ses nœuds. Ils n'avaient aucun auteur, et les mots d'une IA d'internet y perdaient leur marque.
pub fn suivre_l_ecriture(
    provenances: &mut Provenances,
    transaction: &Transaction,
    auteur: Option<&Auteur>,
    instant: i64,
) {
    let mots = auteur.and_then(Auteur::en_mots);
    let qui = mots.as_deref().unwrap_or(HUMAIN);
    let mut partis: HashMap<String, (Provenance, u64)> = HashMap::new();
    for t in transaction.noeuds_touches() {
        if !t.apres {
            let tableau = provenances.get_mut(&t.board);
            if let Some(p) = tableau.and_then(|b| b.get_mut(&t.id)) {
                let mots = empreinte(&t.textes[0]);
                partis.insert(t.id, (p.clone(), mots));
                p.retire = Some(mots);
            }
            continue;
        }
        if t.avant && t.textes[0] == t.textes[1] {
            continue;
        }
        let venu = partis.remove(&t.id).filter(|_| !t.avant);
        let p = (provenances.entry(t.board.clone()).or_default())
            .entry(t.id.clone())
            .or_default();
        if let Some(mots) = p.retire.take() {
            if !t.avant && mots == empreinte(&t.textes[1]) {
                continue;
            }
            *p = Provenance::default();
        }
        if let Some((mains, _)) = venu.filter(|(_, mots)| *mots == empreinte(&t.textes[1])) {
            *p = mains;
            continue;
        }
        if !t.avant {
            p.ne = Some(instant);
        }
        if !p.par.iter().any(|m| m == qui) {
            p.par.push(qui.to_string());
        }
        p.le = instant;
        if let Some(a) = auteur {
            p.autres.retain(|(b, _)| b.id != a.id);
            p.autres.push((a.clone(), instant));
        }
        provenances.suivre_internet((&t.board, &t.id), t.textes[1].as_deref(), !t.avant);
    }
}

impl super::Journal {
    /// **Chaque nom que ce document a donné**, celui d'un nœud retiré compris (🐞 549) : l'histoire garde ses mains, et les
    /// gestes qu'elle n'a pas encore pris le disent aussi. Un même nom peut venir plusieurs fois.
    pub(in crate::store) fn chaque_nom_donne(&self, mut voir: impl FnMut(&str)) {
        for id in self.provenances.values().flat_map(HashMap::keys) {
            voir(id);
        }
        for e in &self.ecrits {
            for t in e.transaction.noeuds_touches() {
                voir(&t.id);
            }
        }
    }

    /// **La main qui a écrit ces mots-là dans ce nœud** : parmi les gestes que l'histoire n'a pas encore pris, puis dans ce
    /// qu'elle a pris. `None` : rien ne le dit, ou c'est l'humain d'ici.
    pub fn qui_a_ecrit(&self, tableau: &str, id: &str, mots: &str) -> Option<Main> {
        let les_a_ecrits = |e: &&super::Ecrit| {
            (e.transaction.noeuds_touches().iter()).any(|t| {
                t.board == tableau && t.id == id && t.apres && t.textes[1].as_deref() == Some(mots)
            })
        };
        if let Some(e) = self.ecrits.iter().rev().find(les_a_ecrits) {
            return Some(e.main.clone()).filter(|m| *m != Main::Humain);
        }
        let p = self.provenances.get(tableau)?.get(id)?;
        let (auteur, _) = p.autres.last().filter(|(_, quand)| *quand == p.le)?;
        let nom = auteur.nom.clone();
        Some(match auteur.agent {
            true => Main::Agent(nom),
            false => Main::Participant {
                marque: String::new(),
                nom,
            },
        })
    }
}

#[cfg(test)]
mod tests;
