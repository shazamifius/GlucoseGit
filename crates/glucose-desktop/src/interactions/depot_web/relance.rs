//! **Remplacer un lien par son image** (DEPOT-WEB-6) : le repli d'un dépôt se rattrape.
//!
//! # Ce qui s'est passé
//!
//! Le 07/10, six épingles glissées depuis Pinterest sont devenues six liens. Son document le
//! date : trois nés dans la même seconde, puis un toutes les seize secondes — le délai de chaque
//! étape du téléchargement, épuisé l'un après l'autre. Une heure plus tard, les six se
//! rapatriaient en une seconde chacune, en pleine résolution : le réseau de cet instant-là ne
//! répondait pas. Mais le lien posé était une **impasse** : rien ne permettait de réessayer, sinon
//! retourner sur Pinterest et refaire chaque geste.
//!
//! # Ce qu'on fait
//!
//! Un nœud qui n'est **qu'un** lien — ce que le dépôt pose quand l'image ne vient pas
//! ([`moisson::adresse_du_lien`]) — porte au clic droit « Remplacer par l'image ». La recherche
//! repart sur un fil, avec son marqueur au coin du lien ; ce qu'elle rapporte prend la place du
//! lien **en un seul geste** — un `Ctrl+Z` rend le lien — et se tait, comme un collage : l'image
//! à sa place est le compte-rendu. Si elle ne vient toujours pas, le lien reste, et le message
//! dit pourquoi.
//!
//! Le chemin est celui de tout dépôt — l'annonce, le marqueur, la livraison par numéro — et il
//! ne dépend d'aucun pont : un lien de Windows se rattrape aussi sous Linux.

use crate::app::GlucoseApp;
use crate::interactions::drop::{rendu_d_un_ensemble, Lot};
use crate::params::Arrivage;
use crate::plateforme::moisson::{self, Depot, Moisson};
use crate::plateforme::rapatrier::{self, Recherche};
use glucose_core::store::Store;
use glucose_core::types::Annotation;
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};

/// **Les relances en vol** : leur canal de retour, et le lien que chacune remplacera.
pub struct Relances {
    envoi: Sender<Depot>,
    recu: Receiver<Depot>,
    /// Le numéro d'une relance → le tableau et le lien qu'elle remplacera, et par quoi.
    liens: HashMap<u64, (String, String, Voulu)>,
    /// La recherche elle-même : le réseau en vrai ; en épreuve, celle que l'épreuve fournit —
    /// et sans elle, un refus (aucune épreuve n'atteint le réseau, comme DIAL-3 pour les boîtes).
    pub(crate) recherche: Recherche,
    /// La recherche d'une page (fiche 202), reçue de même.
    pub(crate) recherche_de_page: Recherche,
}

/// **Ce qui remplacera le lien** : son image (« Remplacer par l'image »), ou sa page — l'image
/// et ce que la page dit d'elle-même, sous elle (un `Ctrl+V` d'adresse, fiche 202).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Voulu {
    Image,
    Page,
}

impl Default for Relances {
    fn default() -> Self {
        let (envoi, recu) = channel();
        Self {
            envoi,
            recu,
            liens: HashMap::new(),
            recherche: if cfg!(test) {
                refusee_en_epreuve
            } else {
                rapatrier::chercher_sur_le_reseau
            },
            recherche_de_page: if cfg!(test) {
                refusee_en_epreuve
            } else {
                rapatrier::chercher_la_page
            },
        }
    }
}

impl Relances {
    /// Ce que les relances ont rapporté depuis le dernier passage, sans attendre.
    pub(super) fn recoltees(&self) -> Vec<Depot> {
        self.recu.try_iter().collect()
    }
}

/// La recherche d'une épreuve qui n'en a pas fourni : elle refuse, et l'épreuve le verra.
fn refusee_en_epreuve(_: &[String]) -> Result<Moisson, String> {
    Err("aucune epreuve n'atteint le reseau".into())
}

/// Un lien choisi, prêt à remplacer : son tableau, son identifiant, son adresse, son coin.
pub struct LienChoisi {
    pub board: String,
    pub id: String,
    pub adresse: String,
    pub coin: (f64, f64),
}

/// **Les nœuds choisis qui ne sont qu'un lien**, dans l'ordre de la sélection. C'est ce que le
/// menu demande pour proposer l'entrée, et ce que l'entrée remplace.
pub fn liens_choisis(store: &Store) -> Vec<LienChoisi> {
    let board = &store.project.active_board_id;
    store
        .selected_annotation_ids
        .iter()
        .filter_map(|id| match store.project.annotation(board, id)? {
            Annotation::Text { x, y, text, .. } => {
                moisson::adresse_du_lien(text).map(|adresse| LienChoisi {
                    board: board.clone(),
                    id: id.clone(),
                    adresse,
                    coin: (*x, *y),
                })
            }
            _ => None,
        })
        .collect()
}

