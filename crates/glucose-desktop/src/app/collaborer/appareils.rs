//! **Collaborer › Les accès › Qui est entré** (fiche 262, demande du 24/11 : *« tout les lien
//! actuellement en ligne ou non »*, *« fermer la porte a tel ou tel personne si tu es admin »*).
//! La salle tient la liste et refuse à l'entrée ; ici, la montrer et le lui demander. Les codes
//! restent les mêmes pour tous : c'est à un **appareil** qu'on ferme la porte.

use super::identite::Identite;
use super::CanevasPartage;
use crate::app::GlucoseApp;
use crate::salle::lien::appareils::{self, Appareil, Liste, Mot};
use crate::salle::lien::{self, Lien, Moi, Ordre};
use crate::ui::onglets::MenuDesOnglets;
use crate::ui::question::{Famille, Question, Reponse, Suite};
use glucose_core::salle::code::Code;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) const QUI: Reponse = Reponse::Choix(24);
pub(super) const NOUVEAUX: Reponse = Reponse::Choix(25);
const CONFIRMER: Reponse = Reponse::Choix(26);
const IA_LIBRES: Reponse = Reponse::Choix(27);
const IA_SUR_DEMANDE: Reponse = Reponse::Choix(28);
const OUVRIR_QUAND_MEME: Reponse = Reponse::Choix(43);
const DEMANDE_RECUE: &str =
    "Un appareil demande à brancher une IA : Collaborer → Les accès → Qui est entré.";
const TITRE: &str = "Collaborer › Les accès › Qui est entré";
const RETOUR: &str = "Retour";
/// Ce que la fenêtre montre au plus : les derniers venus ; au-delà, elle le dit.
const MONTRES: usize = 12;

/// Ce que l'administrateur a reçu de la salle, et à qui il s'apprête à fermer la porte.
#[derive(Default)]
pub struct QuiEntre {
    /// La salle a un administrateur : les codes sont son affaire.
    pub(super) administree: bool,
    /// Ce relais sait effacer un canevas : il l'a dit à l'entrée (fiche 503).
    pub(super) sait_effacer: bool,
    /// L'administrateur n'a pas autorisé d'IA sur cet appareil.
    ia_refusee: bool,
    /// La demande est partie : une seule par séance.
    ia_demandee: bool,
    pub(super) liste: Option<Liste>,
    /// Ceux qui étaient là quand on l'a demandée pour « Partager » ; `None`, le panneau est fermé.
    pub(super) demandee_avec: Option<Vec<String>>,
    vise: Option<String>,
}

/// **Le secret de cet appareil**, gardé à côté de son identité ; tiré au premier partage.
pub(super) fn graine(chemin: &Path) -> Option<[u8; 32]> {
    if let Some(lue) = std::fs::read(chemin).ok().and_then(|o| o.try_into().ok()) {
        return Some(lue);
    }
    let tiree = crate::plateforme::hasard::octets::<32>().ok()?;
    std::fs::create_dir_all(chemin.parent()?).ok()?;
    std::fs::write(chemin, tiree).ok()?;
    Some(tiree)
}

pub(super) fn nom(a: &Appareil) -> String {
    a.nom.clone().unwrap_or_else(|| {
        let debut: String = a.id.chars().take(4).collect();
        format!("Appareil {debut}")
    })
}

/// Quand on l'a vu, en mots ; rien si la salle ne le sait pas : un zéro se lisait « il y a 20819 j ».
pub(super) fn vu(maintenant: u64, vu: u64) -> Option<String> {
    let minutes = maintenant.saturating_sub(vu) / 60_000;
    (vu > 0).then(|| match minutes {
        0 => "vu à l'instant".into(),
        1..=59 => format!("vu il y a {minutes} min"),
        60..=1439 => format!("vu il y a {} h", minutes / 60),
        1440..=2879 => "vu hier".into(),
        _ => format!("vu il y a {} j", minutes / 1440),
    })
}

fn ligne(a: &Appareil, maintenant: u64) -> String {
    let grade = match a.grade.as_str() {
        "admin" => "administre",
        "ecrit" => "travaille",
        _ => "regarde",
    };
    let la = match a.banni {
        true => Some("accès fermé".into()),
        false if a.en_ligne => Some("en ligne".into()),
        false => vu(maintenant, a.vu),
    };
    let la = la.map_or_else(String::new, |la| format!(", {la}"));
    let ia = match a.ia {
        1 => ", demande à brancher une IA",
        2 => ", IA autorisées",
        _ => "",
    };
    format!("• {} — {grade}{la}{ia}", nom(a))
}

