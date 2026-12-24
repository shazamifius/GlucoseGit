//! Gestion du presse-papiers (collage d'images et texte) et import de fichiers.

use crate::app::GlucoseApp;
use crate::error::DesktopError;
use crate::interactions::presse_papiers;
use crate::plateforme::disque_d_ici::si_c_est_ici;
use glucose_core::types::BoardImage;
use std::path::{Path, PathBuf};

mod formes;
pub(crate) mod lot;
mod menu_image;
pub(crate) use menu_image::fichier_de_l_image;
mod ombre;
use crate::plateforme::selection::{Fichier, Formes};
pub use lot::Echanges;

/// Extensions proposées par le dialogue d'import — celui du bureau : le téléphone a son
/// sélecteur de photos (fiche 56). Le filtre seulement : c'est le décodeur qui dit ce qui est une
/// image, comme au dépôt. HEIC et HEIF depuis HEIC-2 (fiche 161).
#[cfg(not(target_os = "android"))]
pub(crate) const IMAGE_EXTENSIONS: [&str; 8] =
    ["png", "jpg", "jpeg", "webp", "gif", "bmp", "heic", "heif"];

/// **Le nom de « Ajouter des images… »** : les vidéos y entrent là où elles jouent (fiche 172
/// § 6) ; ailleurs, le bouton ne promet pas ce que Glucose ne sait pas encore montrer. Son filtre
/// suit le même drapeau : le nom et le dialogue changent ensemble.
pub(crate) const NOM_DE_L_IMPORT: &str = if crate::renderer::video::PREVUES_ICI {
    "Ajouter des images et des vidéos…"
} else {
    "Ajouter des images…"
};

/// La plus grande dimension d'une image qu'on pose : au-delà, elle se réduit à cette taille.
const POSE_MAX: f64 = 600.0;

/// **La taille à laquelle une image se pose** : la sienne, réduite pour tenir dans
/// [`POSE_MAX`], et jamais sous cinquante.
pub(crate) fn taille_posee((w, h): (f64, f64)) -> (f64, f64) {
    let scale = if w > POSE_MAX || h > POSE_MAX {
        (POSE_MAX / w).min(POSE_MAX / h)
    } else {
        1.0
    };
    ((w * scale).max(50.0), (h * scale).max(50.0))
}

/// **La taille à laquelle une copie se pose** : celle qu'aura son original. Une copie de
/// Pinterest n'est jamais plus grande que lui, et la taille posée d'une image plus grande que
/// [`POSE_MAX`] ne dépend que de ses proportions — la copie s'y pose donc, agrandie s'il le
/// faut, et l'original prend sa place sans que rien ne bouge (fiche 53 § 9).
pub(crate) fn taille_d_un_apercu((w, h): (f64, f64)) -> (f64, f64) {
    let agrandir = (POSE_MAX / w.max(h).max(1.0)).max(1.0);
    taille_posee((w * agrandir, h * agrandir))
}

/// **Le filtre du dialogue d'import** : les images, et les vidéos là où elles jouent — sous le
/// même drapeau que [`NOM_DE_L_IMPORT`].
#[cfg(not(target_os = "android"))]
fn filtre_de_l_import() -> crate::dialogue::Fichier {
    let dialogue = crate::dialogue::fichier();
    if !crate::renderer::video::PREVUES_ICI {
        return dialogue.filtre("Images", &IMAGE_EXTENSIONS);
    }
    let video = crate::renderer::video::signature::EXTENSIONS;
    let toutes: Vec<&str> = IMAGE_EXTENSIONS.iter().chain(&video).copied().collect();
    dialogue.filtre("Images et vidéos", &toutes)
}

impl GlucoseApp {
    /// Ouvre le dialogue natif d'import (Ctrl+I, bouton « Ajouter » de la barre).
    pub fn pick_and_import_images(&mut self) {
        // **Sous Android, le sélecteur de photos du système** (fiche 56) : ce qu'on y choisit
        // revient comme un partage, par le même chemin qu'une image envoyée de la galerie.
        #[cfg(target_os = "android")]
        self.choisir_au_telephone(crate::plateforme::partage::Choix::Photos);
        #[cfg(not(target_os = "android"))]
        self.demander_un_fichier(
            filtre_de_l_import(),
            crate::dialogue::Mode::Plusieurs,
            crate::persist::choix::Demande::ImporterDesImages,
        );
    }

