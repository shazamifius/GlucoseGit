//! Ce que Glucose montre au premier lancement.
//!
//! Un sujet à part entière, et pas une ligne du constructeur : ce que l'on trouve en ouvrant
//! le logiciel est une décision sur le **document**, qui se lit et se change seule.

use super::{text_card, Renderer, Store, WELCOME_TEXT};

/// Le nom d'un document qui n'a pas encore de fichier : celui du lancement, et celui de `Ctrl+N`.
pub(crate) const NOM_D_UN_DOCUMENT_NEUF: &str = "Glucose Native";

/// Le document qu'on trouve au lancement : une carte d'accueil, et rien à défaire.
///
/// Extrait de `new` parce que c'est une décision sur le **document**, pas sur l'application :
/// elle se lit seule, et le constructeur n'a plus qu'à assembler des champs.
pub(super) fn document_d_accueil(renderer: &Renderer) -> Store {
    let mut store = Store::new(NOM_D_UN_DOCUMENT_NEUF);
    let active_bid = store.project.active_board_id.clone();
    // La carte d'accueil naît par la même fabrique qu'une carte posée d'un clic : même
    // largeur de naissance, même hauteur suivie (TEXT-FIT-1).
    let welcome = text_card(
        &renderer.typography,
        &renderer.math,
        "welcome-card",
        0.0,
        0.0,
        WELCOME_TEXT,
    );
    store.add_annotation(&active_bid, welcome);
    // La carte d'accueil n'est pas une modification de l'utilisateur : le document part
    // propre, sans marqueur dans le titre — et sans rien à défaire. Tant que seul le
    // marqueur était traité, Ctrl+Z était actif dès le lancement et retirait une carte
    // que personne n'avait posée.
    store.journal.clear();
    // Ni un choix de l'utilisateur (ACCUEIL-1) : la fabrique choisit ce qu'elle pose, comme
    // après un clic.
    // Laissée choisie, la carte faisait dire « 1 sélectionné » au lancement, et un agent lisait
    // que l'utilisateur la désignait (fiche 81).
    store.clear_selection();
    // Ni dans l'histoire non plus : la carte fait partie de l'état de départ, que la base du
    // document écrira telle quelle (JRN-5). Sans cela, chaque lancement ouvrirait un brouillon.
    store.journal.prendre_les_ecrits();
    store
}

/// Le registre qui dit où sont les octets de chaque image (HISTOIRE-1), branché au rendu.
///
/// Le document d'accueil n'a pas de fichier : il est l'état de départ, que la base de son
/// brouillon écrira au premier geste.
pub(super) fn brancher_le_disque(
    renderer: &mut Renderer,
    store: &Store,
) -> crate::persist::disque::Disque {
    let disque = crate::persist::disque::Disque::nouveau(store.project.clone());
    // L'atelier lit les octets des images là où le registre les dit : le document, ou le
    // fichier d'où elles viennent tant qu'elles n'y sont pas scellées.
    renderer
        .magasin
        .atelier
        .brancher_les_objets(std::sync::Arc::clone(&disque.objets));
    disque
}

/// **Le dossier d'une application qui n'est pas le vrai lancement** : un dossier temporaire
/// qui n'appartient à personne.
pub fn dossier_hors_lancement() -> std::path::PathBuf {
    std::env::temp_dir().join("glucose-hors-lancement")
}

impl super::GlucoseApp {
    /// **ACCUEIL-2 — le nœud de bienvenue se voit au premier lancement.** Il naît à l'origine,
    /// et l'origine tombait sous la barre : on lisait sa fin, jamais son titre. Le retrait suit
    /// la hauteur réelle de la bande, à l'échelle de cet écran : aucun nombre à régler.
    pub(super) fn montrer_l_accueil(&mut self) {
        let Some(tableau) = self.store.active_board().map(|t| t.id.clone()) else {
            return;
        };
        let haut = f64::from(self.ui.header_height());
        let mut vue = self.store.viewport();
        vue.x = haut / 2.0;
        vue.y = haut * 1.5;
        self.store.set_viewport(&tableau, vue);
    }

    /// **Le dossier où l'application habite** : ses brouillons et les textes en cours de
    /// frappe, les aperçus des images vues (ETAGES-4), le souvenir de la carte graphique.
    ///
    /// # Une seule porte, et seul le vrai lancement l'ouvre sur le dossier de l'utilisateur
    ///
    /// Le défaut s'est présenté deux fois. Les brouillons d'abord : chaque épreuve devait
    /// penser à en donner un autre, et celles qui n'y pensaient pas écrivaient chez lui (fiche
    /// 37 § 9.3). Puis les **aperçus** : la correction avait laissé leur dossier à part, et
    /// chaque suite d'épreuves en déposait un dans son vrai dossier. Ici, tout ce qu'une
    /// application écrit de durable dérive d'un seul chemin : `new` l'ouvre sur un dossier
    /// temporaire, `main.rs` seul sur celui de l'utilisateur.
    pub fn habiter(&mut self, dossier: &std::path::Path) {
        self.disque.brouillons = dossier.join("brouillons");
        self.disque.documents = dossier.join("documents");
        // Le seul dossier que la feuille de partage offre (PARTAGE-2) : `fichiers_partages.xml`
        // le nomme sous Android, et rien d'autre de ce dossier n'est atteignable.
        self.disque.partages = dossier.join("partages");
        // Une image vue une fois s'ouvrira ensuite déjà montrée (ETAGES-4).
        self.renderer
            .magasin
            .brancher_les_apercus(dossier.join("apercus"));
        self.souvenir_de_la_carte = dossier.join(crate::present::souvenir::FICHIER);
        // Ses raccourcis, posés sur ceux de Glucose (P4, fiche 74).
        self.disque.raccourcis = dossier.join(crate::commandes::utilisateur::FICHIER);
        // Son preset, sous ses couches (PRESET-2) : lu avant elles.
        self.disque.preset = dossier.join(crate::presets::FICHIER);
        self.disque.presets = dossier.join(crate::presets::DOSSIER);
        self.charger_le_preset();
        self.disque.porte_publique = dossier.join(crate::agents::publique::accords::FICHIER);
        self.disque.identite = dossier.join(crate::app::collaborer::identite::FICHIER);
        self.disque.canevas = dossier.join(crate::app::collaborer::reprise::FICHIER);
        self.disque.miroirs = dossier.join("miroirs");
        self.disque.videos_posees = dossier.join(crate::app::collaborer::videos_posees::FICHIER);
        self.disque.videos_recues = dossier.join("videos-recues");
        self.disque.attention.dossier = dossier.join("attention");
        self.charger_les_raccourcis();
        // Son thème, posé sur celui de Glucose (THEME-1, fiche 218).
        self.disque.theme = dossier.join(crate::theme::FICHIER);
        self.charger_le_theme();
        // Sa disposition des tiroirs (DISPOSITION-1, fiche 219).
        self.disque.disposition = dossier.join(crate::dock::disposition::FICHIER);
        self.charger_la_disposition();
    }
}

/// L'interface qu'on trouve au lancement : celle de toujours, et le mot d'accueil.
///
/// Le mot est posé ici, au démarrage, et non dans `UiState::new` : un constructeur d'état ne
/// déclenche pas de notification, et un toast porte une horloge qui rendait tout rendu non
/// reproductible.
pub(super) fn interface_d_accueil() -> crate::ui::UiState {
    let mut ui = crate::ui::UiState::new();
    ui.show_toast(crate::ui::WELCOME_TOAST);
    ui
}

#[cfg(test)]
mod tests;
