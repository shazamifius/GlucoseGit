//! **Installer un plugin** (PLUGINS § 11, fiche 258) : l'adresse, un fil qui va chercher, la
//! question qui montre ce qui changerait, puis l'installation dans les presets. Rien ne s'écrit
//! avant son oui.

use super::GlucoseApp;
use crate::plugins::{self, Paquet};
use crate::ui::question::{Champ, Question, Reponse, Suite};
use std::sync::mpsc::{channel, Receiver, TryRecvError};

/// Un plugin qu'un fil va chercher, avec l'adresse demandée.
pub struct EnRoute {
    adresse: String,
    recu: Receiver<Result<Paquet, String>>,
}

/// Où en est l'installation quand une question attend sa réponse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Etape {
    Adresse,
    /// Le fil cherche : la question ne sert qu'à le dire et à renoncer.
    Attente,
    Confirmer(Box<Paquet>),
}

const CHOISIR: Reponse = Reponse::Choix(0);

impl GlucoseApp {
    /// **« Installer un plugin… »** : son adresse, dans le champ — et pourquoi la précédente n'a
    /// pas marché.
    pub(crate) fn demander_un_plugin(&mut self, adresse: String, refus: Option<String>) {
        let refus = refus
            .map(|r| format!("\n\nPas installé : {r}."))
            .unwrap_or_default();
        let question = Question {
            titre: "Installer un plugin".into(),
            texte: format!(
                "L'adresse d'un dossier public sur GitHub qui porte une interface : raccourcis, \
                 couleurs, tiroirs. Aucun programme ne s'exécute.{refus}"
            ),
            champ: Some(Champ {
                selection: glucose_core::text::Selection::all(&adresse),
                texte: adresse,
            }),
            choix: vec![
                ("Chercher".into(), Reponse::Oui),
                ("Annuler".into(), Reponse::Annuler),
            ],
            ..Default::default()
        };
        self.demander(question, Suite::Plugin(Etape::Adresse));
    }

    pub(crate) fn suivre_l_installation(
        &mut self,
        etape: Etape,
        reponse: Reponse,
        champ: Option<String>,
    ) {
        match etape {
            Etape::Adresse => {
                if let (Reponse::Oui, Some(adresse)) = (reponse, champ) {
                    self.aller_chercher_le_plugin(adresse);
                }
            }
            Etape::Attente => self.echanges.plugin = None,
            Etape::Confirmer(paquet) => self.installer_le_plugin(*paquet, reponse),
        }
    }

    /// Le réseau se fait sur un fil : l'image ne l'attend jamais.
    fn aller_chercher_le_plugin(&mut self, adresse: String) {
        let source = match plugins::lire_l_adresse(&adresse) {
            Ok(s) => s,
            Err(refus) => return self.demander_un_plugin(adresse, Some(refus)),
        };
        let (envoi, recu) = channel();
        std::thread::spawn(move || {
            let _ = envoi.send(plugins::chercher(source, &crate::plateforme::telecharger));
        });
        self.echanges.plugin = Some(EnRoute { adresse, recu });
        let question = Question {
            titre: "Installer un plugin".into(),
            texte: "Je vais le chercher sur GitHub…".into(),
            choix: vec![("Annuler".into(), Reponse::Annuler)],
            ..Default::default()
        };
        self.demander(question, Suite::Plugin(Etape::Attente));
    }

    /// **Ce que le fil a rapporté**, s'il a fini : sa réponse prend la place de l'attente. Toute
    /// autre question déjà ouverte passe d'abord.
    pub(crate) fn suivre_le_plugin(&mut self) {
        let autre = (self.ui.question.as_ref())
            .is_some_and(|(_, s)| !matches!(s, Suite::Plugin(Etape::Attente)));
        if autre {
            return;
        }
        let Some(en_route) = self.echanges.plugin.take() else {
            return;
        };
        match en_route.recu.try_recv() {
            Err(TryRecvError::Empty) => self.echanges.plugin = Some(en_route),
            Ok(Ok(paquet)) => self.montrer_le_plugin(paquet),
            Ok(Err(refus)) => self.demander_un_plugin(en_route.adresse, Some(refus)),
            Err(TryRecvError::Disconnected) => {
                let refus = "la recherche s'est interrompue".to_string();
                self.demander_un_plugin(en_route.adresse, Some(refus));
            }
        }
    }

    fn montrer_le_plugin(&mut self, paquet: Paquet) {
        let question = Question {
            titre: format!("Plugin « {} »", paquet.preset.nom),
            texte: paquet.resume(),
            choix: vec![
                ("Installer et choisir".into(), CHOISIR),
                ("Annuler".into(), Reponse::Annuler),
            ],
            // Ce qui vient du réseau ne s'installe pas d'une Entrée distraite.
            focus: 1,
            ..Default::default()
        };
        self.demander(question, Suite::Plugin(Etape::Confirmer(Box::new(paquet))));
    }

    fn installer_le_plugin(&mut self, paquet: Paquet, reponse: Reponse) {
        if reponse != CHOISIR {
            return;
        }
        if let Err(refus) = paquet.installer(&self.disque.presets) {
            return self.demander_un_plugin(paquet.source.adresse(), Some(refus));
        }
        let message = format!("Plugin « {} » installé et choisi", paquet.preset.nom);
        self.prendre_le_preset(paquet.preset, message);
        self.mark_dirty();
    }
}
