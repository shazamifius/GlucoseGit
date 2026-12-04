//! **Collaborer › Les accès › Qui est entré** (fiche 262, ses mots du 24/11 : *« tout les lien
//! actuellement en ligne ou non »*, *« fermer la porte a tel ou tel personne si tu es admin »*).
//! La salle tient la liste et refuse à l'entrée ; ici, la montrer et le lui demander. Les codes
//! restent les mêmes pour tous : c'est à un **appareil** qu'on ferme la porte.

use super::identite::Identite;
use super::CanevasPartage;
use crate::app::GlucoseApp;
use crate::salle::lien::appareils::{self, Appareil, Liste};
use crate::salle::lien::{self, Lien, Moi, Ordre};
use crate::ui::question::{Question, Reponse, Suite};
use glucose_core::salle::code::Code;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) const QUI: Reponse = Reponse::Choix(24);
const NOUVEAUX: Reponse = Reponse::Choix(25);
const CONFIRMER: Reponse = Reponse::Choix(26);
/// « Fermer la porte à cet appareil » : `FERMER_A + rang` dans la liste reçue.
const FERMER_A: usize = 200;
/// « La lui rouvrir » : `ROUVRIR_A + rang`.
const ROUVRIR_A: usize = 300;
const TITRE: &str = "Collaborer › Les accès › Qui est entré";
const RETOUR: &str = "Retour";
/// Ce que la fenêtre montre au plus : les derniers venus ; au-delà, elle le dit.
const MONTRES: usize = 12;

/// Ce que l'administrateur a reçu de la salle, et à qui il s'apprête à fermer la porte.
#[derive(Default)]
pub struct QuiEntre {
    /// La salle a un administrateur : les codes sont son affaire.
    pub(super) administree: bool,
    liste: Option<Liste>,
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

fn nom(a: &Appareil) -> String {
    a.nom.clone().unwrap_or_else(|| {
        let debut: String = a.id.chars().take(4).collect();
        format!("Appareil {debut}")
    })
}

fn depuis(maintenant: u64, vu: u64) -> String {
    let minutes = maintenant.saturating_sub(vu) / 60_000;
    match minutes {
        0 => "à l'instant".into(),
        1..=59 => format!("il y a {minutes} min"),
        60..=1439 => format!("il y a {} h", minutes / 60),
        _ => format!("il y a {} j", minutes / 1440),
    }
}

fn ligne(a: &Appareil, maintenant: u64) -> String {
    let grade = match a.grade.as_str() {
        "admin" => "administre",
        "ecrit" => "travaille",
        _ => "regarde",
    };
    let la = if a.banni {
        "porte fermée".into()
    } else if a.en_ligne {
        "en ligne".into()
    } else {
        format!("vu {}", depuis(maintenant, a.vu))
    };
    format!("• {} — {grade}, {la}", nom(a))
}

/// **La page** : le texte et les boutons. Pure.
fn page(liste: Option<&Liste>, maintenant: u64) -> (String, Vec<(String, Reponse)>) {
    let mut choix: Vec<(String, Reponse)> = Vec::new();
    let texte = match liste {
        None => "La salle répond…".to_string(),
        Some(l) => {
            let mut lignes = Vec::new();
            for (rang, a) in l.appareils.iter().take(MONTRES).enumerate() {
                lignes.push(ligne(a, maintenant));
                if a.banni {
                    let reponse = Reponse::Choix(ROUVRIR_A + rang);
                    choix.push((format!("Rouvrir à {}", nom(a)), reponse));
                } else if a.grade != "admin" {
                    let reponse = Reponse::Choix(FERMER_A + rang);
                    choix.push((format!("Fermer la porte à {}…", nom(a)), reponse));
                }
            }
            let autres = l.appareils.len().saturating_sub(MONTRES);
            if autres > 0 {
                lignes.push(format!("… et {autres} plus anciens."));
            }
            if l.anonymes > 0 {
                lignes.push(format!(
                    "Et {} connexion(s) d'un Glucose plus ancien, sans nom : fermer la porte à \
                     quelqu'un les fait sortir aussi.",
                    l.anonymes
                ));
            }
            if !l.nouveaux {
                lignes.push("\nLa porte est fermée aux appareils jamais vus.".into());
                choix.push(("Laisser entrer de nouveaux appareils".into(), NOUVEAUX));
            }
            lignes.join("\n")
        }
    };
    choix.push((RETOUR.into(), super::acces::ACCES));
    choix.push(("Fermer".into(), Reponse::Annuler));
    (texte, choix)
}

/// **Qui gère les codes** (ses mots du 24/11 : *« le bouton collaborer il faut que ce soit que TOUT
/// les administateur »*) : l'administrateur ; dans une salle qui n'en a pas, chacun, comme avant —
/// sans quoi personne n'y changerait plus rien.
pub(super) fn gere_les_codes(cp: &CanevasPartage) -> bool {
    cp.code.peut_administrer() || !cp.qui_entre.administree
}

impl GlucoseApp {
    pub(super) fn la_salle_est_administree(&mut self) {
        if let Some(cp) = self.lancement.agents.partage.as_mut() {
            cp.qui_entre.administree = true;
        }
    }

    /// Le fil vers la salle de ce code, depuis ce numéro.
    pub(super) fn relier(&self, code: Code, depuis: u64) -> Option<Lien> {
        let boite = self.lancement.agents.boite.clone()?;
        let racine = self
            .lancement
            .agents
            .relais
            .clone()
            .unwrap_or_else(crate::agents::publique::relais);
        Some(lien::lancer(
            &racine,
            code,
            depuis,
            boite,
            self.cet_appareil(),
        ))
    }

    /// Comment cet appareil se présente à une salle : son secret, son nom et sa couleur.
    fn cet_appareil(&self) -> Moi {
        let identite = Identite::la_sienne(&self.disque.identite);
        Moi {
            graine: graine(&self.disque.identite.with_file_name("appareil")),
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
        if matches!(&self.ui.question, Some((q, _)) if q.titre == TITRE) {
            self.montrer_qui_est_entre();
            self.mark_dirty();
        }
    }

    fn dire_a_la_salle(&mut self, message: String) {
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
            titre: format!("Fermer la porte à {qui}"),
            texte: "Cet appareil sort et n'entre plus ; les codes des autres ne changent pas. \
                    Pour qu'il ne revienne pas sous une identité neuve, la porte se ferme aussi \
                    aux appareils jamais vus : tu la rouvres d'un clic quand tu veux. Ce que cet \
                    appareil a déjà reçu y reste."
                .into(),
            choix: vec![("Fermer la porte".into(), CONFIRMER), (RETOUR.into(), QUI)],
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
            NOUVEAUX => appareils::dire_ouvrir_aux_nouveaux(),
            CONFIRMER => match cp.qui_entre.vise.take() {
                Some(id) => appareils::dire_bannir(&id),
                None => return true,
            },
            Reponse::Choix(n) if (FERMER_A..ROUVRIR_A).contains(&n) => {
                self.demander_de_fermer_a(n - FERMER_A);
                return true;
            }
            Reponse::Choix(n) if (ROUVRIR_A..ROUVRIR_A + MONTRES).contains(&n) => {
                match self.appareil_du_rang(n - ROUVRIR_A) {
                    Some(a) => appareils::dire_pardonner(&a.id),
                    None => return true,
                }
            }
            _ => return false,
        };
        self.dire_a_la_salle(message);
        self.montrer_qui_est_entre();
        true
    }
}

#[cfg(test)]
mod tests;