    /// **« Ajouter des fichiers… »** : n'importe lesquels, plusieurs à la fois. Ils se posent comme s'ils étaient déposés ;
    /// au téléphone, où l'on ne dépose rien, c'est la seule porte avec « Partager ».
    pub(crate) fn choisir_des_fichiers(&mut self) {
        #[cfg(target_os = "android")]
        self.choisir_au_telephone(crate::plateforme::partage::Choix::Fichiers);
        #[cfg(not(target_os = "android"))]
        self.demander_un_fichier(
            crate::dialogue::fichier(),
            crate::dialogue::Mode::Plusieurs,
            crate::persist::choix::Demande::ImporterDesImages,
        );
    }

    /// Le sélecteur d'Android : ce qu'on y choisit revient comme un partage.
    #[cfg(target_os = "android")]
    fn choisir_au_telephone(&mut self, quoi: crate::plateforme::partage::Choix) {
        if !crate::plateforme::partage::choisir(quoi) {
            crate::dire_erreur!("[Glucose] aucun selecteur n'est branche : {quoi:?}");
        }
    }

    /// **Pose les fichiers choisis au dialogue d'import**, comme s'ils étaient déposés sous le
    /// curseur (fiche 172 § 6) : une image se pose, une vidéo pose sa question (VIDEO-2), un
    /// fichier qui n'est ni l'une ni l'autre devient un lanceur — un geste, un compte-rendu.
    /// Il avait sa propre boucle, qui ne savait poser que des images : une vidéo choisie y était
    /// une erreur. Le curseur sur la barre du haut : à l'origine du monde.
    pub fn importer_des_fichiers(&mut self, paths: &[PathBuf]) {
        let origine = if self.mouse_pos.1 < self.ui.header_height() as f64 {
            (0.0, 0.0)
        } else {
            self.store
                .viewport()
                .vers_le_monde((self.mouse_pos.0, self.mouse_pos.1))
        };
        self.deposer(paths, Vec::new(), &[], origine, None);
    }

    /// Pose une image à un point du monde, et rend la **largeur** qu'elle occupe.
    ///
    /// La largeur sert à ce qui pose une suite d'images côte à côte. C'est le seul endroit
    /// qui sait fabriquer une image depuis un chemin — l'import par dialogue, le collage et
    /// le glisser-déposer passent tous par ici plutôt que d'en avoir chacun sa version.
    ///
    /// **Elle ne parle pas.** L'échec est une erreur rendue, jamais un toast : pour
    /// l'import par dialogue un fichier illisible est une faute à signaler, alors que pour
    /// le glisser-déposer c'est simplement la preuve que ce n'était pas une image, et que
    /// le fichier mérite un lanceur. Un toast posé ici mentirait dans le second cas.
    pub(crate) fn place_image_file(
        &mut self,
        board: &str,
        path: &Path,
        (x, y): (f64, f64),
    ) -> Result<f64, DesktopError> {
        let path_str = path
            .to_str()
            .ok_or_else(|| DesktopError::ImageDimensionsFailed {
                path: path.to_string_lossy().into_owned(),
                reason: "chemin illisible".to_string(),
            })?;
        // La **signature** du fichier décide, pas son extension. `image_dimensions` choisit
        // son décodeur d'après l'extension seule : un PNG nommé `.bin` — ou renommé `.jpg`,
        // ce qui est courant sur ce qui vient du web — lui est illisible. `with_guessed_format`
        // lit l'en-tête et tranche pour de bon, ce qui est la seule façon de tenir la
        // promesse du glisser-déposer : c'est le décodeur qui dit ce qui est une image.
        // L'en-tête seul : `into_dimensions` lit tout un JPEG (fiche 164 § 8).
        let dimensions = crate::dimensions::dimensions_du_fichier(path);
        let (w, h) = match dimensions {
            Ok((w, h)) => (f64::from(w), f64::from(h)),
            Err(err) => {
                let filename = path.file_name().and_then(|n| n.to_str()).unwrap_or("image");
                return Err(DesktopError::ImageDimensionsFailed {
                    path: filename.to_string(),
                    reason: err.to_string(),
                });
            }
        };
        let cle = self.disque.objets.poser_un_fichier(path_str);
        Ok(self.poser_une_image(board, cle, (w, h), (x, y)))
    }

