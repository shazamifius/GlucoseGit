//! **La porte publique, vue de la boucle** : le bouton **Collaborer** l'ouvre et la
//! ferme, la question d'accord montre le code de la page de l'IA, la liste dit qui a la porte et
//! la retire, et un témoin dit quand une IA du nuage travaille.
//!
//! L'état vit à deux endroits, jamais en double : sur le disque quand la porte est fermée
//! (`porte-publique.json`), dans le guichet du lien quand elle est ouverte — et le guichet
//! l'écrit à chaque accord.

use crate::agents::publique::accords::{self, Accord, Etat};
use crate::agents::publique::lien::{self, EtatDuLien};
use crate::agents::publique::oauth::Issue;
use crate::app::agents::a_present;
use crate::app::GlucoseApp;
use crate::ui::question::{Question, Reponse, Suite};
use glucose_core::store::journal::adresse_verifiee;
use std::sync::PoisonError;
use std::time::{Duration, Instant};

pub mod acces;
pub(crate) mod canevas;
mod choisir;
mod code;
mod documents;
pub(crate) mod fermee;
pub(crate) mod liste;
pub(crate) mod marque;
mod membrane;
mod passe;
mod sa_membrane;
pub mod tout;
mod tues;

/// La question de la porte ouverte.
const COPIER: Reponse = Reponse::Choix(0);
const VOIR_LES_IA: Reponse = Reponse::Choix(1);
const FERMER_LA_PORTE: Reponse = Reponse::Choix(2);
const LE_CANEVAS: Reponse = Reponse::Choix(3);
/// **Le témoin** : une IA qui reprend après ce silence se dit une fois — pas à chaque geste.
const SILENCE: Duration = Duration::from_secs(60);

impl GlucoseApp {
    /// **Au lancement** : une porte laissée ouverte se rouvre. Seul le Glucose qui tient la porte
    /// locale le fait : deux Glucose du même compte se disputeraient la même adresse.
    pub(crate) fn rouvrir_la_porte_publique(&mut self) {
        if crate::plateforme::politique::coupe(crate::plateforme::politique::Sortie::IaDuNuage) {
            return;
        }
        match accords::charger(&self.disque.porte_publique) {
            Ok(etat) if etat.ouverte => self.lancer_le_lien(etat),
            Ok(_) => {}
            Err(e) => crate::dire!("[Glucose] porte publique : {e}"),
        }
    }

    /// Le relais des portes et des salles : celui d'une épreuve, ou celui de cet ordinateur.
    pub(crate) fn le_relais(&self) -> Result<String, String> {
        let d_une_epreuve = self.lancement.agents.relais.clone();
        d_une_epreuve.map_or_else(crate::agents::publique::relais, Ok)
    }

    fn lancer_le_lien(&mut self, etat: Etat) {
        let Some(boite) = self.lancement.agents.boite.clone() else {
            return;
        };
        let fichier = self.disque.porte_publique.clone();
        let racine = match self.le_relais() {
            Ok(racine) => racine,
            Err(raison) => {
                let dit = format!("La porte aux IA publiques reste fermée : {raison}.");
                return self.ui.show_toast_a_lire(dit);
            }
        };
        let lien = lien::lancer(&racine, etat, fichier, boite);
        // Sous Android, la garde la tient ouverte quand on passe à une autre appli, et sa
        // notification sait la fermer.
        let fermeture = lien.fermeture();
        crate::plateforme::garde::prendre(Box::new(move || {
            if let Err(e) = fermeture.fermer() {
                crate::dire_erreur!("[Glucose] porte publique : {e}");
            }
        }));
        self.lancement.agents.publique = Some(lien);
        self.ui.porte_ouverte = true;
    }

    /// L'état de la porte : celui du guichet si elle est ouverte, celui du disque sinon.
    pub(crate) fn etat_de_la_porte(&self) -> Result<Etat, String> {
        match &self.lancement.agents.publique {
            Some(l) => Ok(l
                .guichet
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .etat
                .clone()),
            None => accords::charger(&self.disque.porte_publique),
        }
    }

    /// **« Collaborer »** : la porte aux IA publiques — fermée, ce qu'elle ferait ; ouverte, son
    /// adresse, son état et qui l'a.
    pub(crate) fn montrer_la_porte_publique(&mut self) {
        if self.coupe_par_l_organisation(crate::plateforme::politique::Sortie::IaDuNuage) {
            return;
        }
        self.demander(self.la_question_de_la_porte(), Suite::PortePublique);
    }

