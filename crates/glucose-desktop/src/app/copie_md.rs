//! **La copie de secours en `.md`** (conformité NASA, étape 4 ; demande du 23/11) : à sa demande
//! seulement — jamais cochée par défaut —, tout le texte du document se recopie en Markdown dans un
//! dossier de son choix, dès que le document se tait quelques secondes. Sens unique : Glucose écrit,
//! ne relit jamais. La loi (quels fichiers) est dans le noyau ; ici, quand l'écrire, et la fenêtre.

pub mod ecrire;

use crate::app::GlucoseApp;
use crate::ui::question::{Question, Reponse, Suite};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::time::{Duration, Instant};

/// Combien de temps le document se tait avant qu'on le recopie : jamais au milieu d'un geste.
const CALME: Duration = Duration::from_secs(5);

/// Le fichier du dossier retenu, dans le dossier de l'application.
const FICHIER: &str = "copie-md.txt";

const CHOISIR: Reponse = Reponse::Choix(0);
const MAINTENANT: Reponse = Reponse::Choix(1);
const ARRETER: Reponse = Reponse::Choix(2);

/// **Où en est la copie.** Vide au départ : rien ne s'écrit tant qu'un dossier n'a pas été choisi.
#[derive(Default)]
pub struct CopieMd {
    /// Le dossier de la copie, ou rien : éteinte.
    pub dossier: Option<PathBuf>,
    /// La version du document que la copie contient.
    ecrite: Option<u64>,
    /// La dernière version vue, et depuis quand elle ne bouge plus.
    vue: u64,
    calme_depuis: Option<Instant>,
    /// Ce qui s'ajoute au calme après une écriture incomplète : l'attente double à chaque échec, et revient au
    /// calme seul dès que le document bouge ou que tout est écrit.
    rallonge: Duration,
    /// Le réveil armé, pour que la boucle passe quand le calme est venu.
    reveil_a: Option<Instant>,
    /// L'écriture en cours, et la version qu'elle écrit.
    en_route: Option<(u64, Receiver<Result<ecrire::Rapport, String>>)>,
    /// Ce que la dernière écriture a dit.
    pub dernier: Option<String>,
}

fn fichier_du_choix() -> PathBuf {
    crate::present::souvenir::dossier().join(FICHIER)
}

impl CopieMd {
    /// **Ce que l'écriture de cette version a dit** ; elle n'est plus en route. La copie ne se dit à jour que si
    /// tout y est (🐞 468) : sinon elle se retente d'elle-même, de plus en plus tard — un disque débranché une
    /// heure n'est pas dérangé toutes les cinq secondes.
    fn dire(&mut self, version: u64, r: Result<ecrire::Rapport, String>) {
        self.en_route = None;
        let entiere = r.as_ref().is_ok_and(ecrire::Rapport::entiere);
        let dit = r.map_or_else(|e| format!("échec — {e}."), |r| r.en_mots());
        if entiere {
            self.ecrite = Some(version);
            self.rallonge = Duration::ZERO;
            self.dernier = Some(dit);
        } else {
            self.rallonge += self.attente();
            self.calme_depuis = Some(Instant::now());
            self.dernier = Some(format!("{dit} Glucose réessaie de lui-même."));
        }
    }

    /// Combien de temps le document doit se taire avant la prochaine écriture.
    fn attente(&self) -> Duration {
        CALME + self.rallonge
    }

    /// **La barrière** (🐞 144) : attend que l'écriture en route ait fini, et la dit — sans
    /// délai chiffré, qu'une machine lente dépasserait (2 s n'ont pas suffi à celle de Windows).
    #[cfg(test)]
    pub(crate) fn attendre(&mut self) {
        if let Some((version, rx)) = self.en_route.take() {
            self.dire(version, rx.recv().expect("l'écriture rend compte"));
        }
    }

    /// **Relit le dossier retenu** par un lancement d'avant (au démarrage seulement).
    pub fn retrouver() -> Self {
        let dossier = std::fs::read_to_string(fichier_du_choix())
            .ok()
            .map(|t| PathBuf::from(t.trim()))
            .filter(|p| !p.as_os_str().is_empty());
        Self {
            dossier,
            ..Self::default()
        }
    }

    fn retenir(dossier: Option<&Path>) {
        let chemin = fichier_du_choix();
        match dossier {
            Some(d) => {
                if let Some(p) = chemin.parent() {
                    let _ = std::fs::create_dir_all(p);
                }
                let _ = std::fs::write(&chemin, d.to_string_lossy().as_bytes());
            }
            None => {
                let _ = std::fs::remove_file(&chemin);
            }
        }
    }
}

