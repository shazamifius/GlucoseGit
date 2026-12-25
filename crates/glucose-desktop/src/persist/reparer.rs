//! **La réparation qui demande** (fiche 334 ; demande du 11/12) : un fichier dont
//! un en-tête est abîmé mais retrouvé entier (fiche 328) ne se répare plus seul (fiche 330).
//! Glucose le dit et demande :
//! - **« Réparer »** : l'original est rangé entier dans `recuperation/`, puis les seize octets
//!   justes se récrivent ;
//! - **« Ne pas réparer »** : rien n'est touché ; la question revient à la prochaine ouverture ;
//! - **« Ne plus jamais me demander »**, grise pendant cinq secondes puis rouge : réparer, et
//!   désormais réparer seul à l'ouverture (l'original reste toujours rangé). « Réglages… » fait
//!   revenir la question.
//!
//! **`Ctrl+Z` défait la réparation** — les octets abîmés reviennent, le fichier est celui d'avant —
//! tant qu'aucun geste du document n'est venu après elle ; `Ctrl+Y` la refait. Un allègement, ou
//! un autre document, l'oublie : ses places n'y sont plus les mêmes.

use super::scribe::Reparation;
use crate::app::GlucoseApp;
use crate::ui::question::{retenue::Retenue, Question, Reponse, Suite};
use std::path::Path;
use std::sync::mpsc::{Receiver, TryRecvError};

/// Le fichier du réglage : sa présence veut dire « réparer sans demander ».
const SANS_DEMANDER: &str = "reparer-sans-demander";
/// La réponse « Ne plus jamais me demander ».
const JAMAIS: Reponse = Reponse::Choix(0);

/// Réparer sans demander : l'a-t-il choisi ?
pub fn sans_demander(reglages: &Path) -> bool {
    !reglages.as_os_str().is_empty() && reglages.join(SANS_DEMANDER).exists()
}

