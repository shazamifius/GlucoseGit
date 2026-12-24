//! **Des gestes qu'aucun fichier n'a encore pris** (🐞 279) : le brouillon n'a pas pu naître, le disque est plein. Le premier
//! fichier qui naît les reçoit, brouillon ou « Enregistrer sous » ; jetés, il naissait de l'état d'avant eux, sans eux.

use glucose_core::store::journal::Ecrit;
use std::time::{Duration, Instant};

/// Entre deux essais, quand rien de neuf ne s'écrit : la boucle repasse à chaque image, un disque plein ne se presse pas.
const RESSAI: Duration = Duration::from_secs(1);

#[derive(Default)]
pub struct SansFichier {
    gestes: Vec<Ecrit>,
    prochain: Option<Instant>,
}

impl SansFichier {
    pub fn combien(&self) -> usize {
        self.gestes.len()
    }

    /// Est-ce le moment de les rendre ? Dès qu'un fichier est `la` ; sinon, d'essayer d'en faire naître un.
    pub(super) fn c_est_l_heure(&self, la: bool) -> bool {
        self.prochain
            .is_some_and(|quand| la || Instant::now() >= quand)
    }

    /// Garde ces gestes ; vrai si c'est une nouvelle à dire : le même refus, réessayé, n'en est pas une.
    pub(super) fn garder(&mut self, gestes: Vec<Ecrit>) -> bool {
        let neuf = !gestes.is_empty();
        self.gestes.extend(gestes);
        self.prochain = Some(Instant::now() + RESSAI);
        neuf
    }

    /// Le fichier est né : ce qui l'attendait, puis ces gestes-ci.
    pub(super) fn rendre(&mut self, gestes: Vec<Ecrit>) -> Vec<Ecrit> {
        let mut tous = std::mem::take(self).gestes;
        tous.extend(gestes);
        tous
    }

    /// Le document change : ils n'étaient pas à lui.
    pub fn oublier(&mut self) {
        *self = Self::default();
    }
}
