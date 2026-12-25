//! **Un outil joué dans une seule membrane** (fiche 554) : sur le petit document de cet accès, puis,
//! s'il a écrit, refait dans le vrai par le juge ([`glucose_core::store::enclos`]).
//!
//! L'établi qu'on lui dresse ne sait rien du reste : ni le nom du fichier, ni ce que l'écran montre, ni
//! les autres documents, ni ce que l'IA de Glucose dit des textes — elle les a lus tous ensemble.

use super::etabli::{Ecran, Etabli};
use super::Args;
use crate::agents::json::Json;
use crate::agents::voir;
use crate::app::GlucoseApp;
use crate::renderer::sens::SensDesTextes;
use glucose_core::geometry::Rect;
use glucose_core::recensement::Recensement;
use glucose_core::store::agents::Refus;
use glucose_core::store::enclos::{Acces, Petit, ICI};
use glucose_core::types::Annotation;

/// **Ses outils** : une liste qui permet. Un outil neuf n'y entre que si on l'y met. Ni l'histoire, qui
/// garde ce qu'on a effacé ; ni ceux qui parlent du document entier.
pub(super) const PERMIS: [&str; 13] = [
    "glucose_lire",
    "glucose_chercher",
    "glucose_verifier",
    "glucose_poser_texte",
    "glucose_poser_page",
    "glucose_poser_membrane",
    "glucose_ecrire",
    "glucose_repondre",
    "glucose_relier",
    "glucose_deplacer",
    "glucose_disposer",
    "glucose_grouper",
    "glucose_retirer",
];

/// La forme d'une membrane qu'elle dispose, si elle n'en dit rien : celle d'un écran, pas du sien.
const PROPORTION: f64 = 16.0 / 9.0;

impl GlucoseApp {
    /// **Joue cet outil pour une IA branchée sur une membrane**, et rend ce qu'elle a le droit d'en
    /// lire. Rien n'est gardé d'un appel à l'autre.
    pub(super) fn executer_dans_un_enclos(
        &mut self,
        acces: &Acces,
        nom: &str,
        arguments: &Json,
    ) -> Result<Json, String> {
        if !PERMIS.contains(&nom) {
            return Err(format!("Glucose n'a pas d'outil « {nom} »"));
        }
        // Ce que l'utilisateur tape entre d'abord au document, comme pour tout agent (🐞 250).
        self.poser_ce_qui_est_ecrit();
        self.poser_les_hauteurs_montrees(&acces.tableau);
        let petit = self.store.petit_document(acces);
        self.store.hauteurs_montrees.clear();
        let mut petit = petit.ok_or_else(|| Refus::SansMembrane.to_string())?;
        let dit = self.jouer_sur(&mut petit, acces, nom, &Args(arguments))?;
        if !crate::agents::outils::lit_seulement(nom) {
            (self.store.rejouer_de_l_enclos(acces, petit)).map_err(|r| r.to_string())?;
            self.suivre_la_saisie_delogee();
            self.sonder();
        }
        Ok(dit)
    }

    fn jouer_sur(
        &self,
        petit: &mut Petit,
        acces: &Acces,
        nom: &str,
        a: &Args<'_>,
    ) -> Result<Json, String> {
        let cadre = petit.store.project.annotation(ICI, &acces.membrane);
        let visible = cadre.map_or(Rect::ZERO, Annotation::bounds);
        let marque = format!("{} {}", self.store.identite, acces.marque);
        let empreinte = glucose_core::hash::sha256(marque.as_bytes());
        let r = &self.renderer;
        let mut etabli = Etabli {
            store: &mut petit.store,
            chez: Some(&acces.membrane),
            polices: (&r.typography, &r.math, &r.mises_en_page),
            ecran: Ecran {
                visible,
                proportion: PROPORTION,
            },
            document: format!("doc-{}", &glucose_core::hash::hex_of(&empreinte)[..16]),
            fichier: "ta membrane".into(),
            sens: &SensDesTextes::default(),
            connus: &Recensement::default(),
            index: None,
        };
        match nom {
            "glucose_poser_page" => {
                super::page::adresse_de(a)?;
                match a.texte("capture") {
                    Some(_) => Err(
                        "« capture » lit un fichier de cet ordinateur : pose la page \
                                    sans capture"
                            .into(),
                    ),
                    None => etabli.agent_poser_page(ICI, a, None),
                }
            }
            _ => etabli.executer(nom, ICI, a),
        }
    }

    /// **La photo qu'elle demande à voir** : par le nom qu'elle lit, jamais par une adresse.
    pub(super) fn photo_d_un_enclos(
        &self,
        acces: &Acces,
        arguments: &Json,
    ) -> Result<((String, String), Option<u32>), String> {
        let petit =
            (self.store.petit_document(acces)).ok_or_else(|| Refus::SansMembrane.to_string())?;
        voir::photo_demandee(arguments, |tableau, id| {
            petit.store.image(tableau.unwrap_or(ICI), id)?;
            let vraie = self.store.image(&acces.tableau, petit.vrai_nom(id)?)?;
            vraie.src.clone()
        })
    }
}

#[cfg(test)]
mod tests;
