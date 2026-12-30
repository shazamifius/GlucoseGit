//! **La marque d'une IA sur sa membrane** (fiche 560) : qui y écrit, qui la lit. Un nœud qu'on y dépose part
//! chez elle ; cela se voit donc là où on le dépose. La toucher propose de lui reprendre l'accès.
//!
//! Elle se montre tant que la porte est ouverte : fermée, personne n'entre.

use crate::agents::publique::accords::Droits;
use crate::app::GlucoseApp;
use crate::commandes::dire::selon_la_main;
use crate::params::{MarqueDAcces, Pointer};
use crate::renderer::acces::{largeur, placer, HAUTEUR};
use crate::ui::question::{Question, Reponse, Suite};
use glucose_core::salle::registre::Empreinte;
use glucose_core::store::enclos::Poses;
use glucose_core::types::Id;
use std::sync::PoisonError;

/// « Montrer ce qu'elle a posé ».
const MONTRER: Reponse = Reponse::Choix(0);

/// D'où elle tient son accès.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Qui {
    /// De la porte de cet appareil : son identité.
    Appareil(String),
    /// De ce canevas : sa clé.
    Canevas(Empreinte),
}

/// Une IA, sur une membrane.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Marque {
    qui: Qui,
    tableau: Id,
    membrane: Id,
    texte: String,
}

/// **Ce que l'écran sait des accès** : leurs marques, et les adresses qui ne posent plus de question.
#[derive(Default)]
pub(crate) struct Suivis {
    marques: Vec<Marque>,
    pub(super) tues: super::tues::Tues,
    /// Qui attend une membrane que ce document n'a pas, et dans quel document : la phrase ne se dit qu'une fois.
    pub(super) dites: Vec<(String, Option<String>)>,
}

impl GlucoseApp {
    /// **À chaque tour** : les marques disent les accès d'à présent. Un accès repris ailleurs s'efface tout de
    /// suite.
    pub(super) fn suivre_les_marques(&mut self) {
        let marques = self.marques_d_a_present();
        if marques != self.lancement.agents.acces.marques {
            self.lancement.agents.acces.marques = marques;
            self.sonder();
        }
    }

    fn marques_d_a_present(&self) -> Vec<Marque> {
        let mut marques = self.marques_de_l_appareil();
        marques.extend(self.marques_du_canevas());
        marques
    }