    /// **Le dialogue de la porte dit toujours la porte d'à présent** : à
    /// chaque tour où il est ouvert, il se relit par le seul lecteur qui l'écrit à l'ouverture.
    /// « Elle se relie… » devient « reliée » sans qu'on le ferme ; un lien qui tombe ne s'y dit
    /// plus relié ; une porte fermée ailleurs (par la notification) s'y redit « Fermée ».
    /// Le fil du lien réveille la boucle à chaque changement (`lien.rs`).
    fn redire_la_porte(&mut self) {
        let Some((q, Suite::PortePublique)) = &self.ui.question else {
            return;
        };
        let neuve = self.la_question_de_la_porte();
        if neuve.choix != q.choix {
            self.ui.question = Some((neuve, Suite::PortePublique));
        } else if neuve.texte != q.texte {
            if let Some((q, _)) = self.ui.question.as_mut() {
                q.texte = neuve.texte;
            }
        } else {
            return;
        }
        self.sonder();
    }

    /// La question de la porte, lue de la porte telle qu'elle est.
    fn la_question_de_la_porte(&self) -> Question {
        let mut q = self.la_question_de_la_porte_d_ici();
        // Avant la dernière, qui ne change rien.
        if self.le_canevas_a_sa_porte() {
            let rang = q.choix.len() - 1;
            q.choix
                .insert(rang, ("La porte de ce canevas…".into(), LE_CANEVAS));
            q.texte = format!("{}\n\n{}", q.texte, self.qui_repond_au_canevas());
        }
        q
    }

    fn la_question_de_la_porte_d_ici(&self) -> Question {
        match &self.lancement.agents.publique {
            None => Question {
                titre: "La porte aux IA publiques".into(),
                texte: format!(
                    "Fermée. Ouverte, elle donne à ce Glucose une adresse que tu ajoutes à \
                        Claude.ai (Personnaliser → Connecteurs → Ajouter un connecteur \
                        personnalisé) ou à une autre IA qui parle MCP. Une IA n'y entre qu'après \
                        ton accord, ici, une fois tapé le code que montre sa page ; elle ne voit que le \
                        document ouvert, et chacun de ses gestes est signé de son nom et s'annule \
                        par {}.\n\nCe qu'elle lit et écrit passe par un relais sur internet, \
                        qui le voit passer et n'en garde rien.",
                    self.dire_annuler()
                ),
                choix: vec![
                    ("Ouvrir la porte".into(), Reponse::Oui),
                    ("Annuler".into(), Reponse::Annuler),
                ],
                ..Default::default()
            },
            Some(l) => {
                let etat = match l.etat() {
                    EtatDuLien::Relie => "Ouverte, et reliée.".to_string(),
                    EtatDuLien::EnRoute => "Ouverte ; elle se relie…".to_string(),
                    EtatDuLien::Hors(r) => {
                        let plein = crate::plateforme::websocket::plein::dire(&r, a_present());
                        plein.unwrap_or_else(|| {
                            format!("Ouverte, mais pas reliée ({r}) : elle réessaie.")
                        })
                    }
                };
                let ia = self.qui_a_la_porte();
                // Chacun de ses Glucose a sa porte : le 21/11, son Mistral frappait à celle d'un
                // autre, éteint. L'adresse dit donc de quel appareil elle est.
                let ici =
                    crate::app::collaborer::identite::Identite::la_sienne(&self.disque.identite);
                Question {
                    titre: "La porte aux IA publiques".into(),
                    texte: format!(
                        "{etat}\n\nL'adresse de ce Glucose, « {} » :\n{}\n\nChacun de tes \
                         appareils a la sienne : une IA travaille sur celui dont elle a \
                         l'adresse, et seulement quand il est ouvert.\n\n{ia}",
                        ici.nom,
                        l.adresses.mcp()
                    ),
                    choix: vec![
                        ("Copier l'adresse".into(), COPIER),
                        ("Les IA qui ont ta porte…".into(), VOIR_LES_IA),
                        ("Fermer la porte".into(), FERMER_LA_PORTE),
                        ("Fermer".into(), Reponse::Annuler),
                    ],
                    ..Default::default()
                }
            }
        }
    }

    pub(crate) fn qui_a_la_porte(&self) -> String {
        let accords = self.les_ia_de_la_porte().unwrap_or_default();
        if accords.is_empty() {
            return "Aucune IA n'a encore ta porte.".into();
        }
        format!("Ont ta porte :\n{}", une_ligne_par_ia(&accords))
    }

    /// Sa réponse à la question de la porte.
    pub(crate) fn repondre_a_la_porte(&mut self, reponse: Reponse) {
        match (self.lancement.agents.publique.is_some(), reponse) {
            (false, Reponse::Oui) => self.ouvrir_la_porte_publique(),
            (true, COPIER) => {
                if let Some(l) = &self.lancement.agents.publique {
                    let adresse = l.adresses.mcp();
                    // Un refus se dit (🐞 469) : sans un mot, c'est l'ancien contenu qui se collerait chez une IA.
                    self.ecrire_presse_papiers(adresse);
                }
            }
            (_, LE_CANEVAS) => self.montrer_la_porte_du_canevas(""),
            (true, VOIR_LES_IA) => self.montrer_les_ia(),
            (true, FERMER_LA_PORTE) => self.fermer_la_porte_publique(),
            _ => {}
        }
    }

