//! **La feuille qui se souvient, lue dans l'histoire** (fiche 715) : un fil relit le fichier du document, sans jamais y écrire, et
//! rend les traces. L'essai éteint, rien ne se lit et rien ne se garde. Ensuite, seuls les gestes neufs se lisent.

use super::GlucoseApp;
use crate::essais::trace::{Souvenir, Trace};
use crate::essais::Essai;
use glucose_core::persist::histoire;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};

/// Ce qu'on a lu d'un document, et jusqu'où.
struct Lue {
    chemin: PathBuf,
    ouvert: histoire::Ouvert,
    gestes: usize,
    souvenir: Souvenir,
}

/// L'état de la feuille : ses traces, et le fil qui les cherche.
#[derive(Default)]
pub struct Feuille {
    pub traces: Vec<Trace>,
    lue: Option<Box<Lue>>,
    /// Le document et la longueur du fichier qu'on a lus, ou qu'on lit.
    pour: Option<(PathBuf, u64)>,
    en_cours: Option<Receiver<Option<Box<Lue>>>>,
}

impl Feuille {
    /// Son histoire est lue : ce qu'elle ne montre pas n'y est pas.
    pub(super) fn lue(&self) -> bool {
        self.lue.is_some()
    }
}

fn maintenant() -> i64 {
    let depuis = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    depuis.map_or(0, |d| d.as_millis() as i64)
}

/// **Lit ce qui est neuf** ; `None` si le fichier ne se lit pas : la feuille reste comme elle est.
fn lire(chemin: &Path, avant: Option<Box<Lue>>) -> Option<Box<Lue>> {
    let mut f = BufReader::new(std::fs::File::open(chemin).ok()?);
    let suite = avant.filter(|l| l.chemin == chemin).and_then(|mut l| {
        histoire::prolonger(&mut f, &mut l.ouvert).ok()?;
        Some(l)
    });
    let mut lue = match suite {
        Some(l) => l,
        None => {
            let ouvert = histoire::ouvrir(&mut f).ok()?;
            let mut souvenir = Souvenir::default();
            let debut = ouvert.gestes.first().map_or(0, |g| g.instant);
            if let Ok(projet) = histoire::etat_au_geste(&mut f, &ouvert, 0) {
                souvenir.partir_de(&projet, debut);
            }
            Box::new(Lue {
                chemin: chemin.to_owned(),
                ouvert,
                gestes: 0,
                souvenir,
            })
        }
    };
    let mut octets = Vec::new();
    for repere in &lue.ouvert.gestes[lue.gestes.min(lue.ouvert.gestes.len())..] {
        octets.resize(repere.tranche.longueur as usize, 0);
        f.seek(SeekFrom::Start(repere.tranche.offset)).ok()?;
        f.read_exact(&mut octets).ok()?;
        // Un geste abîmé ne dit rien : les suivants se lisent.
        if let Ok(g) = histoire::lire_geste(&octets) {
            lue.souvenir.suivre(g.instant, &g.transaction.edits);
        }
    }
    lue.gestes = lue.ouvert.gestes.len();
    Some(lue)
}

/// Les traces d'un fichier, telles qu'elles sont maintenant.
pub(crate) fn traces_de(chemin: &Path) -> Vec<Trace> {
    lire(chemin, None).map_or_else(Vec::new, |l| l.souvenir.traces(maintenant()))
}

impl GlucoseApp {
    /// À chaque tour de la boucle : ce que le fil a trouvé, et s'il faut le relancer.
    pub(super) fn suivre_la_feuille(&mut self) {
        if !self.ui.essais.a(Essai::Feuille) {
            if self.attentes.feuille.pour.is_some() {
                self.attentes.feuille = Feuille::default();
                self.tout_repeindre();
            }
            return;
        }
        let feuille = &mut self.attentes.feuille;
        if let Some(fil) = &feuille.en_cours {
            let lue = match fil.try_recv() {
                Err(TryRecvError::Empty) => return,
                Ok(lue) => lue,
                Err(TryRecvError::Disconnected) => None,
            };
            feuille.en_cours = None;
            if let Some(lue) = lue {
                feuille.traces = lue.souvenir.traces(maintenant());
                feuille.lue = Some(lue);
                self.tout_repeindre();
                return;
            }
        }
        let chemin = self.disque.ecriture.as_ref().map(|e| e.chemin.clone());
        let Some(chemin) = chemin else {
            return;
        };
        let longueur = std::fs::metadata(&chemin).map_or(0, |m| m.len());
        let feuille = &mut self.attentes.feuille;
        let pour = Some((chemin, longueur));
        if feuille.pour == pour {
            return;
        }
        feuille.pour = pour.clone();
        let (envoi, reponse) = std::sync::mpsc::channel();
        feuille.en_cours = Some(reponse);
        let avant = feuille.lue.take();
        let reveil = self.lancement.reveil.clone();
        std::thread::spawn(move || {
            let lue = pour.and_then(|(chemin, _)| lire(&chemin, avant));
            let _ = envoi.send(lue);
            if let Some(r) = reveil {
                let _ = r.send_event(());
            }
        });
    }
}
