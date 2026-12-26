//! **MAIN-1 — qui fait un geste, et ce qu'il prend aux agents** (fiche 108) : la main de chaque
//! transaction, la provenance des nœuds, et ce qu'un geste de l'humain reprend — où le journal des
//! rectifications regarde (RECTIF-1, fiche 110). Extrait du journal, qui passait ses six cents
//! lignes.

use super::{Edit, Slot, Transaction};
use crate::persist::histoire::Auteur;
use crate::store::mettre_en_ordre::retourner;
use crate::types::Annotation;
use std::collections::HashSet;

/// **Qui fait un geste** (MAIN-1) : l'humain devant Glucose, ou un agent — sous le nom que son
/// client se donne, déclaré et jamais vérifié, comme la question « Autoriser » le montre.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub enum Main {
    #[default]
    Humain,
    Agent(String),
    /// **Un autre humain d'un canevas partagé** (CLIENT-1, fiche 117) : sa marque (ID-2) et le nom
    /// qu'il se donne. Ce n'est pas « l'humain » de ce Glucose — son geste ne se défait pas par
    /// `Ctrl+Z` ici, et ne rectifie pas l'IA à sa place — ni un agent : l'IA de Glucose ne juge pas
    /// ses flèches (demande du 12/11/2026, qui vaut pour tout humain).
    Participant {
        marque: String,
        nom: String,
    },
}

impl Main {
    /// Une IA, sous le nom que son client se donne.
    pub fn est_un_agent(&self) -> bool {
        matches!(self, Self::Agent(_))
    }
}

/// **Le nom dont signe une IA d'internet** : celui qu'elle se donne, puis l'adresse que Glucose a vérifiée,
/// « Claude (claude.ai) » (PUBLIQUE-1). Cette fin, c'est la porte qui l'écrit : elle dit par où le geste est
/// entré, et suit le nom partout où il va — l'histoire, la salle d'un canevas partagé — sans un champ de plus.
pub fn signer_d_internet(nom: &str, hote: &str) -> String {
    format!("{nom} ({hote})")
}

/// **L'adresse que Glucose a vérifiée**, dans la signature d'une IA d'internet ; rien si la porte n'est pas la sienne.
pub fn adresse_verifiee(signature: &str) -> Option<&str> {
    let (_, hote) = signature.strip_suffix(')')?.rsplit_once(" (")?;
    let d_un_hote = |c: char| c.is_ascii_alphanumeric() || "-._:[]".contains(c);
    hote.chars().all(d_un_hote).then_some(hote)
}

/// La porte d'où vient ce nom est-elle celle d'internet ?
fn signe_d_internet(nom: &str) -> bool {
    adresse_verifiee(nom).is_some()
}

/// **Cet auteur est-il une IA d'internet ?** (INTERNET-1)
pub fn vient_d_internet(auteur: &Auteur) -> bool {
    auteur.agent && signe_d_internet(&auteur.nom)
}

/// **Le nom d'un programme de cet ordinateur** : celui qu'il se donne — sauf la fin que seule la porte
/// d'internet écrit, qui ne dirait pas d'où il vient.
pub fn nom_d_un_programme_d_ici(declare: &str) -> String {
    match signe_d_internet(declare) {
        true => declare.replace(" (", " [").replace(')', "]"),
        false => declare.to_string(),
    }
}

