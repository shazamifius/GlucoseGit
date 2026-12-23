//! **Installer un plugin** (fiche 258) : l'adresse, un fil qui va chercher, la
//! question qui montre ce qui changerait, puis l'installation dans les presets. Rien ne s'écrit
//! avant son oui.

use super::GlucoseApp;
use crate::plateforme::{politique::Sortie, telecharger};
use crate::plugins::{self, Paquet};
use crate::ui::question::{Champ, Question, Reponse, Suite};
use std::sync::mpsc::{channel, Receiver, TryRecvError};

/// Un plugin qu'un fil va chercher, avec l'adresse demandée.
pub struct EnRoute {
    adresse: String,
    /// Une mise à jour : ce qui arrive remplace le plugin installé.
    remplace: bool,
    recu: Receiver<Result<Paquet, String>>,
}

/// Où en est l'installation quand une question attend sa réponse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Etape {
    Adresse,
    /// Le fil cherche : la question ne sert qu'à le dire et à renoncer.
    Attente,
    Confirmer(Box<Paquet>),
    /// La liste des plugins installés (leurs noms, dans l'ordre des boutons).
    Gerer(Vec<String>),
    /// Ce qu'on fait de celui-ci : le mettre à jour, le retirer.
    Un(String),
    /// La nouvelle version, jugée, à remplacer à son oui.
    Remplacer(Box<Paquet>),
}

const CHOISIR: Reponse = Reponse::Choix(0);

impl GlucoseApp {
    /// **« Installer un plugin… »** : son adresse, dans le champ — et pourquoi la précédente n'a
    /// pas marché.
    pub(crate) fn demander_un_plugin(&mut self, adresse: String, refus: Option<String>) {
        if self.coupe_par_l_organisation(Sortie::Plugins) {
            return;
        }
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
            Etape::Gerer(noms) => self.choisir_un_plugin(&noms, reponse),
            Etape::Un(nom) => self.agir_sur_le_plugin(&nom, reponse),
            Etape::Remplacer(paquet) => self.remplacer_le_plugin(*paquet, reponse),
        }
    }

    /// Le réseau se fait sur un fil : l'image ne l'attend jamais.
    fn aller_chercher_le_plugin(&mut self, adresse: String) {
        match plugins::lire_l_adresse(&adresse) {
            Ok(source) => self.partir_chercher(source, false),
            Err(refus) => self.demander_un_plugin(adresse, Some(refus)),
        }
    }

    fn partir_chercher(&mut self, source: plugins::Source, remplace: bool) {
        let adresse = source.adresse();
        let (envoi, recu) = channel();
        std::thread::spawn(move || {
            let _ = envoi.send(plugins::chercher(source, &|url, max| {
                telecharger(Sortie::Plugins, url, max)
            }));
        });
        self.echanges.plugin = Some(EnRoute {
            adresse,
            remplace,
            recu,
        });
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
            Ok(Ok(paquet)) if en_route.remplace => self.montrer_la_mise_a_jour(paquet),
            Ok(Ok(paquet)) => self.montrer_le_plugin(paquet),
            Ok(Err(refus)) if en_route.remplace => self.dire_la_mise_a_jour_refusee(refus),
            Ok(Err(refus)) => self.demander_un_plugin(en_route.adresse, Some(refus)),
            Err(TryRecvError::Disconnected) => {
                let refus = "la recherche s'est interrompue".to_string();
                match en_route.remplace {
                    true => self.dire_la_mise_a_jour_refusee(refus),
                    false => self.demander_un_plugin(en_route.adresse, Some(refus)),
                }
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
        // Un module dessine ce qu'il veut : la sonde ne le voit pas (fiche 281).
        self.tout_repeindre();
    }
}

/// Ce que dit la mise à jour d'un plugin déjà à la version du dépôt.
const A_JOUR: &str = "déjà à la dernière version du dépôt";

impl GlucoseApp {
    /// **« Plugins installés… »** : chacun est un bouton ; celui qu'on touche se met à jour ou
    /// se retire. Les presets écrits à la main n'y sont pas.
    pub(crate) fn demander_les_plugins_installes(&mut self) {
        let installes = plugins::installes(&self.disque.presets);
        if installes.is_empty() {
            let message = "Aucun plugin installé — « Installer un plugin… » en pose un";
            return self.ui.ajouter_au_toast(message);
        }
        let noms: Vec<String> = installes.iter().map(|i| i.nom.clone()).collect();
        let mut choix: Vec<(String, Reponse)> = (noms.iter().enumerate())
            .map(|(i, nom)| (nom.clone(), Reponse::Choix(i)))
            .collect();
        choix.push(("Fermer".into(), Reponse::Annuler));
        let question = Question {
            titre: "Plugins installés".into(),
            texte: "Touche un plugin pour le mettre à jour ou le retirer.".into(),
            choix,
            precisions: Vec::new(),
            ..Default::default()
        };
        self.demander(question, Suite::Plugin(Etape::Gerer(noms)));
    }