/// Retient son choix. Un dossier de réglages vide n'écrit nulle part (🐞 281).
pub fn retenir_sans_demander(reglages: &Path, seul: bool) -> std::io::Result<()> {
    if reglages.as_os_str().is_empty() {
        return Err(std::io::Error::other("aucun dossier de réglages"));
    }
    let chemin = reglages.join(SANS_DEMANDER);
    if seul {
        std::fs::create_dir_all(reglages)?;
        return std::fs::write(chemin, b"");
    }
    match std::fs::remove_file(chemin) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// La réparation en cours, puis celle qui est faite.
#[derive(Default)]
pub struct Reparations {
    en_cours: Option<(Receiver<Result<Reparation, String>>, u64)>,
    faite: Option<Faite>,
}

/// Une réparation faite, et de quoi la défaire.
struct Faite {
    reparation: Reparation,
    /// Le rang de la pile quand elle s'est faite : `Ctrl+Z` la défait quand il y revient.
    profondeur: u64,
    defaite: bool,
}

impl GlucoseApp {
    /// **Après l'ouverture** : des en-têtes attendent sa réponse ? La question.
    pub(crate) fn proposer_la_reparation(&mut self) {
        self.disque.reparation = Reparations::default();
        let n = self.disque.ecriture.as_ref().map_or(0, |e| e.a_reparer());
        if n == 0 {
            return;
        }
        let texte = format!(
            "Un endroit de l'histoire de « {} » est abîmé : {} ne {} plus juste, mais tout ce \
             qu'il porte se lit, rien n'est perdu. Glucose peut le réparer : il garde d'abord \
             le fichier d'avant, entier, dans le dossier « recuperation ». Ctrl+Z défait la \
             réparation. Sans réparation, rien n'est touché : la question reviendra à la \
             prochaine ouverture.",
            self.document_label(),
            if n == 1 {
                "une étiquette de 16 octets"
            } else {
                "des étiquettes de 16 octets"
            },
            if n == 1 { "dit" } else { "disent" },
        );
        let question = Question {
            titre: "Réparer ce fichier ?".into(),
            texte,
            choix: vec![
                ("Réparer".to_string(), Reponse::Oui),
                ("Ne pas réparer".to_string(), Reponse::Non),
                (
                    "Ne plus jamais me demander : réparer seul".to_string(),
                    JAMAIS,
                ),
            ],
            retenue: Some(Retenue::des_maintenant(JAMAIS)),
            ..Default::default()
        };
        self.demander(question, Suite::Reparer);
    }

    /// Sa réponse.
    pub(crate) fn repondre_a_la_reparation(&mut self, reponse: Reponse) {
        match reponse {
            Reponse::Oui => self.reparer_le_fichier(),
            JAMAIS => {
                if let Err(e) = retenir_sans_demander(&self.lancement.reglages, true) {
                    self.ui
                        .show_alerte(format!("Ton choix n'a pas pu être retenu : {e}"));
                }
                self.reparer_le_fichier();
            }
            // « Ne pas réparer » : rien n'est touché, sans un mot — la question l'a dit.
            _ => {}
        }
    }

    /// Confie la réparation au scribe ; un fil réveille la boucle à sa réponse (comme « Alléger »).
    fn reparer_le_fichier(&mut self) {
        let Some(e) = self.disque.ecriture.as_mut() else {
            return;
        };
        let scribe = e.reparer();
        let (envoi, reponse) = std::sync::mpsc::channel();
        let reveil = self.lancement.reveil.clone();
        std::thread::spawn(move || {
            let fait = scribe
                .recv()
                .unwrap_or_else(|_| Err("le fil d'écriture s'est arrêté".to_string()));
            let _ = envoi.send(fait);
            if let Some(r) = reveil {
                let _ = r.send_event(());
            }
        });
        let profondeur = self.store.rang_d_annulation();
        self.disque.reparation.en_cours = Some((reponse, profondeur));
    }

    /// À chaque tour de la boucle : la réponse du scribe, si elle est venue.
    pub(crate) fn suivre_la_reparation(&mut self) {
        let Some((reponse, profondeur)) = &self.disque.reparation.en_cours else {
            return;
        };
        let fait = match reponse.try_recv() {
            Err(TryRecvError::Empty) => return,
            Ok(fait) => fait,
            Err(TryRecvError::Disconnected) => Err("le fil d'écriture s'est arrêté".to_string()),
        };
        let profondeur = *profondeur;
        self.disque.reparation.en_cours = None;
        match fait {
            Ok(reparation) => {
                let dit = super::commands::dire_la_reparation(
                    &reparation.copie,
                    self.ui.documents_ranges,
                );
                self.ui
                    .show_toast_a_lire(format!("{dit}. Ctrl+Z la défait."));
                self.disque.reparation.faite = Some(Faite {
                    reparation,
                    profondeur,
                    defaite: false,
                });
                self.relire_les_copies();
            }
            Err(e) => self.ui.show_alerte(format!(
                "Le fichier n'a pas été réparé : {e}. Rien n'est touché."
            )),
        }
        self.sonder();
    }

    /// **`Ctrl+Z`** : la réparation est-elle le plus récent ? Alors elle se défait.
    pub(crate) fn defaire_la_reparation(&mut self) -> bool {
        self.remettre_la_reparation(true)
    }

    /// **`Ctrl+Y`** : la refaire, si c'est elle qu'on vient de défaire.
    pub(crate) fn refaire_la_reparation(&mut self) -> bool {
        self.remettre_la_reparation(false)
    }

    /// **La réparation est-elle le plus récent**, à défaire (`defaire`) ou à refaire ? Ce que
    /// `Ctrl+Z` et `Ctrl+Y` regardent avant d'agir — la commande ne s'applique qu'à ce prix
    /// (APPLIQUE-1) : la pile du document, elle, peut être vide.
    pub(crate) fn la_reparation_se_remet(&self, defaire: bool) -> bool {
        let rang = self.store.rang_d_annulation();
        let faite = self.disque.reparation.faite.as_ref();
        self.disque.ecriture.is_some()
            && faite.is_some_and(|f| f.defaite != defaire && f.profondeur == rang)
    }

    fn remettre_la_reparation(&mut self, defaire: bool) -> bool {
        if !self.la_reparation_se_remet(defaire) {
            return false;
        }
        let (Some(f), Some(e)) = (
            self.disque.reparation.faite.as_mut(),
            self.disque.ecriture.as_mut(),
        ) else {
            return false;
        };
        f.defaite = defaire;
        let r = &f.reparation;
        e.recrire(if defaire {
            r.avant.clone()
        } else {
            r.apres.clone()
        });
        // Rien ne se voit sur le canevas : le message dit ce qui vient d'avoir lieu.
        self.ui.show_toast_a_lire(if defaire {
            "Réparation défaite : le fichier est revenu tel qu'il était. Ctrl+Y la refait."
        } else {
            "Réparation refaite."
        });
        true
    }
}

impl Reparations {
    /// Le scribe répare-t-il en ce moment ?
    pub fn attend(&self) -> bool {
        self.en_cours.is_some()
    }

    /// Un allègement récrit le fichier : la réparation ne se défait plus (ses places ont changé).
    pub fn oublier(&mut self) {
        self.faite = None;
    }
}