    /// **Pose une image de dimensions connues** sous cette clé, et rend sa largeur : un fichier
    /// déposé, ou des octets qu'une page a livrés (DEPOT-4) — la même naissance pour les deux.
    pub(crate) fn poser_une_image(
        &mut self,
        board: &str,
        src: String,
        (w, h): (f64, f64),
        (x, y): (f64, f64),
    ) -> f64 {
        let (final_w, _) = taille_posee((w, h));
        self.poser_une_image_a(board, src, (w, h), taille_posee((w, h)), (x, y));
        final_w
    }

    /// **Pose une image à cette taille**, et rend son identifiant — la taille d'une copie de
    /// Pinterest est celle qu'aura son original (fiche 53 § 9).
    pub(crate) fn poser_une_image_a(
        &mut self,
        board: &str,
        src: String,
        (w, h): (f64, f64),
        (final_w, final_h): (f64, f64),
        (x, y): (f64, f64),
    ) -> String {
        let id = self.store.generate_id("img");
        let mut img = BoardImage::new(id.clone(), x, y, final_w, final_h);
        img.src = Some(src);
        img.original_width = w;
        img.original_height = h;
        self.store.add_image(board, img);
        id
    }

    /// Coller depuis le presse-papiers (Image ou Texte).
    pub fn paste_from_clipboard(&mut self) {
        let active_bid = self.store.project.active_board_id.clone();
        let vp = self.store.viewport();
        let (wx, wy) = vp.vers_le_monde((self.mouse_pos.0, self.mouse_pos.1));
        // 0. Un lot de nœuds — copié ici ou dans une autre fenêtre de Glucose (fiche 51 § 2).
        if self.coller_un_lot(&active_bid, (wx, wy)) {
            return;
        }
        // 0 bis. **Le presse-papiers d'Android** (fiche 171) : il se lit une fois — chaque
        // lecture des données d'une autre application, Android 12 la dit à l'écran.
        #[cfg(any(target_os = "android", test))]
        if let Some(colle) = crate::plateforme::presse_papiers::telephone::coller(self.mouse_pos) {
            if let crate::plateforme::presse_papiers::telephone::Colle::Texte(texte) = colle {
                self.coller_un_texte(&active_bid, (wx, wy), &texte);
            }
            return;
        }

        let colle = presse_papiers::ouvrir().and_then(|mut clipboard| {
            self.coller_ce_qu_il_porte(&mut clipboard, &active_bid, (wx, wy))
        });
        if let Err(e) = colle {
            self.echec_presse_papiers(e);
        }
    }

    /// **Colle la première forme que porte le presse-papiers** : une image, des fichiers, un
    /// texte. Vide, rien ne se passe et rien ne se dit. Une forme qui ne se lit pas n'arrête pas
    /// la suivante (une image illisible n'empêche pas son texte d'être collé) ; si rien ne se
    /// colle, la première cause est rendue, et le geste la dit (🐞 151) — avant, elle passait
    /// pour un vide. Collée malgré elle, la cause va à la sortie seule.
    fn coller_ce_qu_il_porte(
        &mut self,
        clipboard: &mut presse_papiers::Acces,
        board: &str,
        (wx, wy): (f64, f64),
    ) -> Result<(), String> {
        let mut cause = None;
        // 1. Une image bitmap — navigateur, capture d'écran.
        if let Some(img_data) = retenir(clipboard.image(), &mut cause) {
            self.coller_image(board, &img_data, (wx, wy));
            return colle_malgre(cause);
        }
        // 1 bis. Des fichiers copiés dans un gestionnaire de fichiers (fiche 100) : ils se posent
        // sous le curseur comme s'ils y étaient déposés — une image, un texte lisible, un
        // lanceur —, en un seul geste.
        let fichiers = retenir(clipboard.fichiers().map(Some), &mut cause).unwrap_or_default();
        if !fichiers.is_empty() {
            self.deposer(&fichiers, Vec::new(), &[], (wx, wy), None);
            return colle_malgre(cause);
        }
        // 2. Un texte, ou le chemin d'un fichier.
        if let Some(text) = retenir(clipboard.texte(), &mut cause) {
            self.coller_un_texte(board, (wx, wy), &text);
            return colle_malgre(cause);
        }
        cause.map_or(Ok(()), Err)
    }