    /// Celles du canevas se montrent même quand un autre appareil répond : ce qu'on y dépose part chez elle quand même.
    fn marques_du_canevas(&self) -> impl Iterator<Item = Marque> + '_ {
        self.les_ia_du_canevas().iter().flat_map(|ia| {
            let reglages = ia.reglages.iter().flat_map(|(_, r)| &r.membranes);
            reglages.map(move |p| Marque {
                qui: Qui::Canevas(ia.cle),
                tableau: p.tableau.clone(),
                membrane: p.membrane.clone(),
                texte: match (ia.croisee(), p.ecrire) {
                    (true, _) => format!("{} : deux réglages, à choisir", ia.hote()),
                    (_, true) => format!("{} lit et écrit ici", ia.hote()),
                    (_, false) => format!("{} lit ici", ia.hote()),
                },
            })
        })
    }

    fn marques_de_l_appareil(&self) -> Vec<Marque> {
        let Some(l) = &self.lancement.agents.publique else {
            return Vec::new();
        };
        let g = l.guichet.lock().unwrap_or_else(PoisonError::into_inner);
        let siens = (g.etat.accords.iter()).filter_map(|a| match &a.droits {
            Droits::Membrane(chez) => Some((a, chez)),
            Droits::Tout { .. } | Droits::Canevas(_) => None,
        });
        let mut siens = siens.peekable();
        if siens.peek().is_none() {
            return Vec::new();
        }
        let document = self.document_tenu();
        siens
            .filter(|(_, chez)| Some(&chez.document) == document.as_ref())
            .flat_map(|(a, chez)| {
                let c = chez;
                let marque = |membrane: &Id, fait: &str| Marque {
                    qui: Qui::Appareil(a.client_id.clone()),
                    tableau: c.tableau.clone(),
                    membrane: membrane.clone(),
                    // L'adresse seule : le nom qu'elle se donne pourrait la cacher.
                    texte: format!("{} {fait}", a.hote),
                };
                std::iter::once(marque(&c.membrane, "lit et écrit ici"))
                    .chain(c.lues.iter().map(move |m| marque(m, "lit ici")))
            })
            .collect()
    }

    /// Les marques du tableau qu'on regarde, chacune à sa place à l'écran.
    fn marques_placees(&self) -> Vec<(&Marque, MarqueDAcces)> {
        let suivis = &self.lancement.agents.acces.marques;
        if suivis.is_empty() || self.ui.sans_interface() {
            return Vec::new();
        }
        let ici = &self.store.project.active_board_id;
        let s = self.ui.scale();
        let (w, h) = self.ui.ecran_visible(self.taille_de_la_fenetre()).cotes();
        let visible = (0.0, self.ui.header_height(), w, h);
        let vp = self.store.viewport();
        let mut placees: Vec<(&Marque, MarqueDAcces)> = Vec::new();
        for m in suivis.iter().filter(|m| m.tableau == *ici) {
            let Some(boite) = self.emprise_vue(&m.membrane) else {
                continue;
            };
            let (x, y) = vp.vers_l_ecran((boite.left, boite.top));
            let (l, h) = (boite.width * vp.scale, boite.height * vp.scale);
            let boite = (x as f32, y as f32, l as f32, h as f32);
            let rang = (placees.iter())
                .filter(|(p, _)| p.membrane == m.membrane)
                .count();
            let voulue = (largeur(&self.renderer.typography, &m.texte, s), HAUTEUR * s);
            if let Some(place) = placer(boite, visible, (voulue, rang), s) {
                let texte = m.texte.clone();
                placees.push((m, MarqueDAcces { place, texte }));
            }
        }
        placees
    }

    /// Ce que la scène dessine.
    pub(crate) fn marques_montrees(&self) -> Vec<MarqueDAcces> {
        (self.marques_placees().into_iter())
            .map(|(_, m)| m)
            .collect()
    }

    /// L'IA dont la marque est sous ce point.
    pub(crate) fn marque_sous(&self, p: Pointer) -> Option<Qui> {
        let sous = |m: &MarqueDAcces| {
            let (x, y, l, h) = m.place;
            p.x >= x && p.x < x + l && p.y >= y && p.y < y + h
        };
        let placees = self.marques_placees();
        // La dernière dessinée est au-dessus.
        (placees.iter().rev())
            .find(|(_, m)| sous(m))
            .map(|(m, _)| m.qui.clone())
    }

    /// **Un clic sur une marque** demande s'il faut reprendre l'accès. Entrée le garde.
    pub(crate) fn cliquer_une_marque(&mut self, p: Pointer) -> bool {
        let client_id = match self.marque_sous(p) {
            None => return false,
            Some(Qui::Canevas(cle)) => {
                self.montrer_une_ia_du_canevas(&cle);
                return true;
            }
            Some(Qui::Appareil(client_id)) => client_id,
        };
        let etat = self.etat_de_la_porte();
        let accord =
            (etat.ok()).and_then(|e| e.accords.into_iter().find(|a| a.client_id == client_id));
        let Some(a) = accord else {
            return false;
        };
        let Droits::Membrane(chez) = &a.droits else {
            return false;
        };
        let titre = self.titre_de(&chez.tableau, &chez.membrane);
        let lues: Vec<String> = (chez.lues.iter())
            .map(|m| self.titre_de(&chez.tableau, m))
            .collect();
        let aussi = match lues.is_empty() {
            true => String::new(),
            false => format!(" Elle lit aussi {}.", lues.join(", ")),
        };
        let maintenant = crate::app::agents::a_present();
        let question = Question {
            titre: format!("{} travaille dans {titre}", a.hote),
            texte: format!(
                "Elle s'y nomme « {} ». Elle peut {} ; {}.{aussi}\n\nSans son accès, elle ne lit et n'écrit plus rien, à la seconde. Ce qu'elle a \
                 posé reste : montre-le d'abord, si tu veux l'effacer ou le déplacer.",
                a.nom,
                a.permis(maintenant),
                a.visite(maintenant)
            ),
            choix: vec![
                ("Lui laisser son accès".into(), Reponse::Annuler),
                ("Montrer ce qu'elle a posé".into(), MONTRER),
                ("Lui reprendre son accès".into(), Reponse::Oui),
            ],
            ..Default::default()
        };
        self.demander(question, Suite::UnAcces(client_id));
        true
    }

    /// Sa réponse à la marque.
    pub(crate) fn repondre_a_la_marque(&mut self, client_id: &str, reponse: Reponse) {
        if reponse == MONTRER {
            self.montrer_ce_qu_elle_a_pose(client_id);
        }
        if reponse == Reponse::Oui {
            let dit = self.retirer_l_ia(client_id);
            self.ui.show_toast_a_lire(dit);
            self.suivre_les_marques();
        }
    }

    fn montrer_ce_qu_elle_a_pose(&mut self, client_id: &str) {
        let etat = self.etat_de_la_porte().ok();
        let accord = etat
            .as_ref()
            .and_then(|e| e.accords.iter().find(|a| a.client_id == client_id));
        let Some(signature) = accord.map(|a| a.signature()) else {
            return;
        };
        self.montrer_ce_qu_a_pose(&signature);
    }

    /// **Choisit ce que cette IA a posé** sur ce tableau, et l'amène sous les yeux. Rien ne s'efface : la main
    /// décide, et `Ctrl+Z` marche comme pour toute sélection.
    pub(super) fn montrer_ce_qu_a_pose(&mut self, signature: &str) {
        let ici = self.store.project.active_board_id.clone();
        let poses = self.store.poses_par(signature, &ici);
        self.store.clear_selection();
        for id in &poses.ici {
            match self.store.project.annotation(&ici, id).is_some() {
                true => self.store.select_annotation(id.clone(), true),
                false => self.store.select_image(id.clone(), true),
            }
        }
        if !poses.ici.is_empty() {
            self.cadrer(true);
        }
        self.ui.show_toast_a_lire(dire_les_poses(&poses));
        self.sonder();
    }
}

/// Ce qui efface un choix : la touche, ou la corbeille de la barre.
const EFFACER: &str = selon_la_main("Suppr", "la corbeille");

/// Ce qui est choisi, et ce qui est resté de côté.
fn dire_les_poses(poses: &Poses) -> String {
    let noeuds = |n: usize| match n {
        1 => "1 nœud".to_string(),
        n => format!("{n} nœuds"),
    };
    let mut dit = match poses.ici.len() {
        0 => "Rien qu'elle ait posé seule n'est sur ce tableau.".to_string(),
        1 => format!("1 nœud posé par elle est choisi : {EFFACER} l'efface."),
        n => format!("{n} nœuds posés par elle sont choisis : {EFFACER} les efface."),
    };
    if poses.partages > 0 {
        dit.push_str(&format!(
            " Laissé de côté : {} où quelqu'un d'autre a écrit.",
            noeuds(poses.partages)
        ));
    }
    if poses.ailleurs > 0 {
        dit.push_str(&format!(
            " Sur un autre tableau : {}.",
            noeuds(poses.ailleurs)
        ));
    }
    dit
}
