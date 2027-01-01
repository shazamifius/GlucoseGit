//! **« Partager », dans l'interface neuve** (fiches 693 et 708) : un panneau qui répond d'abord à « qui le voit ? », puis range ce
//! qu'on peut faire en deux : ce qui se reprend, et la copie qui ne se reprend pas. **Rien ne s'ouvre en touchant une ligne** : elle
//! mène à une phrase et à un bouton qui dit ce qu'il fait.
//!
//! Il ne décide de rien : chaque ligne donne une réponse à « Collaborer » ([`GlucoseApp::repondre_a_collaborer`]), dont les fenêtres
//! disent la suite. Tous ses réglages restent derrière le pied du panneau.

mod qui;

use super::{appareils, changer, donner, effacer, CanevasPartage};
use super::{COPIER_ECRIRE, COPIER_LIRE, PARTAGER, PORTE, QUITTER, REJOINDRE};
use super::{PARTAGER_ADMIN, PARTAGER_LIRE};
use crate::app::GlucoseApp;
use crate::icons::IconType;
use crate::typography::Face;
use crate::ui::context_menu::MenuAction;
use crate::ui::neuve::panneau::{groupe, ligne, Dit, Groupe, Ligne};
use crate::ui::onglets::Invitation;
use crate::ui::question::Reponse;
use glucose_core::salle::code::Code;

/// La place d'une phrase sous le titre, en points, et son corps : au-delà elle se couperait.
const PLACE: f32 = 316.0;
const CORPS: f32 = 12.5;

fn une(r: Reponse, icone: IconType, mot: &str, phrase: impl Into<String>) -> Ligne {
    ligne(MenuAction::Partage(r), icone, mot, phrase)
}

fn arreter(r: Reponse, phrase: &str) -> Ligne {
    une(r, IconType::Arreter, "Arrêter de partager", phrase)
}

