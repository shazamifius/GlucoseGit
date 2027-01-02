//! **Un retour se joue sur une copie** (🐞 407, fiche 610) : il suit la longueur de l'absence, et figeait l'image. Un autre fil le
//! joue ; ici, il ne reste qu'à échanger le document et son histoire contre les siens.

use super::Store;
use crate::store::journal::Journal;
use crate::types::Project;

/// **Le document et l'histoire d'avant.** Les libérer suit leur longueur aussi : cela se fait ailleurs.
#[must_use = "le libérer ici figerait l'image : c'est l'affaire d'un autre fil"]
pub struct DAvant {
    _document: Project,
    _histoire: Journal,
}

/// Ma vue et mes signets, dans le document revenu : j'ai pu bouger depuis la copie, sans qu'aucun geste le dise. Un tableau qui n'y
/// est plus laisse celui que le retour a choisi.
fn garder_la_vue(revenu: &mut Project, ici: &mut Project) {
    for ici in &mut ici.boards {
        if let Some(b) = revenu.boards.iter_mut().find(|b| b.id == ici.id) {
            b.viewport = ici.viewport;
            b.bookmarks = std::mem::take(&mut ici.bookmarks);
        }
    }
    if revenu.boards.iter().any(|b| b.id == ici.active_board_id) {
        revenu.active_board_id = std::mem::take(&mut ici.active_board_id);
    }
}

impl Store {
    /// **De quoi jouer un retour sur un autre fil.** Ce que l'écran prend au passage n'y est pas : elle n'en rapporte que du neuf.
    pub fn copie_pour_un_retour(&self) -> Self {
        let mut copie = self.clone();
        copie.passages.clear();
        copie.ramenes_au_monde.clear();
        copie.rideaux_refermes = 0;
        copie.rideaux_laisses.clear();
        (copie.rideau_refuse, copie.rideau_retenu) = (None, None);
        copie
    }

    /// **Prend ce que cette copie est devenue.** Seulement si aucun geste ne s'est fait ici depuis : il serait perdu.
    ///
    /// Chaque champ est nommé, sans `..` : un champ ajouté au Store ne compile pas ici tant qu'on n'a pas dit à qui il est.
    pub fn prendre_le_retour(&mut self, copie: Self) -> DAvant {
        let Store {
            // De la copie : le document, son histoire, et ce qui les suit.
            mut project,
            mut journal,
            next_id,
            participant,
            partage,
            version,
            poussees,
            arretees,
            rideaux_retires,
            #[cfg(test)]
            temoin,
            // De la copie, à la suite de ce qu'on n'a pas encore dit ici.
            passages,
            ramenes_au_monde,
            rideaux_refermes,
            rideaux_laisses,
            rideau_refuse,
            rideau_retenu,
            // D'ici : ce qu'on regarde, ce qu'on tient, et qui l'on est.
            assets: _,
            selected_image_ids: _,
            selected_annotation_ids: _,
            selected_folder_ids: _,
            k_fige: _,
            focus: _,
            chez: _,
            folder_stack: _,
            largeurs_des_rideaux: _,
            temporal_filter: _,
            domaine_regarde: _,
            allumes: _,
            histoire_de_la_vue: _,
            histoire_des_choix: _,
            fenetre_des_liens: _,
            prete: _,
            hauteurs_montrees: _,
            cles: _,
            identite: _,
            proprietaire: _,
            appareil: _,
            secret_des_lettres: _,
            emporte: _,
            revient: _,
            glisser: _,
            // Se refont d'eux-mêmes, à la version neuve.
            bornes: _,
            groupe: _,
            donnes: _,
            remis_d_aplomb: _,
        } = copie;
        garder_la_vue(&mut project, &mut self.project);
        std::mem::swap(&mut journal.main, &mut self.journal.main);
        let avant = DAvant {
            _document: std::mem::replace(&mut self.project, project),
            _histoire: std::mem::replace(&mut self.journal, journal),
        };
        self.next_id = self.next_id.max(next_id);
        self.participant = participant;
        self.partage = partage;
        self.version = version;
        self.poussees = poussees;
        self.arretees = arretees;
        self.rideaux_retires = rideaux_retires;
        #[cfg(test)]
        {
            self.temoin = temoin;
        }
        self.passages.extend(passages);
        self.ramenes_au_monde.extend(ramenes_au_monde);
        self.rideaux_refermes += rideaux_refermes;
        self.rideaux_laisses.extend(rideaux_laisses);
        self.rideau_refuse = rideau_refuse.or(self.rideau_refuse.take());
        self.rideau_retenu = rideau_retenu.or(self.rideau_retenu.take());
        // La pile des dossiers et le domaine regardé, tels que ce document les a.
        self.settle_navigation();
        avant
    }
}
