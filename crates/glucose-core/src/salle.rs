//! **La salle d'un canevas partagé, vue du client** (fiche 117) : ce qui part d'un Glucose vers la
//! salle du relais (`outils/porte/src/salle.js`) et ce qui en arrive — **pur**, sans réseau ni
//! hasard, pour s'éprouver entièrement ici.
//!
//! * [`code`] : un code d'invitation, d'où tout se dérive — la salle, la clé, le secret d'écriture ;
//! * [`empreinte`] : le canevas en un nombre par tableau, pour savoir si deux participants voient la même chose ;
//! * [`lettre`] : le message en clair — qui parle, et la base, un geste ou un curseur ;
//! * [`morceaux`] : la lettre scellée en morceaux, et le réassemblage à l'arrivée ;
//! * [`registre`] : les accès donnés aux IA de ce canevas, et repris.
//!
//! Ce que le magasin fait des gestes — les mettre en attente, rejouer l'ordre de la salle, défaire
//! les siens — vit dans `store::participation`.

pub mod code;
pub mod empreinte;
pub mod lecteur;
pub mod lettre;
pub mod morceaux;
pub mod registre;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_attente;
#[cfg(test)]
mod tests_code;
#[cfg(test)]
mod tests_lecteur;
#[cfg(test)]
mod tests_lettre;
#[cfg(test)]
mod tests_registre;
