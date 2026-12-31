//! **Un appel qui a des textes à mesurer les mesure sur un fil, puis se rejoue** (🐞 481) ; le pourquoi :
//! `renderer/card/memoire/a_part.rs`. L'image, elle, continue.

use crate::agents::json::Json;
use crate::agents::Demande;
use crate::app::GlucoseApp;
use crate::renderer::card::Mesuree;
use std::sync::mpsc::{channel, Receiver, TryRecvError};

const AUTRE_DOCUMENT: &str =
    "l'utilisateur a ouvert un autre document avant que ce soit fait : rien n'est écrit. Relis-le avec glucose_lire";

/// Ce qu'un fil mesure, et si une épreuve l'attend sur place.
#[derive(Default)]
pub(crate) struct Mesures {
    en_route: Option<Receiver<Vec<Mesuree>>>,
    /// Une épreuve qui regarde la boucle tourner pendant la mesure ; les autres la laissent finir.
    #[cfg(test)]
    pub(crate) sans_attendre: bool,
    /// Une épreuve tient la mesure en route aussi longtemps qu'il lui faut : un fil peut finir avant la ligne suivante.
    #[cfg(test)]
    pub(crate) retenues: bool,
}

impl GlucoseApp {
    /// **Joue cet appel**, et le rend avec son issue ; rien, s'il attend des mesures : il a repris la tête
    /// de la file, et n'a rien écrit.
    pub(crate) fn jouer_ou_mesurer(
        &mut self,
        mut d: Demande,
        jouer: impl FnOnce(&mut Self, &Demande) -> Result<Json, String>,
    ) -> Option<(Demande, Result<Json, String>)> {
        let memoire = &self.renderer.mises_en_page;
        memoire.un_appel_commence(d.sort.tours());
        let issue = jouer(self, &d);
        let manques = self.renderer.mises_en_page.un_appel_finit();
        if manques.is_empty() {
            return Some((d, issue));
        }
        let (envoi, recu) = channel();
        let polices = self.renderer.polices_a_partager();
        let reveil = self.lancement.reveil.clone();
        let fil = std::thread::Builder::new()
            .name("glucose-mesurer".into())
            .spawn(move || {
                let _ = envoi.send(polices.mesurer(&manques));
                if let Some(proxy) = &reveil {
                    let _ = proxy.send_event(());
                }
            });
        d.sort.s_arreter();
        let agents = &mut self.lancement.agents;
        agents.attente.push_front(d);
        agents.mesures.en_route = Some(recu);
        // Sans fil, le canal s'est fermé : le tour suivant n'attend rien.
        if fil.is_err() {
            self.sonder();
        }
        None
    }

    /// **On quitte le document pendant une mesure** : l'appel arrêté visait celui-là, et ceux qui le suivent aussi. Rejoués
    /// dans le suivant, ils y écriraient, ou y remplaceraient un nœud du même nom.
    pub(crate) fn quitter_les_mesures(&mut self) {
        let agents = &mut self.lancement.agents;
        if agents.mesures.en_route.take().is_some() {
            for d in std::mem::take(&mut agents.attente) {
                super::repondre(d, Err(AUTRE_DOCUMENT.into()));
            }
        }
    }

    /// **Ce qu'un fil mesurait est-il là ?** Tant qu'il ne l'est pas, aucun appel ne se sert : celui qui
    /// attend a repris la tête de la file, et les autres mesureraient les mêmes textes.
    pub(crate) fn les_mesures_sont_la(&mut self) -> bool {
        let mesures = &mut self.lancement.agents.mesures;
        let Some(recu) = &mesures.en_route else {
            return true;
        };
        #[cfg(test)]
        if mesures.retenues {
            return false;
        }
        #[cfg(test)]
        let arrive = match mesures.sans_attendre {
            true => recu.try_recv(),
            false => recu.recv().map_err(|_| TryRecvError::Disconnected),
        };
        #[cfg(not(test))]
        let arrive = recu.try_recv();
        match arrive {
            Err(TryRecvError::Empty) => return false,
            Ok(mesurees) => self.renderer.mises_en_page.apprendre(mesurees),
            Err(TryRecvError::Disconnected) => {}
        }
        mesures.en_route = None;
        true
    }
}
