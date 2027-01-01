//! **« Restaurer cet état » se dit chez les autres** (🐞 420, fiche 618). Une note attachée au geste voyage déjà avec lui : la
//! restauration en pose une sur le sien. À l'arrivée, celui dont le travail a changé lit combien de ses blocs ; les autres, rien ;
//! et quand ce compte ne peut pas se faire, il le dit.
//! Une version d'avant montre la note dans sa Time Machine.

use super::GlucoseApp;
use crate::commandes::dire::entre_parentheses;
use crate::commandes::Commande;
use crate::persist::ecriture::noms::Pose;
use crate::plateforme::heure::heure_locale;
use glucose_core::persist::histoire;
use glucose_core::store::journal::Main;
use std::sync::mpsc;

/// Le début de la note : c'est à lui qu'elle se reconnaît.
const RETOUR: &str = "Retour à l'état ";

/// Un retour venu d'un autre, dont le compte est en route.
pub struct RetourVenu {
    texte: String,
    par: String,
    recu: mpsc::Receiver<Option<usize>>,
}

/// Qui, dans une phrase au milieu des mots.
fn par_qui(main: &Main) -> String {
    match main {
        Main::Participant { nom, .. } if !nom.trim().is_empty() => nom.clone(),
        Main::Agent(nom) => format!("l'IA {nom}"),
        _ => "quelqu'un".into(),
    }
}

impl GlucoseApp {
    /// **Je viens de restaurer l'état après `k` gestes**, dans une salle : mon geste le dit à ceux qui le recevront.
    pub(crate) fn signer_le_retour(&mut self, k: usize) {
        if self.store.partage.is_none() {
            return;
        }
        self.consigner();
        let histoire = self.disque.ecriture.as_mut().and_then(|e| e.histoire());
        let instant = histoire.and_then(|o| o.gestes.get(k.checked_sub(1)?).map(|g| g.instant));
        let quand = match instant.and_then(heure_locale) {
            Some(h) => format!("{RETOUR}du {h}"),
            None => format!("{RETOUR}de départ"),
        };
        // Sans elle, le geste est parti quand même : elle ne fait que le dire.
        let _ = self.noter_un_geste(None, &quand);
    }

    /// Parmi les écrits venus, ceux qui disent un retour : un fil compte ce qu'il a changé de mon travail.
    pub(super) fn compter_les_retours(&mut self, poses: &[Pose]) {
        for pose in poses.iter().filter(|p| p.texte.starts_with(RETOUR)) {
            let Some(ecriture) = self.disque.ecriture.as_mut() else {
                return;
            };
            let (o, chemin) = (ecriture.histoire(), ecriture.chemin.clone());
            let (envoi, recu) = mpsc::channel();
            let (rang, reveil) = (pose.rang, self.lancement.reveil.clone());
            let compter = move || {
                let fichier = std::fs::File::open(chemin).ok();
                let miens = o.zip(fichier).and_then(|(o, f)| {
                    histoire::mes_blocs_changes(&mut std::io::BufReader::new(f), &o, rang)
                });
                let _ = envoi.send(miens);
                if let Some(proxy) = &reveil {
                    let _ = proxy.send_event(());
                }
            };
            // Un fil qui ne part pas lâche sa réponse : cela se lit comme un compte impossible.
            let nom = "glucose-un-retour".to_string();
            let _ = std::thread::Builder::new().name(nom).spawn(compter);
            self.attentes.retours.push(RetourVenu {
                texte: pose.texte.clone(),
                par: par_qui(&pose.main),
                recu,
            });
        }
    }

    /// Dit les retours dont le compte est arrivé, à qui y perd quelque chose.
    pub(super) fn dire_les_retours(&mut self) {
        let mut phrases = Vec::new();
        let time_machine = entre_parentheses(&self.ui.clavier, Commande::TimeMachine);
        self.attentes.retours.retain(|r| match r.recu.try_recv() {
            Err(mpsc::TryRecvError::Empty) => true,
            lu => {
                phrases.extend(en_mots(r, lu.ok().flatten(), &time_machine));
                false
            }
        });
        if !phrases.is_empty() {
            self.ui.show_toast_a_lire(phrases.join("\n"));
            self.sonder();
        }
    }
}

/// `miens` : combien de mes blocs ont changé. `None` : cela ne se lit pas, et le silence passerait pour « rien ».
fn en_mots(r: &RetourVenu, miens: Option<usize>, time_machine: &str) -> Option<String> {
    let (combien, ou) = match miens {
        Some(0) => return None,
        Some(1) => ("un de tes blocs a changé".to_string(), "Ta version est"),
        Some(n) => (format!("{n} de tes blocs ont changé"), "Ta version est"),
        None => (
            "je n'ai pas pu lire ce qui a changé pour toi".to_string(),
            "Le document d'avant est",
        ),
    };
    let (texte, par) = (&r.texte, &r.par);
    Some(format!(
        "{texte}, par {par} : {combien}. {ou} dans la Time Machine{time_machine}."
    ))
}
