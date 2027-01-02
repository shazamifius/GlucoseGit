//! Ce que Glucose montre au premier lancement.
//!
//! Un sujet à part entière, et pas une ligne du constructeur : ce que l'on trouve en ouvrant
//! le logiciel est une décision sur le **document**, qui se lit et se change seule.

use super::{text_card, Renderer, Store};

use crate::commandes::dire::ctrl;

use crate::chemins::NOM_D_UN_DOCUMENT_NEUF;

mod partir;

/// **Ce que dit la carte dans l'interface neuve** (🐞 606), au téléphone comme au PC : les mots qui sont à l'écran. Elle parlait de
/// touches et de molette à un téléphone.
const DANS_LA_NEUVE: &str = "# Bienvenue dans Glucose !\n\n\
     **Texte** écrit une idée. **Flèche** en relie deux.\n\
     **Entourer** les regroupe. **Chercher** les retrouve.\n\
     Tout se garde au fur et à mesure.";

/// **Ce que dit la carte d'accueil** : les gestes, ceux de la main qui la lit. Chacun est
/// joué par une épreuve (`accueil/gestes_tests.rs`) : une carte qui ment serait pire que pas de carte.
fn bienvenue(doigt: bool) -> &'static str {
    if doigt {
        "# Bienvenue dans Glucose !\n\n\
         **Deux touchers dans le vide** ouvrent le menu :\n\
         - **Écrire ici**\n\
         - **Relier deux blocs**, puis toucher l'un, et l'autre\n\
         - **Entourer des blocs**, puis glisser autour\n\
         - **Chercher…**, pour retrouver\n\n\
         **Se déplacer** : un doigt glisse, deux doigts zooment.\n\
         **Revenir en arrière** : toucher l'écran à deux doigts.\n\n\
         Tout se garde au fur et à mesure."
    } else {
        concat!(
            "# Bienvenue dans Glucose !\n\n\
         - **Écrire** : `T` puis un clic\n\
         - **Relier** : `A` puis un clic sur l'un, et sur l'autre\n\
         - **Entourer** : `M` puis glisser autour\n\
         - **Se déplacer** : la molette zoome, le clic droit maintenu déplace\n\
         - **Retrouver** : `",
            ctrl!(),
            "+F`\n\
         - **Revenir en arrière** : `",
            ctrl!(),
            "+Z`\n\n\
         Un clic droit dans le vide ouvre le menu.\n\n\
         Tout se garde au fur et à mesure."
        )
    }
}

/// Le rendu, le document d'accueil et son disque, branchés l'un à l'autre.
pub(super) fn de_quoi_commencer() -> (Renderer, Store, crate::persist::disque::Disque) {
    let mut renderer = Renderer::new();
    let mut store = document_d_accueil(&renderer);
    let disque = brancher_le_disque(&mut renderer, &mut store);
    (renderer, store, disque)
}

/// Le document qu'on trouve au lancement : une carte d'accueil, et rien à défaire.
///
/// Extrait de `new` parce que c'est une décision sur le **document**, pas sur l'application :
/// elle se lit seule, et le constructeur n'a plus qu'à assembler des champs.
pub(super) fn document_d_accueil(renderer: &Renderer) -> Store {
    let mut store = Store::new(NOM_D_UN_DOCUMENT_NEUF);
    let active_bid = store.project.active_board_id.clone();
    let welcome = la_carte(renderer, bienvenue(cfg!(target_os = "android")));
    store.add_annotation(&active_bid, welcome);
    rien_n_est_de_sa_main(&mut store);
    store
}

/// La carte d'accueil naît par la même fabrique qu'une carte posée d'un clic : même
/// largeur de naissance, même hauteur suivie (TEXT-FIT-1).
fn la_carte(renderer: &Renderer, dit: &str) -> glucose_core::types::Annotation {
    let (typo, math) = (&renderer.typography, &renderer.math);
    text_card(typo, math, glucose_core::store::BIENVENUE, 0.0, 0.0, dit)
}

/// Ce qui vient d'être posé l'a été par Glucose, avant tout geste.
fn rien_n_est_de_sa_main(store: &mut Store) {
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
}

/// Le registre qui dit où sont les octets de chaque image (HISTOIRE-1), branché au rendu.
///
/// Le document d'accueil n'a pas de fichier : il est l'état de départ, que la base de son
/// brouillon écrira au premier geste.
pub(super) fn brancher_le_disque(
    renderer: &mut Renderer,
    store: &mut Store,
) -> crate::persist::disque::Disque {
    let disque = crate::persist::disque::Disque::nouveau(store.project.clone());
    // L'atelier lit les octets des images là où le registre les dit : le document, ou le
    // fichier d'où elles viennent tant qu'elles n'y sont pas scellées.
    renderer
        .magasin
        .atelier
        .brancher_les_objets(std::sync::Arc::clone(&disque.objets));
    let objets = std::sync::Arc::clone(&disque.objets);
    store.cles = glucose_core::store::sorties::Cles::donnees_par(move |cle| objets.sortir(cle));
    disque
}

