//! **Ce que fait chaque outil**, dans la boucle de Glucose — le seul fil qui touche au document.
//!
//! Chaque outil lit ses arguments, mesure ce que le noyau ne sait pas mesurer (la hauteur d'un
//! texte, les dimensions d'une capture), puis confie l'écriture au noyau en **un** geste
//! ([`glucose_core::store::Store::geste_d_agent`] : AGENT-1, AGENT-2). Ce qu'il rend est du
//! JSON que le modèle lit ; ce qui l'empêche, une phrase qu'il peut corriger.

mod chercher;
mod dater;
mod decrit;
mod disposer;
mod domaines;
pub(crate) mod enclos;
mod etabli;
mod fils;
mod grouper;
mod lire;
pub(crate) mod neuf;
mod page;
mod partir;
mod poser;
mod repondre;
mod retraits;
mod table;
pub(crate) mod temps;
mod un_noeud;
mod verifier;

use super::json::Json;
use crate::app::GlucoseApp;
use crate::plateforme::disque_d_ici::{est_ici, lire_borne};
use crate::plateforme::moisson::OCTETS_MAX;
pub(crate) use decrit::boite_en_json;
use etabli::{Ecran, Etabli};
use glucose_core::geometry::Rect;
use glucose_core::recensement::Recensement;
use page::Capture;

/// Les arguments d'un appel, lus par leur nom.
struct Args<'a>(&'a Json);

impl<'a> Args<'a> {
    fn texte(&self, cle: &str) -> Option<&'a str> {
        self.0.get(cle).and_then(Json::as_str)
    }

    fn requis(&self, cle: &str) -> Result<&'a str, String> {
        self.texte(cle)
            .ok_or_else(|| format!("l'argument « {cle} » manque, ou n'est pas un texte"))
    }

    /// Un nombre fini ; ce qui n'en est pas un est tenu pour absent : le défaut s'applique.
    fn nombre(&self, cle: &str) -> Option<f64> {
        self.0
            .get(cle)
            .and_then(Json::as_f64)
            .filter(|n| n.is_finite())
    }

    /// **Une coordonnée** : absente, ou dans le monde. Hors du monde, ou pas finie, elle est
    /// refusée, la règle dans le refus — jamais tenue pour absente, ce qui placerait le nœud
    /// ailleurs en silence (fiche 405 § 6.4).
    fn coordonnee(&self, cle: &str) -> Result<Option<f64>, String> {
        let v = self.0.get(cle).and_then(Json::as_f64);
        match v.and_then(|v| glucose_core::monde::hors_du_monde(cle, v)) {
            Some(refus) => Err(refus),
            None => Ok(v),
        }
    }

    /// **Une taille** : absente, ou entre un grain et le monde. Négative, nulle, pas finie ou
    /// démesurée, elle est refusée, la règle dans le refus (🐞 178, fiche 409).
    fn taille(&self, cle: &str) -> Result<Option<f64>, String> {
        let v = self.0.get(cle).and_then(Json::as_f64);
        match v.and_then(|v| glucose_core::monde::taille_impossible(cle, v)) {
            Some(refus) => Err(refus),
            None => Ok(v),
        }
    }

    fn oui(&self, cle: &str) -> bool {
        self.0.get(cle).and_then(Json::as_bool).unwrap_or(false)
    }

    /// Une couleur `#rrggbb`, ou rien ; autre chose est refusé plutôt que deviné.
    fn couleur(&self) -> Result<Option<String>, String> {
        match self.texte("couleur") {
            None => Ok(None),
            Some(c)
                if c.len() == 7
                    && c.starts_with('#')
                    && c[1..].chars().all(|h| h.is_ascii_hexdigit()) =>
            {
                Ok(Some(c.to_string()))
            }
            Some(c) => Err(format!("« {c} » n'est pas une couleur #rrggbb")),
        }
    }
}