/// **La page** : le texte et les boutons. Pure.
fn page(liste: Option<&Liste>, maintenant: u64) -> (String, Vec<(String, Reponse)>) {
    let mut choix: Vec<(String, Reponse)> = Vec::new();
    let texte = match liste {
        None => "Le partage répond…".to_string(),
        Some(l) => {
            let mut lignes = Vec::new();
            for (rang, a) in l.appareils.iter().take(MONTRES).enumerate() {
                lignes.push(ligne(a, maintenant));
                if a.banni {
                    let reponse = Reponse::De(Famille::AppareilARouvrir, rang);
                    choix.push((format!("Rouvrir à {}", nom(a)), reponse));
                } else if a.grade != "admin" {
                    if !l.ia_libre && a.ia == 1 {
                        let reponse = Reponse::De(Famille::IaPermise, rang);
                        choix.push((format!("Laisser {} brancher une IA", nom(a)), reponse));
                    } else if !l.ia_libre && a.ia == 2 {
                        let reponse = Reponse::De(Famille::IaRefusee, rang);
                        choix.push((format!("Retirer les IA à {}", nom(a)), reponse));
                    }
                    let reponse = Reponse::De(Famille::AppareilAFermer, rang);
                    choix.push((format!("Fermer l'accès à {}…", nom(a)), reponse));
                }
            }
            let autres = l.appareils.len().saturating_sub(MONTRES);
            if autres > 0 {
                lignes.push(format!("… et {autres} plus anciens."));
            }
            if l.anonymes > 0 {
                lignes.push(match l.anonymes {
                    1 => "Et une connexion d'un Glucose plus ancien, sans nom : fermer l'accès à quelqu'un la fait sortir aussi.".into(),
                    n => format!("Et {n} connexions d'un Glucose plus ancien, sans nom : fermer l'accès à quelqu'un les fait sortir aussi."),
                });
            }
            if !l.nouveaux {
                lignes.push("\nL'accès est fermé aux appareils jamais vus.".into());
                choix.push(("Laisser entrer de nouveaux appareils".into(), NOUVEAUX));
            }
            choix.push(if l.ia_libre {
                (
                    "IA des invités : libres. Demander ton accord".into(),
                    IA_SUR_DEMANDE,
                )
            } else {
                (
                    "IA des invités : sur demande. Les laisser libres".into(),
                    IA_LIBRES,
                )
            });
            lignes.join("\n")
        }
    };
    choix.push((RETOUR.into(), super::acces::ACCES));
    choix.push(("Fermer".into(), Reponse::Annuler));
    (texte, choix)
}

/// **Qui gère les codes** (demande du 24/11 : *« le bouton collaborer il faut que ce soit que TOUT
/// les administateur »*) : l'administrateur ; dans une salle qui n'en a pas, chacun, comme avant —
/// sans quoi personne n'y changerait plus rien.
pub(super) fn gere_les_codes(cp: &CanevasPartage) -> bool {
    cp.code.peut_administrer() || !cp.qui_entre.administree
}

/// A-t-on fermé la porte à un appareil de cette salle ?
fn quelqu_un_est_dehors(cp: &CanevasPartage) -> bool {
    let liste = cp.qui_entre.liste.as_ref();
    liste.is_some_and(|l| l.appareils.iter().any(|a| a.banni))
}

/// **Rouvrir aux nouveaux laisse revenir celui qu'on a mis dehors** (🐞 324) : la salle ne le reconnaît qu'à ce qu'il dit de lui,
/// et il a toujours le code. Seuls des codes neufs l'écartent pour de bon.
fn question_des_nouveaux() -> Question {
    Question {
        titre: "Laisser entrer de nouveaux appareils".into(),
        texte: "Un appareil à qui tu as fermé l'accès a encore le code : ouvert aux nouveaux, l'accès le laisse revenir sous un autre nom. Pour l'écarter pour de bon, change les codes, et donne les nouveaux à qui doit rester."
            .into(),
        choix: vec![
            ("Changer les codes…".into(), super::changer::CHANGER),
            ("Laisser entrer quand même".into(), OUVRIR_QUAND_MEME),
            (RETOUR.into(), QUI),
        ],
        ..Default::default()
    }
}