impl super::GlucoseApp {
    /// **ACCUEIL-2 — le nœud de bienvenue se voit au premier lancement.** Il naît à l'origine,
    /// et l'origine tombait sous la barre : on lisait sa fin, jamais son titre. Le retrait suit
    /// la hauteur réelle de la bande, à l'échelle de cet écran : aucun nombre à régler.
    ///
    /// **Et il se lit** (fiche 523) : ses lettres ont la taille de celles de l'interface, moins s'il ne tenait pas dans
    /// `fenetre`, qui vient de naître. Au téléphone, il s'écrivait trois fois trop petit.
    pub(crate) fn montrer_l_accueil(&mut self, fenetre: (f32, f32)) {
        let Some(tableau) = self.store.active_board().map(|t| t.id.clone()) else {
            return;
        };
        // L'interface neuve mesure l'écran avant lui : étroite, sa bande est plus haute (fiche 725).
        crate::ui::neuve::decider(
            &mut self.ui,
            &self.renderer.typography,
            &self.store,
            fenetre,
        );
        self.dire_l_accueil_de_cette_interface();
        let haut = f64::from(self.ui.header_height());
        // Ce que la barre d'état du téléphone prend en haut n'est pas une marge de côté.
        let marge = (haut - f64::from(self.ui.marge_du_haut())) / 2.0;
        let (w, h) = self.ui.ecran_visible(fenetre).cotes();
        let mut vue = self.store.viewport();
        vue.scale = f64::from(self.ui.scale());
        if let Some(boite) = self.store.content_bounds(&tableau) {
            let place = (
                f64::from(w) - 2.0 * marge,
                f64::from(h) - haut - 2.0 * marge,
            );
            if place.0 > 0.0 && place.1 > 0.0 {
                let tient = (place.0 / boite.width).min(place.1 / boite.height);
                vue.scale = vue.scale.min(tient);
            }
        }
        vue.x = marge;
        vue.y = haut + marge;
        self.store.set_viewport(&tableau, vue);
        self.lancement.accueil_montre = Some((self.store.viewport(), self.store.version));
    }

    /// **La fenêtre prend sa vraie taille, ou sa vraie échelle** (fiche 725) : sous Wayland, elle naît sans les connaître, et
    /// l'accueil restait minuscule, son titre sous la bande. Il se replace tant que personne n'a bougé la vue ni rien écrit.
    pub(super) fn replacer_l_accueil(&mut self, fenetre: (f32, f32)) {
        if self.lancement.accueil_montre == Some((self.store.viewport(), self.store.version)) {
            self.montrer_l_accueil(fenetre);
        }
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
        // Le disque pose tous ses chemins d'un seul dossier (fiche 322, pas 3).
        self.disque.habiter(dossier);
        // Qui je suis, pour mes rideaux (PARTAGE-3, 🐞 137) : seuls les miens n'écoutent que moi.
        let moi = crate::app::collaborer::identite::Identite::la_sienne(&self.disque.identite);
        self.store.proprietaire = Some(moi.nom);
        self.store.appareil =
            crate::app::collaborer::signature::de_l_appareil(&self.disque.appareil);
        self.store.secret_des_lettres = crate::plateforme::hasard::octets().ok();
        // Une image vue une fois s'ouvrira ensuite déjà montrée (ETAGES-4).
        self.renderer
            .magasin
            .brancher_les_apercus(dossier.join("apercus"));
        self.souvenir_de_la_carte = dossier.join(crate::present::souvenir::FICHIER);
        // Ses couches, relues de son dossier : son preset (PRESET-2) sous ses raccourcis (P4,
        // fiche 74), son thème (THEME-1, fiche 218), sa disposition des tiroirs (DISPOSITION-1,
        // fiche 219). Chacune ne lit que son propre fichier.
        self.charger_le_preset();
        self.charger_les_raccourcis();
        self.charger_le_theme();
        self.charger_la_disposition();
    }
}

/// L'interface qu'on trouve au lancement : celle de toujours, et le mot d'accueil.
///
/// Le mot est posé ici, au démarrage, et non dans `UiState::new` : un constructeur d'état ne
/// déclenche pas de notification, et un toast porte une horloge qui rendait tout rendu non
/// reproductible.
pub(super) fn interface_d_accueil(disque: &crate::persist::disque::Disque) -> crate::ui::UiState {
    let mut ui = crate::ui::UiState::new();
    ui.objets = std::sync::Arc::clone(&disque.objets);
    ui.show_toast(crate::ui::WELCOME_TOAST);
    ui
}

#[cfg(test)]
mod gestes_tests;
#[cfg(test)]
mod tests;