/// **Les codes qu'on donne** ; celui de ses autres appareils est aux accès, derrière. Fermée aux nouveaux, la salle n'en
/// accepterait aucun : la ligne qui la rouvre prend leur place.
fn les_codes(cp: &CanevasPartage) -> Groupe {
    let fermee = cp.qui_entre.liste.as_ref().is_some_and(|l| !l.nouveaux);
    if fermee && cp.code.peut_administrer() {
        let phrase = "Pour l'instant, un code n'y suffit plus.";
        let mot = "Laisser entrer les nouveaux";
        let rouvrir = une(appareils::NOUVEAUX, IconType::Inviter, mot, phrase);
        return groupe("Fermé à qui n'est jamais venu", vec![rouvrir]);
    }
    let mut codes = Vec::new();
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
    groupe("Qui a un code peut entrer", codes)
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
        // Le sien : celui d'un autre, qui portait son nom, ne montre ce document à personne. Il se rejoint par « J'ai reçu un code ».
        let sien = (self.salle_du_document()).and_then(|s| Code::lire_le_texte(&s.code));
        let titre = match une_ia {
            true => qui::UNE_IA_PEUT,
            false if sien.is_some() => "Partagé, mais tu n'y es plus",
            false => "Personne d'autre ne le voit",
        };
        // Claude Code, sur cette machine, le lit déjà : le taire serait mentir.
        let phrase = match (self.un_programme_le_lit(), sien.is_some()) {
            (true, false) if !une_ia => "Sauf les programmes à qui tu as dit oui.",
            (true, _) => "Les programmes à qui tu as dit oui le lisent.",
            (false, true) => "Les autres n'ont plus ce que tu écris.",
            (false, false) if une_ia => "Tu peux lui fermer la porte, plus bas.",
            (false, false) => "Rien ne part avant que tu aies choisi.",
        };
        let ce_qu_ils_voient = match sien {
            Some(_) => "",
            None => "Ils voient ce que tu changes, et tu peux arrêter.",
        };
        let a_plusieurs = if let Some(code) = sien {
            let phrase = match code.peut_administrer() {
                true => "De là, tu peux aussi arrêter ce partage.",
                false => "Il a déjà son partage : les autres t'y attendent.",
            };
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
        let mut groupes = vec![groupe(ce_qu_ils_voient, suite), une_copie()];
        if une_ia {
            let phrase = "Sa porte se ferme ; rien n'est effacé.";
            groupes.push(groupe("", vec![arreter(effacer::FERMER_LA_PORTE, phrase)]));
        }
        Dit {
            titre: titre.into(),
            phrase: phrase.into(),
            groupes,
            pied: vec![
                (MenuAction::Partage(REJOINDRE), "J'ai reçu un code"),
                (MenuAction::Collaborer, "Tous les réglages"),
            ],
        }
    }

    /// Un programme de cette machine, à qui on a dit oui.
    fn un_programme_le_lit(&self) -> bool {
        !cfg!(target_os = "android") && !self.qui_a_ton_accord().is_empty()
    }

    fn la_ligne_des_ia(&self) -> Ligne {
        let phrase = match self.lancement.agents.publique {
            Some(_) => "L'accès des IA est ouvert.",
            None if self.le_canevas_a_des_ia() => "Avec ton accord, une ou plusieurs y entrent.",
            None if self.un_programme_le_lit() => "Celles de cet appareil ont ton oui.",
            None => "Tu choisis ce qu'elle voit.",
        };
        une(PORTE, IconType::Etincelle, "Une IA", phrase)
    }

    /// **Partagé** : qui le voit, les codes à donner, puis de quoi arrêter.
    fn partage_a_plusieurs(&self, cp: &CanevasPartage) -> Dit {
        let (titre, gens) = self.qui_y_a_acces(cp);
        let existe = donner::la_salle_existe(cp);
        let phrase = match existe {
            true => self.ou_en_est_le_lien(cp),
            false => "Le code vient dès que Glucose est relié.".into(),
        };
        let gere = existe && appareils::gere_les_codes(cp);
        let mut pied = vec![(MenuAction::Collaborer, "Tous les réglages")];
        if gere && cp.code.peut_ecrire() {
            pied.insert(
                0,
                (MenuAction::Partage(changer::CHANGER), "Changer les codes"),
            );
        }
        let mut une_copie = une_copie().lignes;
        for l in &mut une_copie {
            l.phrase = "Une copie, qui ne se reprend pas.".into();
        }
        une_copie.insert(0, self.la_ligne_des_ia());
        let mut groupes = vec![groupe("Touche un nom pour changer son accès.", gens)];
        if gere {
            groupes.push(les_codes(cp));
        }
        groupes.push(groupe("", une_copie));
        let fin = match effacer::arreter_se_montre(cp) {
            true => arreter(effacer::EFFACER, "Chacun garde ce qu'il a déjà."),
            false => une(
                QUITTER,
                IconType::Quitter,
                "Quitter le partage",
                "Tu gardes ta copie ; les autres continuent.",
            ),
        };
        groupes.push(groupe("", vec![fin]));
        Dit {
            titre,
            phrase,
            groupes,
            pied,
        }
    }

    /// **L'étape d'avant** : ce que créer un code fera, et le bouton qui le fait.
    pub(crate) fn dire_l_invitation(&self, invitation: Invitation) -> Dit {
        let creer = "Créer le code et le copier";
        let (titre, phrase, lignes) = match invitation {
            Invitation::Ecrire => (
                "Écrire à plusieurs",
                "Ce que les autres changent se retrouve.",
                vec![
                    une(
                        PARTAGER,
                        IconType::Partager,
                        creer,
                        "Tu le donnes à qui tu veux.",
                    ),
                    ligne(
                        MenuAction::Inviter(Invitation::MonAppareil),
                        IconType::Appareils,
                        "C'est pour mon autre appareil",
                        "Un autre code, pour toi seul.",
                    ),
                ],
            ),
            // Donné à un ami par mégarde, ce code lui laisse tout : il dit ce qu'il permet avant d'exister. Au téléphone, la
            // seconde ligne est là où le doigt vient de toucher : deux touchers de suite n'y créent rien.
            Invitation::MonAppareil => (
                "Pour mon autre appareil",
                "Ce code peut tout, même arrêter le partage.",
                vec![
                    une(
                        PARTAGER_ADMIN,
                        IconType::Appareils,
                        "Créer mon code et le copier",
                        "Ne le donne à personne, même à un ami.",
                    ),
                    ligne(
                        MenuAction::Inviter(Invitation::Ecrire),
                        IconType::Personnes,
                        "C'est pour quelqu'un d'autre",
                        "Un code pour lire et écrire, sans le reste.",
                    ),
                ],
            ),
            Invitation::Montrer => (
                "Montrer",
                "Qui regarde peut en garder une copie.",
                vec![une(
                    PARTAGER_LIRE,
                    IconType::Partager,
                    creer,
                    "Qui l'a regarde, sans rien toucher.",
                )],
            ),
        };
        Dit {
            titre: titre.into(),
            phrase: phrase.into(),
            groupes: vec![groupe("", lignes)],
            pied: vec![(MenuAction::Partager, "Retour")],
        }
    }

    /// **Montre où en est le partage**, avec ce qui vient d'avoir lieu : le panneau de l'interface neuve, ou la fenêtre de
    /// l'ancienne. Une phrase que le panneau couperait — un code qui n'a pas pu se copier — se lit dans la fenêtre.
    pub(super) fn montrer_le_partage(&mut self, note: Option<String>) {
        let typo = &self.renderer.typography;
        let tient = |n: &str| {
            let large = typo.measure_text(n, CORPS, Face::Regular).0;
            !n.contains('\n') && large <= PLACE
        };
        let entiere = note.as_deref().is_none_or(tient);
        let Some(n) = self.ui.neuve.as_mut().filter(|_| entiere) else {
            return self.montrer_collaborer_avec(note);
        };
        n.note = note;
        self.ouvrir_partager();
    }

    /// Une ligne du panneau touchée. Copier un code laisse le panneau ouvert, qui le dit ; le reste a sa fenêtre.
    pub(crate) fn repondre_au_panneau(&mut self, reponse: Reponse) {
        if !matches!(reponse, COPIER_ECRIRE | COPIER_LIRE) {
            return self.repondre_a_collaborer(reponse);
        }
        let note = self.copier_et_dire(reponse);
        self.montrer_le_partage(note);
    }
}

#[cfg(test)]
mod tests;