impl GlucoseApp {
    /// **« Copie de secours en .md… »**, sa fenêtre : où en est la copie, de quoi la choisir,
    /// l'écrire tout de suite, l'arrêter.
    pub(crate) fn montrer_la_copie_md(&mut self, note: Option<String>) {
        let c = &self.lancement.copie_md;
        let (etat, mut choix) = match &c.dossier {
            None => (
                "Éteinte. Quand tu l'allumes, tout le texte de ce document (textes, post-it) se \
                 recopie en fichiers Markdown, un dossier par tableau et par membrane : si Glucose \
                 casse un jour, tes mots restent lisibles partout. Sens unique : Glucose écrit, \
                 il ne relit jamais ce que tu changes dans ces fichiers. Les photos y sont aussi, \
                 et une carte par tableau garde les places et les flèches."
                    .to_string(),
                vec![("Choisir le dossier…".to_string(), CHOISIR)],
            ),
            Some(d) => (
                format!(
                    "Allumée : « {} ». Elle se met à jour {} secondes après ton dernier geste.{}",
                    d.display(),
                    CALME.as_secs(),
                    c.dernier
                        .as_ref()
                        .map_or_else(String::new, |d| format!("\n\nDernière écriture : {d}")),
                ),
                vec![
                    ("Écrire maintenant".to_string(), MAINTENANT),
                    ("Changer de dossier…".to_string(), CHOISIR),
                    ("Arrêter la copie".to_string(), ARRETER),
                ],
            ),
        };
        choix.push(("Fermer".to_string(), Reponse::Annuler));
        let texte = match note {
            Some(n) => format!("{n}\n\n{etat}"),
            None => etat,
        };
        let question = Question {
            titre: "Copie de secours en .md".into(),
            texte,
            choix,
            ..Default::default()
        };
        self.demander(question, Suite::CopieMd);
    }

    /// Sa réponse.
    pub(crate) fn repondre_a_la_copie_md(&mut self, reponse: Reponse) {
        match reponse {
            CHOISIR => self.demander_un_fichier(
                crate::dialogue::Fichier::default(),
                crate::dialogue::Mode::Dossier,
                crate::persist::choix::Demande::DossierDeLaCopie,
            ),
            MAINTENANT => {
                self.lancement.copie_md.ecrite = None;
                self.lancement.copie_md.rallonge = Duration::ZERO;
                self.lancement.copie_md.calme_depuis = Some(Instant::now() - CALME);
                self.montrer_la_copie_md(Some("Écriture lancée.".into()));
            }
            ARRETER => {
                self.lancement.copie_md = CopieMd::default();
                CopieMd::retenir(None);
                self.montrer_la_copie_md(Some(
                    "Copie arrêtée. Les fichiers déjà écrits restent où ils sont.".into(),
                ));
            }
            _ => {}
        }
    }

    /// **Un dossier a été choisi** : la copie s'allume, et s'écrit au prochain tour.
    pub(crate) fn allumer_la_copie_md(&mut self, dossier: PathBuf) {
        CopieMd::retenir(Some(&dossier));
        self.lancement.copie_md = CopieMd {
            dossier: Some(dossier),
            calme_depuis: Some(Instant::now() - CALME),
            ..CopieMd::default()
        };
        self.montrer_la_copie_md(Some("Copie allumée.".into()));
    }

    /// **À chaque tour de la boucle** : ce que l'écriture en cours a dit ; et, si le document s'est
    /// tu assez longtemps depuis le dernier changement, l'écriture suivante, sur un fil à part.
    pub(crate) fn suivre_la_copie_md(&mut self) {
        let c = &mut self.lancement.copie_md;
        if let Some((version, rx)) = &c.en_route {
            let version = *version;
            match rx.try_recv() {
                Ok(r) => c.dire(version, r),
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    c.dire(version, Err("l'écriture s'est arrêtée".into()));
                }
            }
        }
        let Some(dossier) = c.dossier.clone() else {
            return;
        };
        let version = self.store.version;
        let c = &mut self.lancement.copie_md;
        if c.ecrite == Some(version) {
            return;
        }
        if version != c.vue || c.calme_depuis.is_none() {
            c.vue = version;
            c.calme_depuis = Some(Instant::now());
            c.rallonge = Duration::ZERO;
        }
        let attente = c.attente();
        let calme = c.calme_depuis.map_or(Duration::ZERO, |t| t.elapsed());
        if calme < attente {
            self.armer_le_reveil_de_la_copie(attente - calme);
            return;
        }
        let fichiers = glucose_core::copie_md::arbre(
            &self.renderer.projet_tel_que_montre(&self.store.project),
            &self.disque.objets.noms(),
        );
        let objets = self.disque.objets.clone();
        let (envoyer, recevoir) = channel();
        let reveil = self.lancement.reveil.clone();
        std::thread::spawn(move || {
            let lire = |cle: &str| objets.lire(cle);
            let _ = envoyer.send(ecrire::ecrire(&dossier, &fichiers, &lire));
            drop(envoyer);
            // La boucle dort peut-être : ce que l'écriture a dit, un échec surtout, se lit tout de suite.
            if let Some(reveil) = reveil {
                let _ = reveil.send_event(());
            }
        });
        self.lancement.copie_md.en_route = Some((version, recevoir));
    }

    /// La boucle dort quand rien ne bouge : un fil la réveille quand le calme sera venu.
    fn armer_le_reveil_de_la_copie(&mut self, dans: Duration) {
        let c = &mut self.lancement.copie_md;
        let maintenant = Instant::now();
        let echeance = maintenant + dans;
        // Un réveil plus lointain (après un échec) ne tient pas lieu de celui-ci.
        if c.reveil_a
            .is_some_and(|a| (maintenant..=echeance).contains(&a))
        {
            return;
        }
        c.reveil_a = Some(echeance);
        if let Some(reveil) = self.lancement.reveil.clone() {
            std::thread::spawn(move || {
                std::thread::sleep(dans + Duration::from_millis(50));
                let _ = reveil.send_event(());
            });
        }
    }
}

#[cfg(test)]
mod tests;
