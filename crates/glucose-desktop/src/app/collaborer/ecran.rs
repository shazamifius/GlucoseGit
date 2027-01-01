//! **« Partager », dans l'interface neuve** (fiches 693 et 708) : un panneau qui répond d'abord à « qui le voit ? », puis range ce
//! qu'on peut faire en deux : ce qui se reprend, et la copie qui ne se reprend pas. **Rien ne s'ouvre en touchant une ligne** : elle
//! mène à une phrase et à un bouton qui dit ce qu'il fait.
//!
//! Il ne décide de rien : chaque ligne donne une réponse à « Collaborer » ([`GlucoseApp::repondre_a_collaborer`]), dont les fenêtres
//! disent la suite. Tous ses réglages restent derrière le pied du panneau.

use super::{appareils, changer, donner, CanevasPartage};
use super::{COPIER_ECRIRE, COPIER_LIRE, PARTAGER, PORTE, QUITTER, REJOINDRE};
use crate::app::GlucoseApp;
use crate::icons::IconType;
use crate::ui::context_menu::MenuAction;
use crate::ui::neuve::panneau::{groupe, ligne, Dit, Groupe, Ligne};
use crate::ui::onglets::Invitation;
use crate::ui::question::Reponse;

fn une(r: Reponse, icone: IconType, mot: &str, phrase: impl Into<String>) -> Ligne {
    ligne(MenuAction::Partage(r), icone, mot, phrase)
}

/// La copie : elle vit sa vie dès qu'elle est donnée.
fn une_copie() -> Groupe {
    let phrase = "Une image, un PDF, une page web.";
    let ligne = ligne(
        MenuAction::Exporter,
        IconType::Fichier,
        "Un fichier",
        phrase,
    );
    groupe("Tu en donnes une copie, qui ne se reprend pas", vec![ligne])
}

impl GlucoseApp {
    /// **Ce que dit le panneau « Partager »** à cet instant.
    pub(crate) fn dire_le_partage(&self) -> Dit {
        let mut dit = match &self.lancement.agents.partage {
            Some(cp) => self.partage_a_plusieurs(cp),
            None => self.partage_seul(),
        };
        // Ce qui vient d'avoir lieu se dit là où on l'a fait.
        if let Some(note) = self.ui.neuve.as_ref().and_then(|n| n.note.clone()) {
            dit.phrase = note;
        }
        dit
    }

    fn partage_seul(&self) -> Dit {
        let une_ia = self.lancement.agents.publique.is_some();
        let titre = match une_ia {
            true => "Une IA d'internet peut y entrer",
            false => "Personne d'autre ne le voit",
        };
        // Claude Code, sur cette machine, le lit déjà : le taire serait mentir.
        let phrase = match !cfg!(target_os = "android") && !self.qui_a_ton_accord().is_empty() {
            true => "Sauf les programmes à qui tu as dit oui.",
            false => "Rien ne part avant que tu aies choisi.",
        };
        let deja = self.salle_du_document().is_some() || self.salle_de_cote().is_some();
        let a_plusieurs = if deja {
            let phrase = "Il a déjà son partage : les autres t'y attendent.";
            vec![ligne(
                MenuAction::Collaborer,
                IconType::Personnes,
                "Y revenir",
                phrase,
            )]
        } else {
            let inviter = |i| MenuAction::Inviter(i);
            vec![
                ligne(
                    inviter(Invitation::Ecrire),
                    IconType::Personnes,
                    "Écrire à plusieurs",
                    "Qui a le code lit et écrit ici, avec toi.",
                ),
                ligne(
                    inviter(Invitation::Montrer),
                    IconType::Oeil,
                    "Montrer",
                    "Qui a le code regarde, sans rien toucher.",
                ),
            ]
        };
        let mut suite = a_plusieurs;
        suite.push(self.la_ligne_des_ia());
        Dit {
            titre: titre.into(),
            phrase: phrase.into(),
            groupes: vec![
                groupe("Ils voient la suite, et cela se reprend", suite),
                une_copie(),
            ],
            pied: vec![
                (MenuAction::Partage(REJOINDRE), "J'ai reçu un code"),
                (MenuAction::Collaborer, "Tous les réglages"),
            ],
        }
    }