impl GlucoseApp {
    /// **Exécute un outil** pour un agent, et rend ce qu'il dit à l'agent.
    pub(crate) fn executer_pour_un_agent(
        &mut self,
        nom: &str,
        arguments: &Json,
    ) -> Result<Json, String> {
        let a = Args(arguments);
        let board = a.texte("tableau").map_or_else(
            || self.store.project.active_board_id.clone(),
            str::to_string,
        );
        // Ce qu'il lit d'un texte, et ce qu'une pose évite, est ce que l'humain voit (🐞 203).
        self.poser_les_hauteurs_montrees(&board)?;
        if !super::outils::lit_seulement(nom) {
            self.poser_ce_qui_est_ecrit();
        }
        let issue = match nom {
            "glucose_histoire" if a.texte("noeud").is_some() => {
                self.preparer_un_noeud(&a).and_then(|l| l.lire())
            }
            "glucose_histoire" => self.agent_histoire(&a),
            "glucose_mettre_en_ordre" => (a.requis("dans").map(str::to_string))
                .and_then(|m| self.ordre_tout_de_suite(&board, &m)),
            "glucose_quoi_de_neuf" => self.agent_quoi_de_neuf(&a),
            "glucose_noter" => self.agent_noter(&a),
            "glucose_domaines" => {
                let a_jour = self.relever_les_domaines();
                self.etabli().agent_lire_les_domaines(&a, a_jour)
            }
            "glucose_poser_page" => self
                .capture_demandee(&a)
                .and_then(|capture| self.etabli().agent_poser_page(&board, &a, capture)),
            _ => {
                if nom == "glucose_chercher" {
                    self.tenir_l_index_de_recherche();
                }
                self.etabli().executer(nom, &board, &a)
            }
        };
        self.store.hauteurs_montrees.clear();
        self.suivre_la_saisie_delogee();
        // Ce qu'un agent pose apparaît à l'image suivante, sans attendre un geste de la main.
        self.sonder();
        issue
    }