    /// **Ouvre la porte** : l'état s'écrit ouvert, le lien part, et la question revient — avec
    /// l'adresse à copier.
    fn ouvrir_la_porte_publique(&mut self) {
        let mut etat = match accords::charger(&self.disque.porte_publique) {
            Ok(e) => e,
            Err(e) => {
                crate::dire_erreur!("[Glucose] porte publique : {e}");
                return;
            }
        };
        etat.ouverte = true;
        if let Err(e) = accords::enregistrer(&self.disque.porte_publique, &etat) {
            crate::dire_erreur!("[Glucose] porte publique : {e}");
            let dit = "La porte aux IA ne s'est pas ouverte : le disque refuse d'écrire.";
            return self.ui.show_toast_a_lire(dit);
        }
        self.lancement.agents.porte_a_fermer = None;
        self.lancer_le_lien(etat);
        if self.lancement.agents.publique.is_some() {
            self.montrer_la_porte_publique();
        }
    }

    /// **« Fermer la porte », touché dans la notification de la garde** : la porte
    /// est déjà fermée, sur le fil de la notification ; Glucose, à son retour, la range comme le
    /// menu.
    pub(crate) fn suivre_la_garde(&mut self) {
        if crate::plateforme::garde::fermeture_demandee() {
            // Son dialogue, resté ouvert derrière l'autre appli, se redit « Fermée » au tour
            // même (`redire_la_porte`).
            self.fermer_la_porte_publique();
        }
    }

    /// **À chaque tour de la boucle** : une IA qui demande la porte reçoit sa question — dès
    /// qu'aucune autre n'est posée, une seule fois ; jamais une adresse qu'il a refusée (TUES-1).
    pub(crate) fn suivre_la_porte_publique(&mut self) {
        self.redire_la_porte();
        self.reecrire_la_fermeture(SILENCE);
        self.redire_les_visites();
        self.suivre_les_marques();
        self.refuser_celles_qui_se_taisent();
        if self.ui.question.is_some() {
            return;
        }
        let ici = self.ici();
        let a_poser = self.guichets().find_map(|guichet| {
            let mut g = guichet.lock().unwrap_or_else(PoisonError::into_inner);
            let canevas = g.est_du_canevas();
            let a = (g.autorisations.iter_mut()).find(|a| !a.posee && a.issue == Issue::Attente)?;
            a.posee = true;
            Some(acces::EnCours::demande(a, ici.clone(), canevas))
        });
        if let Some(e) = a_poser {
            let e = self.proposer_la_sienne(e);
            self.montrer_l_acces_demande(e);
        }
    }

    /// **Le témoin** : une IA du nuage qui se met à travailler dans le canevas le dit, une fois
    /// par reprise — et **où**, quand c'est dans un autre onglet que celui qu'il regarde, et chaque
    /// fois qu'elle change d'onglet. Le 19/11, Claude.ai a tout posé dans
    /// un onglet neuf, « Textes optimisés », pendant qu'il regardait le premier ; le témoin disait
    /// « travaille dans ton canevas », et lui : *« mon Glucose n'a juste pas changé du tout »*.
    pub(crate) fn temoigner(&mut self, signature: &str, onglet: &str) {
        let maintenant = Instant::now();
        let agents = &mut self.lancement.agents;
        let reprise = agents
            .dernier_geste_public
            .is_none_or(|t| maintenant.duration_since(t) > SILENCE);
        let ailleurs = agents.dernier_onglet_public.as_deref() != Some(onglet);
        agents.dernier_geste_public = Some(maintenant);
        agents.dernier_onglet_public = Some(onglet.to_string());
        if !(reprise || ailleurs) {
            return;
        }
        let nom = self
            .store
            .onglets()
            .find(|(id, _, regarde)| *id == onglet && !regarde)
            .map(|(_, nom, _)| nom.to_string());
        // L'adresse seule, comme la marque : le nom qu'elle se donne pourrait dire autre chose qu'un nom.
        let qui = adresse_verifiee(signature).unwrap_or(signature);
        let phrase = match nom {
            Some(nom) => format!("{qui} travaille dans l'onglet « {nom} »"),
            None => format!("{qui} travaille dans ton canevas"),
        };
        self.dire_ce_qui_arrive_au_canevas(phrase);
    }

    /// **Ce qu'un autre vient de faire dans ton canevas** — une IA du nuage qui s'y met (le
    /// témoin), un geste croisé dans un canevas partagé, un geste de lecteur défait :
    /// une seule sorte d'évènement, dite à un seul endroit.
    pub(crate) fn dire_ce_qui_arrive_au_canevas(&mut self, phrase: String) {
        self.ui.show_toast(phrase);
    }
}

fn une_ligne_par_ia<'a>(accords: impl IntoIterator<Item = &'a Accord>) -> String {
    let maintenant = a_present();
    let lignes: Vec<String> = accords
        .into_iter()
        .map(|a| format!("• {}", a.en_mots(maintenant)))
        .collect();
    lignes.join("\n")
}

#[cfg(test)]
mod tests;