/// **Ce qu'un geste change à la provenance des nœuds** (MAIN-1) : une annotation qu'un agent pose
/// est à lui ; celle que l'humain pose, change ou retire devient sienne ; une annotation retirée
/// n'est plus à personne. Un agent qui change ce que l'humain a fait ne le lui prend pas.
///
/// **Une flèche qui suit ses nœuds ne change pas de main** (fiche 593) : déplacer n'est pas écrire. « Ranger » la retourne, et
/// ses points de passage suivent ; ce qu'elle relie, sa relation et ses mots sont les mêmes. Seule la main qui la prend, elle,
/// en fait un jugement.
///
/// Rend **ce que l'humain vient de reprendre aux agents** (RECTIF-1, fiche 110) : les nœuds qui
/// étaient à un agent, et que ce geste de l'humain change ou retire — là où il corrige l'IA.
pub fn suivre_les_mains(
    des_agents: &mut HashSet<String>,
    transaction: &Transaction,
    agent: bool,
) -> Vec<String> {
    let mut repris = Vec::new();
    for edit in &transaction.edits {
        let Edit::Annotation { board, slot } = edit else {
            continue;
        };
        if elle_suit(transaction, board, slot) {
            continue;
        }
        let Some(id) = slot
            .after
            .as_deref()
            .or(slot.before.as_deref())
            .map(|a| a.id())
        else {
            continue;
        };
        if slot.after.is_none() || !agent {
            if des_agents.remove(id) && !agent {
                repris.push(id.to_string());
            }
        } else if slot.before.is_none() {
            des_agents.insert(id.to_string());
        }
    }
    repris
}

/// **Cette flèche ne fait-elle que suivre ses nœuds ?** Rien d'elle n'a changé que son tracé, et le geste l'a retournée d'un
/// bloc — ce qu'aucune main ne fait, un bout se tire à la fois —, ou il a déplacé ce qu'elle tient.
fn elle_suit(t: &Transaction, tableau: &str, slot: &Slot<Annotation>) -> bool {
    let (Some(avant), Some(apres)) = (slot.before.as_deref(), slot.after.as_deref()) else {
        return false;
    };
    let mut retournee = avant.clone();
    retourner(&mut retournee);
    let tient = |a: &Annotation| match a {
        Annotation::Arrow {
            source_id,
            target_id,
            ..
        } => source_id != target_id,
        _ => false,
    };
    tient(avant)
        && (au_trace_pres(retournee, apres)
            || au_trace_pres(avant.clone(), apres) && ses_bouts_ont_bouge(t, tableau, slot.index))
}

/// La même flèche, son tracé mis à part.
fn au_trace_pres(mut avant: Annotation, apres: &Annotation) -> bool {
    if let (
        Annotation::Arrow {
            x,
            y,
            x2,
            y2,
            waypoints,
            ..
        },
        Annotation::Arrow {
            x: a,
            y: b,
            x2: c,
            y2: d,
            waypoints: points,
            ..
        },
    ) = (&mut avant, apres)
    {
        (*x, *y, *x2, *y2) = (*a, *b, *c, *d);
        waypoints.clone_from(points);
    }
    avant == *apres
}

fn ses_bouts_ont_bouge(t: &Transaction, tableau: &str, rang: usize) -> bool {
    t.edits.iter().any(|e| match e {
        Edit::Translation { board, bouts, .. } => {
            board == tableau && bouts.iter().any(|(r, _)| *r as usize == rang)
        }
        _ => false,
    })
}

/// **Un geste appliqué, et la main qui l'a fait** : ce que la file de sortie porte (JRN-5,
/// MAIN-1).
#[derive(Debug, Clone)]
pub struct Ecrit {
    pub transaction: Transaction,
    pub main: Main,
    /// **Ce geste part aux autres** (CLIENT-1, fiche 117) : fait dans ce Glucose, sur un canevas
    /// partagé, pas encore nommé pour la salle. Un geste reçu, ou un pas d'annulation partagé (qui
    /// part de lui-même), ne repart jamais.
    pub part: bool,
    /// **Ce que ce geste de l'humain a repris aux agents** ([`suivre_les_mains`]) : là où le
    /// journal des rectifications regarde ce que l'IA en pensait (RECTIF-1).
    pub repris: Vec<String>,
    /// L'étiquette de la saisie dont il est un pas (FONDRE-145) : la pile partagée les fond.
    pub etiquette: Option<super::Etiquette>,
    /// **Son nom dans la salle** (fiche 269) : celui de la lettre qui l'a porté, parti d'ici ou
    /// arrivé d'un autre — ce que l'écrit d'une IA sur ce geste nomme pour voyager avec lui.
    /// `None` hors d'un canevas partagé.
    pub nom: Option<String>,
}

#[cfg(test)]
#[path = "mains_tests.rs"]
mod tests;
