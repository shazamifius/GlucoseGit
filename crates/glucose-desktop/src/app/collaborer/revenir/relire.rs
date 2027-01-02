//! **La salle se relit sur un autre fil** (🐞 407, fiche 610) : c'est ce qui suit sa longueur, et figeait l'image à chaque retour.
//! On écrit pendant ce temps, et des lettres arrivent : le document se lit au moment de la fusion, et elles s'y ajoutent.

use super::Retour;
use crate::app::lancement::Mandataire;
use crate::app::GlucoseApp;
use glucose_core::store::journal::partage::GestePartage;
use glucose_core::store::journal::Main;
use glucose_core::store::{Manquee, Relecture};
use std::sync::mpsc::{self, TryRecvError};
use std::sync::Arc;

/// Où en est la relecture de la salle.
#[derive(Default)]
pub(super) enum Relue {
    /// Pas commencée, ou perdue avec son fil : elle se fera au retour.
    #[default]
    Pas,
    SurLeFil {
        recu: mpsc::Receiver<Relecture>,
        /// Combien de lettres ce tour relit.
        combien: usize,
    },
    /// Chaque tour du retour repart d'elle.
    Faite(Arc<Relecture>),
}

impl Retour {
    /// Une lettre de plus. Le fil lit les autres : elle attend à côté.
    pub(super) fn ajouter(&mut self, n: u64, geste: GestePartage, de: Option<(String, Main)>) {
        self.arrivees.push((n, geste, de));
    }

    /// Les lettres arrivées rejoignent les autres. Rend combien.
    pub(super) fn ranger(&mut self) -> usize {
        let venues = self.arrivees.len();
        if venues > 0 {
            // Aucun fil ne les tient : rien ne se recopie.
            let gestes = Arc::make_mut(&mut self.gestes);
            let lettres = Arc::make_mut(&mut self.lettres);
            for (n, geste, de) in self.arrivees.drain(..) {
                gestes.push((n, geste));
                lettres.extend(de.map(|(id, main)| Manquee { n, id, main }));
            }
        }
        venues
    }

    /// Le numéro de la dernière lettre reçue.
    pub(super) fn dernier(&self) -> u64 {
        let rangee = self.gestes.last().map_or(0, |g| g.0);
        self.arrivees.last().map_or(rangee, |a| a.0)
    }

    /// Un tour : tout ce qui est là et qu'elle n'a pas lu.
    fn relire(
        &mut self,
        depart: impl FnOnce(&[Manquee]) -> Relecture + Send + 'static,
        reveil: Option<Mandataire>,
    ) {
        let combien = self.ranger();
        let (gestes, lettres) = (Arc::clone(&self.gestes), Arc::clone(&self.lettres));
        let (envoi, recu) = mpsc::channel();
        let fil = std::thread::Builder::new().name("glucose-relire-la-salle".into());
        let lance = fil.spawn(move || {
            let mut relue = depart(&lettres);
            relue.suivre(&gestes, u64::MAX);
            // Rendues avant de répondre : qui en ajoute pendant qu'on les tient doit les recopier.
            drop((gestes, lettres));
            let _ = envoi.send(relue);
            if let Some(proxy) = &reveil {
                let _ = proxy.send_event(());
            }
        });
        if lance.is_ok() {
            self.relue = Relue::SurLeFil { recu, combien };
        }
    }

    /// **La salle est-elle relue ?** Les lettres venues pendant un tour en font un autre, tant qu'il est plus court que celui d'avant :
    /// ce qui reste alors se lit au retour, et c'est peu.
    pub(super) fn est_relue(&mut self, reveil: Option<Mandataire>) -> bool {
        let Relue::SurLeFil { recu, combien } = &self.relue else {
            return true;
        };
        match recu.try_recv() {
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => self.relue = Relue::Pas,
            Ok(relue) if (1..*combien).contains(&self.arrivees.len()) => {
                self.relue = Relue::Pas;
                self.relire(move |_| relue, reveil);
                return matches!(self.relue, Relue::Pas);
            }
            Ok(relue) => self.relue = Relue::Faite(Arc::new(relue)),
        }
        true
    }
}

