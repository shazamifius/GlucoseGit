//! **Des gestes qu'aucun fichier n'a encore pris** (🐞 279) : le brouillon n'a pas pu naître, le disque est plein. Le premier
//! fichier qui naît les reçoit, brouillon ou « Enregistrer sous » ; jetés, il naissait de l'état d'avant eux, sans eux.

use crate::app::GlucoseApp;
use glucose_core::store::journal::Ecrit;
use std::path::Path;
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

    /// Combien de millisecondes jusqu'au prochain essai, s'il y en a un.
    pub fn attente(&self) -> Option<u64> {
        let reste = self.prochain?.saturating_duration_since(Instant::now());
        Some(reste.as_millis() as u64 + 1)
    }

    /// Est-ce le moment de les rendre ? Dès qu'un fichier est `la` ; sinon, d'essayer d'en faire naître un.
    pub(super) fn c_est_l_heure(&self, la: bool) -> bool {
        self.prochain
            .is_some_and(|quand| la || Instant::now() >= quand)
    }

    /// Garde ces gestes ; vrai si c'est une nouvelle à dire : le même refus, réessayé, n'en est pas une.
    pub fn garder(&mut self, gestes: Vec<Ecrit>) -> bool {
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

impl GlucoseApp {
    /// **Rouvert pendant que son disque refuse** (🐞 280) : son écriture s'arrête d'abord, et met à l'abri ce qui l'attend ;
    /// tenu par elle, il se croirait ouvert ailleurs. S'il ne se relit pas ensuite, il reste à l'écran sans son fichier.
    pub(crate) fn lacher_son_fichier(&mut self, chemin: &Path) {
        let ecrit = self.fermer_le_document();
        self.rester_sans_son_fichier(chemin, ecrit);
    }

    /// **À l'écran sans son fichier** : ce qu'on y change part dans un brouillon qui commence à ce qu'on voit, et rien
    /// n'écrit par-dessus le fichier, qui garde toute l'histoire. `ecrit` : il a tout ce qu'on voit. Sinon, ce brouillon
    /// naît sans attendre un geste, et rien ne se dit enregistré.
    pub(super) fn rester_sans_son_fichier(&mut self, chemin: &Path, ecrit: bool) {
        self.partir_de_ce_qu_on_voit();
        // Un brouillon a pu naître d'un original déjà protégé : c'est lui qui le reste.
        let protege = &mut self.disque.intouchable;
        protege.get_or_insert_with(|| chemin.to_path_buf());
        if !ecrit {
            self.saved_version = self.store.version.wrapping_sub(1);
            self.disque.sans_fichier.garder(Vec::new());
        }
    }

    /// **Le document n'a plus de fichier à lui** : le prochain commencera à ce qu'on voit, images comprises.
    pub(crate) fn partir_de_ce_qu_on_voit(&mut self) {
        self.disque.ecriture = None;
        self.disque.objets.quitter_le_fichier();
        self.disque.depart = Some(self.store.project.clone());
    }
}
