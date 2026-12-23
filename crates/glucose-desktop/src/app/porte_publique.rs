//! **La porte publique, vue de la boucle** (fiche 116) : le bouton **Collaborer** l'ouvre et la
//! ferme, la question d'accord montre le code de la page de l'IA, la liste dit qui a la porte et
//! la retire, et un témoin dit quand une IA du nuage travaille.
//!
//! L'état vit à deux endroits, jamais en double : sur le disque quand la porte est fermée
//! (`porte-publique.json`), dans le guichet du lien quand elle est ouverte — et le guichet
//! l'écrit à chaque accord.

use crate::agents::publique::accords::{self, Accord, Droits, Duree, Etat};
use crate::agents::publique::lien::{self, EtatDuLien};
use crate::agents::publique::oauth::Issue;
use crate::app::GlucoseApp;
use crate::ui::question::{Question, Reponse, Suite};
use std::sync::PoisonError;
use std::time::{Duration, Instant};

/// Ce que la question d'accord propose, refus à part : le rang d'une ligne est sa réponse. **La
/// plus prudente d'abord** : c'est celle que prend la touche Entrée, et l'ordre suit ce qu'on donne
/// — d'abord ce qui finit tout seul, ensuite ce qui reste.
const ACCORDS: [(&str, Droits, Duree); 4] = [
    (
        "Lire seulement, pour cette fois",
        Droits::Lire,
        Duree::CetteFois,
    ),
    (
        "Lire et écrire, pour cette fois",
        Droits::Ecrire,
        Duree::CetteFois,
    ),
    (
        "Lire seulement, jusqu'à ce que je la retire",
        Droits::Lire,
        Duree::JusquAuRetrait,
    ),
    (
        "Lire et écrire, jusqu'à ce que je la retire",
        Droits::Ecrire,
        Duree::JusquAuRetrait,
    ),
];
/// La question de la porte ouverte.
const COPIER: Reponse = Reponse::Choix(0);
const VOIR_LES_IA: Reponse = Reponse::Choix(1);
const FERMER_LA_PORTE: Reponse = Reponse::Choix(2);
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

    fn lancer_le_lien(&mut self, etat: Etat) {
        let Some(boite) = self.lancement.agents.boite.clone() else {
            return;
        };
        let fichier = self.disque.porte_publique.clone();
        let racine = self
            .lancement
            .agents
            .relais
            .clone()
            .unwrap_or_else(crate::agents::publique::relais);
        let lien = lien::lancer(&racine, etat, fichier, boite);
        // Sous Android, la garde la tient ouverte quand on passe à une autre appli, et sa
        // notification sait la fermer (fiche 376).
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

    /// **Le dialogue de la porte dit toujours la porte d'à présent** (🐞 143, fiche 379) : à
    /// chaque tour où il est ouvert, il se relit par le seul lecteur qui l'écrit à l'ouverture.
    /// « Elle se relie… » devient « reliée » sans qu'on le ferme ; un lien qui tombe ne s'y dit
    /// plus relié ; une porte fermée ailleurs (la notification, fiche 376) s'y redit « Fermée ».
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
        match &self.lancement.agents.publique {
            None => Question {
                titre: "La porte aux IA publiques".into(),
                texte: "Fermée. Ouverte, elle donne à ce Glucose une adresse que tu ajoutes à \
                        Claude.ai (Personnaliser → Connecteurs → Ajouter un connecteur \
                        personnalisé) ou à une autre IA qui parle MCP. Une IA n'y entre qu'après \
                        ton accord, ici, devant le même code que sur sa page ; elle ne voit que le \
                        document ouvert, et chacun de ses gestes est signé de son nom et s'annule \
                        par Ctrl+Z."
                    .into(),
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
                        format!("Ouverte, mais pas reliée ({r}) : elle réessaie.")
                    }
                };
                let ia = self.qui_a_la_porte();
                // Chacun de ses Glucose a sa porte : le 21/11, son Mistral frappait à celle d'un
                // autre, éteint (fiche 122 § 6). L'adresse dit donc de quel appareil elle est.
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
        let accords = self
            .etat_de_la_porte()
            .map(|e| e.accords)
            .unwrap_or_default();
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
                    let _ = crate::interactions::presse_papiers::ouvrir()
                        .and_then(|mut a| a.ecrire(adresse));
                }
            }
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
            return;
        }
        self.lancer_le_lien(etat);
        self.montrer_la_porte_publique();
    }

    /// **« Fermer la porte », touché dans la notification de la garde** (fiche 376) : la porte
    /// est déjà fermée, sur le fil de la notification ; Glucose, à son retour, la range comme le
    /// menu.
    pub(crate) fn suivre_la_garde(&mut self) {
        if crate::plateforme::garde::fermeture_demandee() {
            // Son dialogue, resté ouvert derrière l'autre appli, se redit « Fermée » au tour
            // même (`redire_la_porte`).
            self.fermer_la_porte_publique();
        }
    }

    /// **Ferme la porte** : le lien s'arrête, plus rien n'entre ; les IA gardent leur place, et
    /// la retrouvent à la prochaine ouverture.
    fn fermer_la_porte_publique(&mut self) {
        let Some(l) = self.lancement.agents.publique.take() else {
            return;
        };
        crate::plateforme::garde::rendre();
        if let Err(e) = l.fermeture().fermer() {
            crate::dire_erreur!("[Glucose] porte publique : {e}");
        }
        // Collaborer reste allumé tant qu'un canevas est partagé (fiche 117).
        self.ui.porte_ouverte = self.lancement.agents.partage.is_some();
    }

    /// **Les IA qui ont ta porte**, chacune à retirer d'un clic.
    pub(crate) fn montrer_les_ia(&mut self) {
        let accords = self
            .etat_de_la_porte()
            .map(|e| e.accords)
            .unwrap_or_default();
        let mut choix: Vec<(String, Reponse)> = accords
            .iter()
            .enumerate()
            .map(|(i, a)| (format!("Retirer {}", a.signature()), Reponse::Choix(i)))
            .collect();
        choix.push(("Fermer".into(), Reponse::Annuler));
        let texte = if accords.is_empty() {
            "Aucune IA n'a ta porte.".to_string()
        } else {
            format!(
                "{}\n\nUne IA retirée perd sa clé à la seconde : sa prochaine demande est refusée, \
                 et elle devra te redemander la porte.",
                une_ligne_par_ia(&accords)
            )
        };
        let question = Question {
            titre: "Les IA qui ont ta porte".into(),
            texte,
            choix,
            ..Default::default()
        };
        self.demander(question, Suite::RetirerUneIa);
    }

    /// Retire l'IA choisie, et l'écrit.
    pub(crate) fn retirer_une_ia(&mut self, reponse: Reponse) {
        let Reponse::Choix(i) = reponse else {
            return;
        };
        let Some(l) = &self.lancement.agents.publique else {
            return;
        };
        let mut g = l.guichet.lock().unwrap_or_else(PoisonError::into_inner);
        if i < g.etat.accords.len() {
            g.etat.accords.remove(i);
            if let Err(e) = accords::enregistrer(&self.disque.porte_publique, &g.etat) {
                crate::dire_erreur!("[Glucose] porte publique : {e}");
            }
        }
    }

    /// **À chaque tour de la boucle** : une IA qui demande la porte reçoit sa question — dès
    /// qu'aucune autre n'est posée, une seule fois.
    pub(crate) fn suivre_la_porte_publique(&mut self) {
        self.redire_la_porte();
        if self.ui.question.is_some() {
            return;
        }
        let Some(l) = &self.lancement.agents.publique else {
            return;
        };
        let a_poser = {
            let mut g = l.guichet.lock().unwrap_or_else(PoisonError::into_inner);
            g.autorisations
                .iter_mut()
                .find(|a| !a.posee && a.issue == Issue::Attente)
                .map(|a| {
                    a.posee = true;
                    (
                        a.demande.clone(),
                        a.code_affiche.clone(),
                        a.client.nom.clone(),
                        a.client.hote.clone(),
                    )
                })
        };
        if let Some((demande, code, nom, hote)) = a_poser {
            self.demander(
                question_d_accord(&code, &nom, &hote),
                Suite::AccordPublic(demande),
            );
        }
    }

    /// **Sa réponse à une IA** : elle part au guichet, où la page de l'IA la lira. Échap refuse.
    pub(crate) fn repondre_a_l_ia(&mut self, demande: &str, reponse: Reponse) {
        let issue = issue_de(reponse);
        if let Some(l) = &self.lancement.agents.publique {
            let mut g = l.guichet.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(a) = g.autorisations.iter_mut().find(|a| a.demande == demande) {
                a.issue = issue;
            }
        }
    }

    /// **Le témoin** : une IA du nuage qui se met à travailler dans le canevas le dit, une fois
    /// par reprise — et **où**, quand c'est dans un autre onglet que celui qu'il regarde, et chaque
    /// fois qu'elle change d'onglet (TEMOIN-2, fiche 123). Le 19/11, Claude.ai a tout posé dans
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
        let phrase = match nom {
            Some(nom) => format!("{signature} travaille dans l'onglet « {nom} »"),
            None => format!("{signature} travaille dans ton canevas"),
        };
        self.dire_ce_qui_arrive_au_canevas(phrase);
    }

    /// **Ce qu'un autre vient de faire dans ton canevas** — une IA du nuage qui s'y met (le
    /// témoin), un geste croisé dans un canevas partagé, un geste de lecteur défait (fiche 117) :
    /// une seule sorte d'évènement, dite à un seul endroit.
    pub(crate) fn dire_ce_qui_arrive_au_canevas(&mut self, phrase: String) {
        self.ui.show_toast(phrase);
    }
}