    fn la_ligne_des_ia(&self) -> Ligne {
        let phrase = match self.lancement.agents.publique {
            Some(_) => "L'accès des IA est ouvert.",
            None => "Tu choisis ce qu'elle voit.",
        };
        une(PORTE, IconType::Etincelle, "Une IA", phrase)
    }

    fn partage_a_plusieurs(&self, cp: &CanevasPartage) -> Dit {
        let noms: Vec<&str> = cp.presents().iter().map(|p| p.nom.as_str()).collect();
        let titre = match &noms[..] {
            [] => "Partagé ; personne d'autre n'est là".to_string(),
            [un] => format!("{un} est là, avec toi"),
            [un, deux] => format!("{un} et {deux} sont là, avec toi"),
            [un, autres @ ..] => format!("{un} et {} autres sont là", autres.len()),
        };
        let mut codes = Vec::new();
        if donner::la_salle_existe(cp) && appareils::gere_les_codes(cp) {
            if cp.code.peut_ecrire() {
                let phrase = "Le copier. Qui l'a lit et écrit ici.";
                codes.push(une(
                    COPIER_ECRIRE,
                    IconType::Crayon,
                    "Le code pour écrire",
                    phrase,
                ));
            }
            let phrase = "Le copier. Qui l'a regarde, et ne touche à rien.";
            codes.push(une(
                COPIER_LIRE,
                IconType::Oeil,
                "Le code pour regarder",
                phrase,
            ));
            if cp.code.peut_ecrire() {
                let phrase = "Ceux d'avant ne marcheront plus.";
                codes.push(une(
                    changer::CHANGER,
                    IconType::Changer,
                    "Changer les codes",
                    phrase,
                ));
            }
        }
        let mut groupes = vec![groupe("Qui a un code peut entrer", codes)];
        groupes.push(groupe("", vec![self.la_ligne_des_ia()]));
        groupes.push(une_copie());
        Dit {
            titre,
            phrase: self.ou_en_est_le_lien(cp),
            groupes,
            pied: vec![
                (MenuAction::Partage(QUITTER), "Quitter le partage"),
                (MenuAction::Collaborer, "Tous les réglages"),
            ],
        }
    }

    /// **L'étape d'avant** : ce que créer un code fera, et le bouton qui le fait.
    pub(crate) fn dire_l_invitation(&self, invitation: Invitation) -> Dit {
        let (titre, phrase, mot, dessous) = match invitation {
            Invitation::Ecrire => (
                "Écrire à plusieurs",
                "Ce que les autres changent se retrouve.",
                "Créer le code et le copier",
                "Tu le donnes à qui tu veux.",
            ),
            Invitation::Montrer => (
                "Montrer",
                "Qui regarde peut en garder une copie.",
                "Créer les codes",
                "Puis copie « Le code pour regarder ».",
            ),
        };
        Dit {
            titre: titre.into(),
            phrase: phrase.into(),
            groupes: vec![groupe(
                "",
                vec![une(PARTAGER, IconType::Partager, mot, dessous)],
            )],
            pied: vec![(MenuAction::Partager, "Retour")],
        }
    }

    /// Une ligne du panneau touchée. Copier un code laisse le panneau ouvert, qui le dit ; le reste a sa fenêtre.
    pub(crate) fn repondre_au_panneau(&mut self, reponse: Reponse) {
        if !matches!(reponse, COPIER_ECRIRE | COPIER_LIRE) {
            return self.repondre_a_collaborer(reponse);
        }
        let note = self.copier_et_dire(reponse);
        if let Some(n) = &mut self.ui.neuve {
            n.note = note;
        }
        self.ouvrir_partager();
    }
}

#[cfg(test)]
mod tests;