    /// **Pose un texte collé** en ce point du monde — ou, s'il est le chemin absolu d'une image
    /// ou d'une vidéo, elle (fiche 172 § 6).
    ///
    /// Tout fichier existant passait pour une image : « Cargo.toml », relatif au dossier d'où
    /// Glucose est parti, n'était plus collé, et une erreur le remplaçait. Un texte qui n'est pas
    /// une image ni une vidéo reste un texte : rien de ce qu'on colle ne se perd. Un fichier
    /// copié dans l'explorateur arrive par sa propre forme (1 bis), pas par ici. Un chemin qui
    /// mène à une autre machine reste un texte aussi, sans qu'on aille y voir (🐞 299).
    pub(crate) fn coller_un_texte(&mut self, board: &str, (wx, wy): (f64, f64), text: &str) {
        let trimmed = text.trim();
        let path = Path::new(trimmed);
        if path.is_absolute()
            && si_c_est_ici(path, Path::is_file)
            && (self.place_image_file(board, path, (wx, wy)).is_ok()
                || self.poser_une_video(board, path, (wx, wy)))
        {
            self.sonder();
            return;
        }

        // **Une adresse seule pose sa page** (fiche 202) : son lien tout de suite, cliquable, et
        // la page à sa place quand elle vient, sous la forme qu'il a choisie (fiche 523).
        if crate::plateforme::sources::decouper(trimmed).is_some()
            && !trimmed.contains(char::is_whitespace)
        {
            self.coller_une_adresse(board, (wx, wy), trimmed);
            return;
        }

        // Coller en tant que carte texte, **par la fabrique**.
        //
        // Elle construisait la carte à la main, avec 44 unités de haut écrites en dur. Un texte
        // collé de vingt lignes se dessinait donc sur huit cents unités et ne se cliquait que
        // sur quarante-quatre : la mise en page prend le maximum de la hauteur déclarée et de
        // celle du texte, l'arbitre de clic interroge la boîte du document, et les deux
        // divergeaient d'un facteur vingt. C'est ce que « les textes trop longs deviennent
        // impossibles à sélectionner » décrivait.
        //
        // La fabrique mesure ; personne d'autre n'a à savoir comment.
        let aid = self.store.generate_id("text");
        let ann = crate::interactions::tools::text_card(
            &self.renderer.typography,
            &self.renderer.math,
            aid,
            wx,
            wy,
            trimmed,
        );
        // Sans message : la carte apparaît sous le curseur, et cela se regarde.
        self.store.add_annotation(board, ann);
        self.sonder();
    }
}

impl GlucoseApp {
    /// Pose sur le tableau une image venue du presse-papiers.
    ///
    /// # COLLER-1 — rien de lourd sur le fil qui dessine
    ///
    /// L'image s'encodait en PNG ici, dans le geste : 15 ms pour une épingle, 150 pour une
    /// capture 4K, mesurés — l'écran figé le temps d'un `Ctrl+V`. Elle se pose maintenant tout
    /// de suite, en chemin, et c'est un ouvrier de l'atelier qui l'encode et fait sa pyramide,
    /// à partir des pixels mêmes : rien à décoder.
    ///
    /// # COLLER-3 — plus aucun fichier
    ///
    /// Son PNG s'écrivait dans le dossier temporaire du système, que le scribe relisait :
    /// 1 638 fichiers chez lui, 2,9 Go, que rien n'effaçait et que Windows pouvait vider. Sa clé
    /// est désormais un nom, et ses octets une **promesse** que l'atelier tient et que le
    /// scribe attend, avant le geste qui la pose ([`crate::persist::objets::Promesse`]).
    pub(crate) fn coller_image(
        &mut self,
        board: &str,
        img_data: &crate::plateforme::selection::Pixels,
        (wx, wy): (f64, f64),
    ) {
        let (w, h) = (img_data.width, img_data.height);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let src = format!("collee:{nanos}");
        let (promesse, parole) = crate::persist::objets::Promesse::nouvelle();
        self.disque
            .objets
            .poser(&src, crate::persist::objets::Source::Promise(promesse));
        self.renderer
            .magasin
            .adopter(&src, img_data.bytes.clone(), (w as u32, h as u32), parole);
        // Une image collée naît bornée en largeur, son rapport préservé : un rendu de
        // navigateur peut faire plusieurs milliers de pixels, et naître plus large que le
        // tableau n'aide personne.
        let large = (w as f64).min(600.0);
        let haute = (h as f64) * (large / (w as f64).max(1.0));
        let id = self.store.generate_id("img-paste");
        let mut img = BoardImage::new(id, wx, wy, large, haute);
        img.src = Some(src);
        img.original_width = w as f64;
        img.original_height = h as f64;
        self.poser_une_image_collee(board, img);
    }