    /// **Dresse l'établi d'un appel** : le document, de quoi le mesurer, et ce que sa portée laisse
    /// voir du reste (C1, fiche 116) — les autres fichiers et le nom de celui-ci pour un agent de cette
    /// machine ; pour une IA du nuage, ni leurs domaines, ni leurs textes, ni un chemin, qui dirait le
    /// nom de l'utilisateur et l'ordre de ses dossiers.
    fn etabli(&mut self) -> Etabli<'_> {
        static AUCUN: std::sync::LazyLock<Recensement> =
            std::sync::LazyLock::new(Recensement::default);
        let machine = self.lancement.agents.portee.machine;
        let (document, fichier) = match machine {
            true => (self.store.identite.clone(), self.fichier_de_ce_document()),
            false => (self.identite_tue(), "le document ouvert".into()),
        };
        let ecran = Ecran {
            visible: self.ce_qu_il_voit(),
            proportion: self.proportion_de_l_ecran(),
        };
        let r = &self.renderer;
        Etabli {
            store: &mut self.store,
            chez: None,
            polices: (&r.typography, &r.math, &r.mises_en_page),
            ecran,
            document,
            fichier,
            sens: &r.sens_des_textes,
            connus: match machine {
                true => &self.disque.recenseur.etat,
                false => &AUCUN,
            },
            index: self.ui.index_de_recherche.as_ref().map(|(_, i)| i),
        }
    }

    /// **L'identité de ce document pour une IA du nuage** (fiche 80 : l'agent range sous elle ce qu'il
    /// en a vu). Celle d'un document venu d'un fichier est son chemin : elle en lit l'empreinte — la
    /// même d'une session à l'autre, muette sur le disque (C1). La fiche 116 avait tu le chemin dans
    /// `fichier` et l'avait laissé ici : son essai lisait un brouillon, dont l'identité est un instant ;
    /// le premier vrai client l'a reçu (fiche 122).
    fn identite_tue(&self) -> String {
        let empreinte = glucose_core::hash::sha256(self.store.identite.as_bytes());
        format!("doc-{}", &glucose_core::hash::hex_of(&empreinte)[..16])
    }

    /// La partie du canevas que l'écran montre, en unités du monde.
    fn ce_qu_il_voit(&self) -> Rect {
        let vp = self.store.viewport();
        let (l, t) = vp.vers_le_monde((0.0, 0.0));
        let (w, h) = self.taille_de_la_fenetre();
        let (w, h) = (f64::from(w), f64::from(h));
        let (r, b) = vp.vers_le_monde((w, h));
        Rect::new(l, t, r - l, b - t)
    }

    /// **Ce que le disque a déjà rendu des autres documents** ; dit si rien ne restait en route. Puis
    /// une passe, pour ce qui aurait changé depuis : elle ne bloque rien.
    fn relever_les_domaines(&mut self) -> bool {
        self.disque.recenseur.relever();
        let a_jour = !self.disque.recenseur.en_cours;
        self.disque.recenseur.relancer();
        a_jour
    }

    /// La capture que l'appel donne à sa page, confiée au document ; aucune s'il n'en donne pas.
    fn capture_demandee(&mut self, a: &Args<'_>) -> Result<Option<Capture>, String> {
        page::adresse_de(a)?;
        a.texte("capture")
            .map(|chemin| self.lire_une_capture(chemin))
            .transpose()
    }

    /// **Les octets d'une capture, confiés au document** : ils s'y scellent comme ceux d'une
    /// image qu'une page livre (DEPOT-4) — le fichier de l'agent peut disparaître ensuite.
    fn lire_une_capture(&mut self, chemin: &str) -> Result<Capture, String> {
        // Une IA du nuage ne lit pas les fichiers de cet ordinateur (C1, fiche 116).
        if !self.lancement.agents.portee.machine {
            return Err(
                "« capture » lit un fichier de cet ordinateur : une IA du nuage ne le \
                        peut pas — pose la page sans capture"
                    .into(),
            );
        }
        // L'IA a pu lire ce chemin dans une page : ouvert, il dirait à une autre machine quel compte est ici.
        let entier = std::path::absolute(chemin).unwrap_or_else(|_| chemin.into());
        if !est_ici(&entier) {
            return Err(format!(
                "la capture « {chemin} » n'est pas sur un disque de cet ordinateur : copie-la \
                 d'abord ici, puis donne ce chemin-là"
            ));
        }
        let octets = lire_borne(&entier, OCTETS_MAX)
            .map_err(|e| format!("la capture « {chemin} » ne se lit pas : {e}"))?;
        let recu = crate::plateforme::moisson::Recu::nouveau("capture.png", octets)
            .ok_or_else(|| format!("la capture « {chemin} » est vide"))?;
        self.sceller_une_image(recu, 0)
            .map_err(|_| format!("« {chemin} » n'est pas une image que Glucose sait lire"))
    }
}

fn pose(id: &str, boite: Rect) -> Json {
    Json::objet([("id", Json::from(id)), ("boite", boite_en_json(boite))])
}

fn posee(id: &str, boite: Rect, libre: bool) -> Json {
    attention(pose(id, boite), libre)
}

/// **Aucune place libre près de là** (PLACE-1) : la plus proche a été prise quand même, et l'IA
/// le sait — un chevauchement qu'elle ignorerait, l'humain le verrait seul.
fn attention(mut dit: Json, libre: bool) -> Json {
    if let (false, Json::Objet(champs)) = (libre, &mut dit) {
        champs.push((
            "attention".to_string(),
            Json::from(
                "aucune place libre près de là : posé au plus près, il chevauche ou fait \
                 déborder une membrane — glucose_verifier dit quoi ; déplace-le ou range autour",
            ),
        ));
    }
    dit
}

#[cfg(test)]
mod tests;
