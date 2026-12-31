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

use super::Attendue;
use crate::app::GlucoseApp;
use crate::interactions::drop::{rendu_d_un_ensemble, Lot};
use crate::plateforme::moisson::{self, Depot, Moisson};
use crate::plateforme::rapatrier::{self, Recherche};
use glucose_core::store::journal::Etiquette;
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
    /// Celle de toutes ses photos (fiche 523) : elle reçoit leurs adresses.
    pub(crate) recherche_de_photos: Recherche,
}

/// **Ce qui remplacera le lien** : son image (« Remplacer par l'image »), ou sa page — l'image
/// et ce que la page dit d'elle-même, sous elle (un `Ctrl+V` d'adresse, fiche 202).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Voulu {
    Image,
    Page,
    /// Toutes les photos de la page (fiche 523).
    Toutes,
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
            recherche_de_photos: if cfg!(test) {
                refusee_en_epreuve
            } else {
                rapatrier::photos_de
            },
        }
    }
}

impl Relances {
    /// Cette relance ne remplacera plus son lien. Rend `false` si ce numéro n'en est pas une.
    pub(super) fn abandonner(&mut self, numero: u64) -> bool {
        self.liens.remove(&numero).is_some()
    }

    /// Ce que les relances ont rapporté depuis le dernier passage, sans attendre.
    pub(super) fn recoltees(&self) -> Vec<Depot> {
        self.recu.try_iter().collect()
    }
}

/// La recherche d'une épreuve qui n'en a pas fourni : elle refuse, et l'épreuve le verra.
fn refusee_en_epreuve(_: &[String]) -> Result<Moisson, String> {
    Err("aucune epreuve n'atteint le reseau".into())
}

/// Un lien choisi, prêt à remplacer : son tableau, son identifiant, son adresse, sa boîte.
pub struct LienChoisi {
    pub board: String,
    pub id: String,
    pub adresse: String,
    pub boite: glucose_core::geometry::Rect,
}

/// **Les nœuds choisis qui ne sont qu'un lien**, dans l'ordre de la sélection. C'est ce que le
/// menu demande pour proposer l'entrée, et ce que l'entrée remplace.
pub fn liens_choisis(store: &Store) -> Vec<LienChoisi> {
    let board = &store.project.active_board_id;
    store
        .selected_annotation_ids
        .iter()
        .filter_map(|id| {
            let lien = store.project.annotation(board, id)?;
            let Annotation::Text { text, .. } = lien else {
                return None;
            };
            Some(LienChoisi {
                board: board.clone(),
                id: id.clone(),
                adresse: moisson::adresse_du_lien(text)?,
                boite: lien.rect()?,
            })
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
    /// marqueur au-dessus de lui.
    pub(crate) fn remplacer_les_liens_par_leur_image(&mut self) {
        for lien in liens_choisis(&self.store) {
            self.chercher_pour_le_lien(lien, Vec::new(), Voulu::Image);
        }
        self.sonder();
    }

    /// **Ce lien repart chercher ce qui le remplacera**, son marqueur au-dessus de lui — à `ailleurs` s'il y en a, à son
    /// adresse sinon.
    pub(super) fn chercher_pour_le_lien(
        &mut self,
        lien: LienChoisi,
        ailleurs: Vec<String>,
        voulu: Voulu,
    ) {
        let reveil = self.window.clone().map(|fenetre| {
            let reveil: crate::plateforme::Reveil =
                std::sync::Arc::new(move || fenetre.request_redraw());
            reveil
        });
        let numero = rapatrier::numero_suivant();
        let hote = crate::plateforme::sources::decouper(&lien.adresse)
            .map(|a| a.hote)
            .unwrap_or_default();
        let endroit = self.endroit_sur(&lien.board, (lien.boite.left, lien.boite.top));
        self.depot.en_chemin.push(Attendue {
            numero,
            endroit,
            lien: Some(lien.boite),
            hote: Some(hote),
        });
        let relances = &mut self.depot.relances;
        relances.liens.insert(numero, (lien.board, lien.id, voulu));
        let recherche = match voulu {
            Voulu::Image => relances.recherche,
            Voulu::Page => relances.recherche_de_page,
            Voulu::Toutes => relances.recherche_de_photos,
        };
        let adresses = match ailleurs.is_empty() {
            true => vec![lien.adresse],
            false => ailleurs,
        };
        rapatrier::relancer(
            adresses,
            numero,
            recherche,
            (relances.envoi.clone(), reveil),
        );
        self.sonder();
    }

    /// **La livraison d'une relance**, si ce numéro en est une : le lien laisse sa place à
    /// l'image en un seul geste, ou reste, et le message dit pourquoi. Rend `false` si ce
    /// numéro n'est pas une relance — c'est alors un dépôt ordinaire.
    pub(super) fn livrer_une_relance(&mut self, numero: Option<u64>, moisson: &Moisson) -> bool {
        let Some((board, id, voulu)) = numero.and_then(|n| self.depot.relances.liens.remove(&n))
        else {
            return false;
        };
        // Ce qu'il est en train d'écrire entre d'abord au document : écrit dans ce lien, il ne se remplace plus.
        self.poser_ce_qui_est_ecrit();
        let a_la_page = self.livrer_a_la_page((&board, &id), voulu, moisson);
        self.redemander_la_suite();
        if a_la_page {
            return true;
        }
        // L'adresse collée était celle d'une image, ou d'un tableau de Pinterest : elle n'a rien à choisir.
        let rang = (self.ui.pages.iter()).position(|p| p.board == board && p.texte == id);
        let posee = rang.map(|r| self.ui.pages.remove(r));
        if posee.is_none() && !lien_intact(&self.store, &board, &id) {
            return true;
        }
        if moisson.recus.is_empty() {
            let raison = moisson.echec.as_deref().unwrap_or("rien n'est venu");
            self.dire_le_depot(format!(
                "Image toujours introuvable ({raison}) : le lien reste"
            ));
            return true;
        }
        if self.on_ecrit_dans(&[&id]) {
            self.dire_le_depot(
                "L'image est là, mais tu écris dans son lien : il reste".to_string(),
            );
            return true;
        }
        // Un seul geste : le lien part, l'image arrive à son coin. Une image qui se voit à sa
        // place se tait, comme un collage. Si rien n'a pu se poser, le geste s'abandonne — le
        // lien ne part jamais seul. Son coin est celui du lien d'aujourd'hui : il a pu bouger pendant la recherche.
        let lien = self.store.project.annotation(&board, &id);
        let Some(boite) = lien.and_then(Annotation::rect) else {
            return true;
        };
        // Dans une minimisée, ce coin est celui du dedans : l'image y naît, sans se convertir (🐞 341).
        let reduit = self.store.boite_vue(&board, &id) != Some(boite);
        let chez = lien.and_then(Annotation::membrane_id).filter(|_| reduit);
        let chez = chez.map(str::to_owned);
        let coin = (boite.left, boite.top);
        self.store.begin_live_edit();
        self.store.remove_annotations(&board, &[id.as_str()]);
        let mots = posee.as_ref().and_then(|p| p.mots.clone());
        let lot = Lot::de(&[], moisson.recus.clone(), &[])
            .avec_un_texte(mots.map(|m| m.poses))
            .en_ensemble(moisson.ensemble.clone());
        let avant = self.store.poser_chez(chez);
        let poses = self.poser_le_lot(&board, lot, coin);
        self.store.poser_chez(avant);
        if poses > 0 {
            match &posee {
                Some(p) => self.store.end_live_edit_etiquete(Etiquette::Depot(p.geste)),
                None => self.store.end_live_edit(),
            }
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