    /// Le seul endroit qui pose une image collée. Sans message : elle apparaît sous le curseur,
    /// et cela se regarde — comme un vol réussi se tait.
    fn poser_une_image_collee(&mut self, board: &str, img: BoardImage) {
        self.store.add_image(board, img);
        self.sonder();
    }
}

// ── Le presse-papiers **dans** un texte ─────────────────────────────────────
//
// `paste_from_clipboard` colle dans le *canevas* : une image devient une image, un texte
// devient une carte. Pendant une saisie, `Ctrl+V` veut dire tout autre chose — coller **dans**
// le texte, à la place de la sélection — et c'est ce que ces deux méthodes servent.

/// Ce qu'une forme du presse-papiers porte ; un échec, retenu dans `cause` s'il est le premier.
fn retenir<T>(lu: presse_papiers::Lu<T>, cause: &mut Option<String>) -> Option<T> {
    lu.unwrap_or_else(|e| {
        cause.get_or_insert(e);
        None
    })
}

/// Une forme collée après l'échec d'une autre : le collage a eu lieu, l'échec va à la sortie.
fn colle_malgre(cause: Option<String>) -> Result<(), String> {
    if let Some(e) = cause {
        crate::dire!(
            "[Glucose] presse-papiers : une forme ne se lisait pas ({e}), une autre est collée"
        );
    }
    Ok(())
}

impl GlucoseApp {
    /// Le texte du presse-papiers, s'il y en a un ; vide, rien ne se dit (🐞 151 : avant, un
    /// presse-papiers sans texte faisait dire « ne porte rien de tel » à chaque `Ctrl+V`).
    ///
    /// Les fins de ligne Windows sont ramenées à `\n` : le modèle ne connaît qu'un saut de
    /// ligne, et laisser passer un `\r` ferait apparaître un caractère de contrôle au milieu
    /// d'une carte — invisible à l'écran, bien présent dans le document et dans l'export.
    pub(crate) fn clipboard_text(&mut self) -> Option<String> {
        match presse_papiers::ouvrir().and_then(|mut c| c.texte()) {
            Ok(texte) => texte.map(|t| t.replace("\r\n", "\n").replace('\r', "\n")),
            Err(err) => {
                self.echec_presse_papiers(err);
                None
            }
        }
    }

    /// Copie le texte sélectionné ; `couper` l'efface ensuite.
    ///
    /// Une sélection vide ne copie rien et ne vide pas le presse-papiers : `Ctrl+C` sans
    /// sélection est un geste sans effet, pas un geste destructeur.
    pub(crate) fn copy_selected_text(&mut self, couper: bool) {
        let Some(session) = self.editing_session.as_ref() else {
            return;
        };
        let texte = session.selection.slice(&session.buffer).to_string();
        if texte.is_empty() {
            return;
        }
        if !self.ecrire_presse_papiers(texte) {
            return;
        }
        if couper {
            if let Some(session) = self.editing_session.as_mut() {
                session.selection = glucose_core::text::selection::replace(
                    &mut session.buffer,
                    session.selection,
                    "",
                );
            }
        }
    }
}

impl GlucoseApp {
    /// Le seul endroit qui dise qu'un échange avec le presse-papiers a échoué.
    ///
    /// Lire et écrire disaient la même phrase chacun de son côté : deux endroits à relire le
    /// jour où elle change, pour une seule chose à dire. Un échec du presse-papiers ne se voit
    /// nulle part — c'est justement le cas où un toast a quelque chose à apprendre.
    fn echec_presse_papiers(&mut self, err: impl std::fmt::Display) {
        crate::dire!("[Glucose] presse-papiers : {err}");
        self.ui.show_toast(format!("Presse-papiers : {err}"));
    }

    /// Écrit `texte` dans le presse-papiers du système. Rend `false` si l'écriture a échoué.
    ///
    /// Un seul site pour un seul message : trois endroits disaient la même phrase d'échec,
    /// donc trois endroits à relire le jour où elle change. Un échec du presse-papiers ne se
    /// voit nulle part — c'est le cas où un toast a vraiment quelque chose à apprendre.
    pub(crate) fn ecrire_presse_papiers(&mut self, texte: String) -> bool {
        match presse_papiers::ouvrir().and_then(|mut c| c.ecrire(texte)) {
            Ok(()) => true,
            Err(err) => {
                self.echec_presse_papiers(err);
                false
            }
        }
    }
}

#[cfg(test)]
mod tests;
