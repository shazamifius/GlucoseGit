//! Gestion du presse-papiers (collage d'images et texte) et import de fichiers.

use crate::app::GlucoseApp;
use crate::error::DesktopError;
use crate::interactions::presse_papiers;
use crate::plateforme::disque_d_ici::si_c_est_ici;
use glucose_core::types::BoardImage;
use std::path::{Path, PathBuf};

pub(crate) mod ailleurs;
pub(crate) mod collage;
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
        self.importer_ce_qu_on_choisit(filtre_de_l_import());
    }

    /// Le choix peut revenir tard : il se posera sous le curseur d'à présent, sur le tableau d'à présent.
    #[cfg(not(target_os = "android"))]
    fn importer_ce_qu_on_choisit(&mut self, dialogue: crate::dialogue::Fichier) {
        let endroit = self.endroit(self.origine_de_l_import());
        self.demander_un_fichier(
            dialogue,
            crate::dialogue::Mode::Plusieurs,
            crate::persist::choix::Demande::ImporterDesImages(endroit),
        );
    }

    /// **« Ajouter des fichiers… »** : n'importe lesquels, plusieurs à la fois. Ils se posent comme s'ils étaient déposés ;
    /// au téléphone, où l'on ne dépose rien, c'est la seule porte avec « Partager ».
    pub(crate) fn choisir_des_fichiers(&mut self) {
        #[cfg(target_os = "android")]
        self.choisir_au_telephone(crate::plateforme::partage::Choix::Fichiers);
        #[cfg(not(target_os = "android"))]
        self.importer_ce_qu_on_choisit(crate::dialogue::fichier());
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
    /// une erreur.
    pub fn importer_des_fichiers(&mut self, paths: &[PathBuf]) {
        let endroit = self.endroit(self.origine_de_l_import());
        self.deposer_les_fichiers(paths, &endroit);
    }

    /// Sous le curseur ; s'il est sur la barre du haut, à l'origine du monde.
    fn origine_de_l_import(&self) -> (f64, f64) {
        if self.mouse_pos.1 < self.ui.header_height() as f64 {
            (0.0, 0.0)
        } else {
            self.store
                .viewport()
                .vers_le_monde((self.mouse_pos.0, self.mouse_pos.1))
        }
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
            && self.poser_au_large_d_un_geste(board, (wx, wy), |app| {
                app.place_image_file(board, path, (wx, wy)).is_ok()
                    || app.poser_une_video(board, path, (wx, wy))
            })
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
        self.poser_au_large_d_un_geste(board, (wx, wy), |app| app.store.add_annotation(board, ann));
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
        image: crate::plateforme::selection::Image,
        (wx, wy): (f64, f64),
    ) {
        use crate::persist::objets::Source;
        use crate::plateforme::selection::Image;
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let src = format!("collee:{nanos}");
        let (w, h) = match image {
            // Ce que l'autre application a posé se garde tel quel, et se montre comme une photo déposée (🐞 463).
            Image::Octets(octets) => {
                let Some(taille) = crate::dimensions::dimensions_des_octets(&octets) else {
                    return;
                };
                self.disque
                    .objets
                    .poser(&src, Source::Memoire(std::sync::Arc::new(octets)));
                taille
            }
            Image::Pixels(p) => {
                let taille = (p.width as u32, p.height as u32);
                let (promesse, parole) = crate::persist::objets::Promesse::nouvelle();
                self.disque.objets.poser(&src, Source::Promise(promesse));
                self.renderer.magasin.adopter(&src, p.bytes, taille, parole);
                taille
            }
        };
        // Une image collée naît bornée en largeur, son rapport préservé : un rendu de
        // navigateur peut faire plusieurs milliers de pixels, et naître plus large que le
        // tableau n'aide personne.
        let (w, h) = (f64::from(w), f64::from(h));
        let large = w.min(600.0);
        let haute = h * (large / w.max(1.0));
        let id = self.store.generate_id("img-paste");
        let mut img = BoardImage::new(id, wx, wy, large, haute);
        img.src = Some(src);
        img.original_width = w;
        img.original_height = h;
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
// Un `Ctrl+V` sur le *canevas* y pose une image ou une carte ; pendant une saisie, il colle **dans** le
// texte, à la place de la sélection : [`collage::Cible`] dit lequel. Copier, ici.

impl GlucoseApp {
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
            Ok(()) => {
                self.voir_si_un_texte_se_colle();
                true
            }
            Err(err) => {
                self.echec_presse_papiers(err);
                false
            }
        }
    }
}

#[cfg(test)]
mod tests;