/// Ce lien est-il toujours là, et toujours un lien seul ? Pendant la seconde de la recherche,
/// l'utilisateur a pu l'effacer ou y écrire : ses mots ne se remplacent pas.
fn lien_intact(store: &Store, board: &str, id: &str) -> bool {
    matches!(
        store.project.annotation(board, id),
        Some(Annotation::Text { text, .. }) if moisson::adresse_du_lien(text).is_some()
    )
}

impl GlucoseApp {
    /// **« Remplacer par l'image »** : chaque lien choisi repart chercher son image, son
    /// marqueur posé à son coin.
    pub(crate) fn remplacer_les_liens_par_leur_image(&mut self) {
        for lien in liens_choisis(&self.store) {
            self.relancer_le_lien(lien, Voulu::Image);
        }
        self.sonder();
    }

    /// **Ce lien repart chercher ce qui le remplacera**, son marqueur posé à son coin.
    pub(crate) fn relancer_le_lien(&mut self, lien: LienChoisi, voulu: Voulu) {
        let reveil = self.window.clone().map(|fenetre| {
            let reveil: crate::plateforme::Reveil =
                std::sync::Arc::new(move || fenetre.request_redraw());
            reveil
        });
        let numero = rapatrier::numero_suivant();
        let hote = crate::plateforme::sources::decouper(&lien.adresse)
            .map(|a| a.hote)
            .unwrap_or_default();
        self.depot.en_chemin.push(Arrivage {
            numero,
            monde: lien.coin,
            hote,
        });
        let relances = &mut self.depot.relances;
        relances.liens.insert(numero, (lien.board, lien.id, voulu));
        let recherche = match voulu {
            Voulu::Image => relances.recherche,
            Voulu::Page => relances.recherche_de_page,
        };
        rapatrier::relancer(
            lien.adresse,
            numero,
            recherche,
            (relances.envoi.clone(), reveil),
        );
        self.sonder();
    }

    /// **La livraison d'une relance**, si ce numéro en est une : le lien laisse sa place à
    /// l'image en un seul geste, ou reste, et le message dit pourquoi. Rend `false` si ce
    /// numéro n'est pas une relance — c'est alors un dépôt ordinaire.
    pub(super) fn livrer_une_relance(
        &mut self,
        numero: Option<u64>,
        moisson: &Moisson,
        coin: Option<(f64, f64)>,
    ) -> bool {
        let Some((board, id, voulu)) = numero.and_then(|n| self.depot.relances.liens.remove(&n))
        else {
            return false;
        };
        if !lien_intact(&self.store, &board, &id) {
            return true;
        }
        if let Some(apercu) = &moisson.page {
            let recu = moisson.recus.first().cloned();
            if !self.remplacer_le_lien_par_sa_page((&board, &id), apercu, recu) {
                self.dire_le_depot("La page venue ne se pose pas : le lien reste".to_string());
            }
            return true;
        }
        if moisson.recus.is_empty() {
            if voulu == Voulu::Page {
                let raison = moisson.echec.as_deref().unwrap_or("rien n'est venu");
                self.dire_le_depot(format!("Page introuvable ({raison}) : le lien reste"));
                return true;
            }
            let raison = moisson.echec.as_deref().unwrap_or("rien n'est venu");
            self.dire_le_depot(format!(
                "Image toujours introuvable ({raison}) : le lien reste"
            ));
            return true;
        }
        // Un seul geste : le lien part, l'image arrive à son coin. Une image qui se voit à sa
        // place se tait, comme un collage. Si rien n'a pu se poser, le geste s'abandonne — le
        // lien ne part jamais seul.
        let coin = coin.unwrap_or((0.0, 0.0));
        self.store.begin_live_edit();
        self.store.remove_annotations(&board, &[id.as_str()]);
        let lot = Lot::de(&[], moisson.recus.clone(), &[]).en_ensemble(moisson.ensemble.clone());
        let poses = self.poser_le_lot(&board, lot, coin);
        if poses > 0 {
            self.store.end_live_edit();
            if moisson.ensemble.is_some() {
                self.dire_le_depot(rendu_d_un_ensemble(poses, moisson));
            }
        } else {
            self.store.cancel_live_edit();
            self.dire_le_depot("L'image venue ne se lit pas : le lien reste".to_string());
        }
        self.sonder();
        true
    }
}

#[cfg(test)]
mod tests;
