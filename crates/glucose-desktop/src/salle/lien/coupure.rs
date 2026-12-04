//! Ce que la sortie dit d'une coupure du lien (tiré de `lien.rs`, fiche 262).

use std::time::Instant;

/// **Ce que la sortie dit d'une coupure** (LIEN-JOURNAL, fiche 157 § 2 et § 5) : la raison du
/// premier échec de chaque série — au démarrage **comme après une connexion perdue** —, puis le
/// retour ; les échecs suivants se taisent (la pause double jusqu'à `PAUSE_MAX`). Sans elle,
/// « déconnecté de la sync » (sa note du 24/11) ne se diagnostique pas : le 25/11, sa sortie
/// finissait sur « le relais a fermé la connexion », rien après.
#[derive(Default)]
pub(super) struct Coupure {
    /// Depuis quand la salle est perdue.
    depuis: Option<Instant>,
    /// La raison de cette série est déjà dite.
    dite: bool,
}

impl Coupure {
    /// Relié : le retour, s'il y avait une coupure.
    pub(super) fn relie(&mut self) -> Option<String> {
        self.dite = false;
        let s = self.depuis.take()?.elapsed().as_secs();
        Some(format!("relié de nouveau, après {s} s"))
    }

    /// La connexion vient de finir (sa raison est dite par la boucle) : une série commence.
    pub(super) fn perdue(&mut self) {
        self.depuis = Some(Instant::now());
    }

    /// Un essai manqué : sa raison, s'il ouvre la série.
    pub(super) fn echec(&mut self, e: &str) -> Option<String> {
        self.depuis.get_or_insert_with(Instant::now);
        (!std::mem::replace(&mut self.dite, true)).then(|| format!("pas relié ({e}) ; il réessaie"))
    }
}