impl GlucoseApp {
    /// « Changer les codes… » est-il dans ma fenêtre de Collaborer.
    pub(crate) fn peut_changer_les_codes(&self) -> bool {
        (self.lancement.agents.partage.as_ref())
            .is_some_and(|cp| gere_les_codes(cp) && cp.code.peut_ecrire())
    }

    /// Ce que la salle dit d'elle et des accords pour les IA.
    pub(super) fn la_salle_dit(&mut self, mot: Mot) {
        let Some(cp) = self.lancement.agents.partage.as_mut() else {
            return;
        };
        let admin = cp.code.peut_administrer();
        let toast = match mot {
            Mot::Etat {
                administree,
                ia,
                demandes,
                efface,
            } => {
                cp.qui_entre.administree = administree;
                cp.qui_entre.sait_effacer = efface;
                cp.qui_entre.ia_refusee = !ia;
                (admin && demandes > 0).then_some(DEMANDE_RECUE)
            }
            Mot::Droit(ia) => {
                let rendu = std::mem::replace(&mut cp.qui_entre.ia_refusee, !ia) && ia;
                cp.qui_entre.ia_demandee &= !ia;
                rendu.then_some("L'administrateur autorise les IA sur cet appareil.")
            }
            Mot::Demande => admin.then_some(DEMANDE_RECUE),
        };
        if let Some(t) = toast {
            self.ui.show_toast_a_lire(t);
        }
    }

    /// **Une IA veut travailler ici : l'administrateur l'a-t-il permis à cet appareil ?** (ses
    /// mots du 24/11 : sinon *« ils doivent demander acces »*, *« une notification depuis
    /// Glucose »*). Sinon la demande part, une fois. C'est Glucose qui tient ce refus : la salle
    /// ne distingue pas le geste d'une IA de celui d'une main.
    pub(crate) fn les_ia_sont_refusees_ici(&mut self) -> bool {
        let Some(cp) = self.lancement.agents.partage.as_mut() else {
            return false;
        };
        if !cp.qui_entre.ia_refusee {
            return false;
        }
        if !std::mem::replace(&mut cp.qui_entre.ia_demandee, true) {
            cp.lien.envoyer(Ordre::Admin(appareils::dire_ia_demande()));
            self.ui.show_toast_a_lire(
                "Une IA veut travailler ici : ta demande est partie à l'administrateur.",
            );
        }
        true
    }

    /// Le fil vers la salle de ce code, depuis ce numéro.
    pub(super) fn relier(&self, code: Code, depuis: u64) -> Result<Lien, String> {
        self.relier_dans(code, depuis, None)
    }

    /// Le même, pour un canevas jamais ouvert ici : il n'entre que s'il tient en mémoire (🐞 540).
    pub(super) fn relier_pour_entrer(&self, code: Code) -> Result<Lien, String> {
        self.relier_dans(code, 0, Some(self.disque.machine))
    }

    fn relier_dans(
        &self,
        code: Code,
        depuis: u64,
        machine: Option<crate::memoire::Machine>,
    ) -> Result<Lien, String> {
        let boite = self.lancement.agents.boite.clone();
        let boite = boite.ok_or(super::PAS_DE_RESEAU)?;
        let racine = (self.le_relais()).map_err(|raison| format!("Pas de partage : {raison}."))?;
        Ok(lien::lancer(
            &racine,
            code,
            depuis,
            boite,
            self.cet_appareil(),
            lien::Dossiers {
                lettres: Some(self.disque.lettres.clone()),
                registres: Some(self.disque.registres.clone()),
                machine,
            },
        ))
    }

    /// Le secret de cet appareil, d'où se tirent ceux qu'il présente.
    pub(in crate::app) fn la_graine(&self) -> Option<[u8; 32]> {
        graine(&self.disque.identite.with_file_name("appareil"))
    }

    /// Comment cet appareil se présente à une salle : son secret, son nom et sa couleur.
    fn cet_appareil(&self) -> Moi {
        let identite = Identite::la_sienne(&self.disque.identite);
        Moi {
            graine: self.la_graine(),
            nom: identite.nom,
            couleur: identite.couleur as u8,
        }
    }