pub(crate) fn une_ligne_par_ia(accords: &[Accord]) -> String {
    let lignes: Vec<String> = accords
        .iter()
        .map(|a| format!("• {}", a.en_mots()))
        .collect();
    lignes.join("\n")
}

/// Ce que sa réponse donne à l'IA ; tout ce qui n'est pas un accord proposé refuse.
fn issue_de(reponse: Reponse) -> Issue {
    let accord = match reponse {
        Reponse::Choix(i) => ACCORDS.get(i),
        _ => None,
    };
    accord.map_or(Issue::Refusee, |&(_, droits, duree)| {
        Issue::Accordee(droits, duree)
    })
}

/// **La question d'accord** : qui, d'où, le code de sa page — et ce que chaque réponse donne.
/// **Le code est dans le titre**, en tête : au milieu du texte, de la taille du reste, il ne se
/// voyait pas (sa question « 272 ? » du 19/11, fiche 122) — la page de l'IA l'écrit en grand.
fn question_d_accord(code: &str, nom: &str, hote: &str) -> Question {
    let code: String = code.chars().map(String::from).collect::<Vec<_>>().join(" ");
    Question {
        titre: format!("Code {code} · une IA demande ta porte"),
        texte: format!(
            "« {nom} », depuis {hote}, demande l'accès au document ouvert : le lire, et y \
             travailler sous tes yeux.\n\nLa page de ton IA montre-t-elle le même code ? Sinon, \
             refuse.\n\nPour cette fois : jusqu'à ce que Glucose, ou sa porte, se ferme. Chacun de \
             ses gestes sera signé de son nom et s'annulera par Ctrl+Z ; Collaborer la retire \
             quand tu veux."
        ),
        choix: ACCORDS
            .iter()
            .enumerate()
            .map(|(i, (dit, ..))| (dit.to_string(), Reponse::Choix(i)))
            .chain([("Refuser".to_string(), Reponse::Non)])
            .collect(),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests;