impl GlucoseApp {
    /// **Commence à relire la salle.** Un document qu'elle doit d'abord reconnaître attend le retour : lui seul le dira.
    pub(in crate::app::collaborer) fn relire_la_salle(&mut self) {
        let partage = self.lancement.agents.partage.as_ref();
        let Some(retour) = partage.and_then(|cp| cp.retour.as_ref()) else {
            return;
        };
        let (Some(base), false) = (retour.base.clone(), retour.a_reconnaitre) else {
            return;
        };
        let commun = (self.ou_j_en_etais(retour)).filter(|_| retour.a_un_passe_commun());
        let connu = commun.map(|etais| (self.store.ce_que_je_connais(etais.retenu, &[]), etais));
        let touches = self.touches_a_lire();
        let reveil = self.lancement.reveil.clone();
        let depart = move |lettres: &[Manquee]| {
            let connu =
                connu.map(|(connu, etais)| connu.avec_deja(etais.ce_qui_manque(lettres).deja));
            let mut relue = Relecture::depuis(&base, connu);
            relue.touches = touches();
            relue
        };
        let partage = self.lancement.agents.partage.as_mut();
        if let Some(retour) = partage.and_then(|cp| cp.retour.as_mut()) {
            retour.relire(depart, reveil);
        }
    }
}

#[cfg(test)]
impl GlucoseApp {
    /// Le fil a fini, et la boucle le voit.
    pub(in crate::app::collaborer) fn attendre_la_relecture(&mut self) {
        let retour = |app: &mut Self| {
            let partage = app.lancement.agents.partage.as_mut();
            (partage.and_then(|cp| cp.retour.as_mut())).is_none_or(|r| r.est_relue(None))
        };
        let debut = std::time::Instant::now();
        while !retour(self) {
            assert!(debut.elapsed().as_secs() < 60, "le fil ne finit pas");
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    /// Une relecture qui ne finit pas : l'épreuve en tient le fil.
    pub(in crate::app::collaborer) fn tenir_la_relecture(&mut self) -> mpsc::Sender<Relecture> {
        let (envoi, recu) = mpsc::channel();
        let partage = self.lancement.agents.partage.as_mut();
        let retour = partage.and_then(|cp| cp.retour.as_mut());
        retour.expect("il revient").relue = Relue::SurLeFil { recu, combien: 1 };
        envoi
    }

    pub(in crate::app::collaborer) fn la_salle_est_relue(&self) -> bool {
        let partage = self.lancement.agents.partage.as_ref();
        (partage.and_then(|cp| cp.retour.as_ref()))
            .is_some_and(|r| matches!(r.relue, Relue::Faite(_)))
    }
}

#[cfg(test)]
mod tests {
    use super::super::relire;
    use super::*;
    use glucose_core::store::journal::par_propriete::Lecture;
    use glucose_core::types::Project;

    fn finir(r: &mut Retour) {
        while !r.est_relue(None) {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    /// 🐞 407 — Ce qui arrive pendant un tour en fait un autre, tant qu'il est plus court : quelqu'un qui écrit sans arrêt ne retient
    /// pas le retour, et rien ne se perd.
    #[test]
    fn relire_407_les_lettres_venues_pendant_un_tour_en_font_un_autre() {
        let mut r = Retour {
            retenu: (1, Lecture::ParChamp),
            connue: String::new(),
            trouvee: String::new(),
            a_reconnaitre: false,
            refuse: false,
            inachevee: false,
            a_redonner: None,
            base: None,
            gestes: Arc::default(),
            arrivees: Vec::new(),
            relue: relire::Relue::Pas,
            lettres: Arc::default(),
            tours: 0,
            tour: None,
        };
        for n in 2..=4 {
            r.ajouter(n, GestePartage::default(), None);
        }
        let base = Project::new("salle");
        r.relire(move |_| Relecture::depuis(&base, None), None);
        r.ajouter(5, GestePartage::default(), None);
        assert_eq!(r.dernier(), 5);
        finir(&mut r);
        assert!(r.arrivees.is_empty(), "un second tour, d'une lettre");
        let Relue::Faite(relue) = std::mem::take(&mut r.relue) else {
            panic!("relue");
        };
        // Un tour d'une lettre, pendant lequel il en vient une.
        r.ajouter(6, GestePartage::default(), None);
        r.relire(move |_| Arc::unwrap_or_clone(relue), None);
        r.ajouter(7, GestePartage::default(), None);
        finir(&mut r);
        assert_eq!(
            r.arrivees.len(),
            1,
            "aussi long que le tour d'avant : elle se lit au retour"
        );
        r.ranger();
        let recues: Vec<u64> = r.gestes.iter().map(|g| g.0).collect();
        assert_eq!(recues, [2, 3, 4, 5, 6, 7]);
    }
}