    fn montrer_qui_est_entre(&mut self) {
        let Some(cp) = self.lancement.agents.partage.as_ref() else {
            return;
        };
        let maintenant = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        let (texte, choix) = page(cp.qui_entre.liste.as_ref(), maintenant);
        let question = Question {
            titre: TITRE.into(),
            texte,
            choix,
            ..Default::default()
        };
        self.demander(question, Suite::Collaborer);
    }

    /// La liste arrive : elle se garde, et la page ouverte se récrit.
    pub(super) fn recevoir_les_appareils(&mut self, liste: Liste) {
        let Some(cp) = self.lancement.agents.partage.as_mut() else {
            return;
        };
        cp.qui_entre.liste = Some(liste);
        if self.ui.onglets.menu == Some(MenuDesOnglets::Partager) {
            self.sonder();
        }
        if matches!(&self.ui.question, Some((q, _)) if q.titre == TITRE) {
            self.montrer_qui_est_entre();
            self.sonder();
        }
    }

    pub(super) fn dire_a_la_salle(&mut self, message: String) {
        if let Some(cp) = self.lancement.agents.partage.as_ref() {
            cp.lien.envoyer(Ordre::Admin(message));
        }
    }

    fn appareil_du_rang(&self, rang: usize) -> Option<Appareil> {
        let cp = self.lancement.agents.partage.as_ref()?;
        cp.qui_entre.liste.as_ref()?.appareils.get(rang).cloned()
    }

    /// Avant de fermer : ce que ça fait, et ce que ça ne fait pas.
    fn demander_de_fermer_a(&mut self, rang: usize) {
        let Some(a) = self.appareil_du_rang(rang) else {
            return;
        };
        let qui = nom(&a);
        if let Some(cp) = self.lancement.agents.partage.as_mut() {
            cp.qui_entre.vise = Some(a.id);
        }
        let question = Question {
            titre: format!("Fermer l'accès à {qui}"),
            texte: "Cet appareil sort et n'entre plus ; les codes des autres ne changent pas. Pour qu'il ne revienne pas sous une identité neuve, l'accès se ferme aussi aux appareils jamais vus : tu le rouvres d'un clic quand tu veux. Ce que cet appareil a déjà reçu y reste."
                .into(),
            choix: vec![("Fermer l'accès".into(), CONFIRMER), (RETOUR.into(), QUI)],
            ..Default::default()
        };
        self.demander(question, Suite::Collaborer);
    }

    /// Les réponses de ces deux pages ; rend `false` si elle n'est pas pour elles.
    pub(super) fn repondre_a_qui_entre(&mut self, reponse: Reponse) -> bool {
        let Some(cp) = self.lancement.agents.partage.as_mut() else {
            return false;
        };
        if !cp.code.peut_administrer() {
            return false;
        }
        let message = match reponse {
            QUI => appareils::dire_qui(),
            NOUVEAUX if quelqu_un_est_dehors(cp) => {
                self.demander(question_des_nouveaux(), Suite::Collaborer);
                return true;
            }
            NOUVEAUX | OUVRIR_QUAND_MEME => appareils::dire_ouvrir_aux_nouveaux(),
            IA_LIBRES => appareils::dire_ia_libre(true),
            IA_SUR_DEMANDE => appareils::dire_ia_libre(false),
            Reponse::De(famille @ (Famille::IaPermise | Famille::IaRefusee), rang) => {
                match self.appareil_du_rang(rang) {
                    Some(a) => appareils::dire_ia_accord(&a.id, famille == Famille::IaPermise),
                    None => return true,
                }
            }
            CONFIRMER => match cp.qui_entre.vise.take() {
                Some(id) => appareils::dire_bannir(&id),
                None => return true,
            },
            Reponse::De(Famille::AppareilAFermer, rang) => {
                self.demander_de_fermer_a(rang);
                return true;
            }
            Reponse::De(Famille::AppareilARouvrir, rang) => match self.appareil_du_rang(rang) {
                Some(a) => appareils::dire_pardonner(&a.id),
                None => return true,
            },
            _ => return false,
        };
        self.dire_a_la_salle(message);
        // Demandé depuis « Partager » : sa liste dira ce qui a changé.
        if self.ui.neuve.is_some() && matches!(reponse, CONFIRMER | NOUVEAUX | OUVRIR_QUAND_MEME) {
            self.montrer_le_partage(None);
            return true;
        }
        self.montrer_qui_est_entre();
        true
    }
}

#[cfg(test)]
mod tests;