    fn choisir_un_plugin(&mut self, noms: &[String], reponse: Reponse) {
        let Reponse::Choix(i) = reponse else {
            return;
        };
        let Some(installe) = noms.get(i).and_then(|nom| {
            let tous = plugins::installes(&self.disque.presets);
            tous.into_iter().find(|p| p.nom == *nom)
        }) else {
            return;
        };
        let (s, cm) = (&installe.source, &installe.empreinte);
        let question = Question {
            titre: format!("Plugin « {} »", installe.nom),
            texte: format!(
                "De {}/{}, au commit {}.\n\nMettre à jour va chercher la version du dépôt et te \
                 montre ce qu'elle change avant d'écrire. Retirer efface le plugin de ce poste.",
                s.compte,
                s.depot,
                &cm[..12.min(cm.len())]
            ),
            choix: vec![
                ("Mettre à jour".into(), Reponse::Choix(0)),
                ("Retirer".into(), Reponse::Choix(1)),
                ("Annuler".into(), Reponse::Annuler),
            ],
            focus: 2,
            ..Default::default()
        };
        self.demander(question, Suite::Plugin(Etape::Un(installe.nom)));
    }

    fn agir_sur_le_plugin(&mut self, nom: &str, reponse: Reponse) {
        let installe = plugins::installes(&self.disque.presets)
            .into_iter()
            .find(|p| p.nom == nom);
        match (reponse, installe) {
            (Reponse::Choix(0), Some(i)) => self.partir_chercher(i.source, true),
            (Reponse::Choix(1), Some(_)) => self.retirer_le_plugin(nom),
            _ => {}
        }
    }

    fn retirer_le_plugin(&mut self, nom: &str) {
        if let Err(refus) = plugins::retirer(&self.disque.presets, nom) {
            return self
                .ui
                .ajouter_au_toast(format!("Plugin non retiré : {refus}"));
        }
        let message = format!("Plugin « {nom} » retiré");
        match self.disque.preset_choisi.nom == nom {
            // Il était choisi : l'interface revient à celle de Glucose.
            true => self.prendre_le_preset(crate::presets::Preset::de_glucose(), message),
            false => self.ui.ajouter_au_toast(message),
        }
        self.tout_repeindre();
    }

    fn dire_la_mise_a_jour_refusee(&mut self, refus: String) {
        let message = format!("Plugin non mis à jour : {refus}");
        self.ui.ajouter_au_toast(message);
    }

    fn montrer_la_mise_a_jour(&mut self, paquet: Paquet) {
        let installe = plugins::installes(&self.disque.presets)
            .into_iter()
            .find(|p| p.nom == paquet.preset.nom);
        if installe.is_some_and(|i| i.empreinte == paquet.empreinte) {
            let message = format!("Plugin « {} » : {A_JOUR}", paquet.preset.nom);
            return self.ui.ajouter_au_toast(message);
        }
        let question = Question {
            titre: format!("Mettre à jour « {} »", paquet.preset.nom),
            texte: paquet.resume(),
            choix: vec![
                ("Mettre à jour".into(), CHOISIR),
                ("Annuler".into(), Reponse::Annuler),
            ],
            focus: 1,
            ..Default::default()
        };
        self.demander(question, Suite::Plugin(Etape::Remplacer(Box::new(paquet))));
    }

    fn remplacer_le_plugin(&mut self, paquet: Paquet, reponse: Reponse) {
        if reponse != CHOISIR {
            return;
        }
        if let Err(refus) = paquet.remplacer(&self.disque.presets) {
            return self.dire_la_mise_a_jour_refusee(refus);
        }
        let message = format!("Plugin « {} » mis à jour", paquet.preset.nom);
        match self.disque.preset_choisi.nom == paquet.preset.nom {
            // Celui qu'on porte : ses couches se relisent aussitôt.
            true => self.prendre_le_preset(paquet.preset, message),
            false => self.ui.ajouter_au_toast(message),
        }
        self.tout_repeindre();
    }
}

#[cfg(test)]
#[path = "plugins_tests.rs"]
mod tests;
