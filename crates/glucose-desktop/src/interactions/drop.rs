//! Ce qu'un fichier déposé sur le canevas devient.
//!
//! # Ce que Glucose Tauri fait, et ce qui manquait ici
//!
//! Glucose Tauri **route** ce qu'on lui dépose (`dropHandler.ts`) : un fichier lisible
//! devient une carte de texte, une image se pose, un dossier devient un miroir, et tout le
//! reste devient une tuile qui mène au fichier. Ici, tout ce qui tombait sur la fenêtre
//! était supposé être une image — un `.rs` déposé produisait un message d'erreur de
//! décodeur, et rien d'autre.
//!
//! # Trois issues, et une seule question posée au décodeur
//!
//! 1. **lisible** — le noyau le dit ([`glucose_core::file_kind`]), et le contenu se pose
//!    en Markdown, dans un bloc marqué de son langage s'il y a lieu ;
//! 2. **image** — on ne le devine pas par son extension : on **tente l'en-tête**. Une liste
//!    d'extensions diverge toujours de ce que le décodeur sait lire, et la divergence se
//!    voit à l'écran ;
//! 3. **le reste** — un lanceur : une tuile carrée, teintée par son extension, qui mène au
//!    fichier.
//!
//! **Un dossier** devient son miroir ([`super::miroir_disque`]) — un dossier
//! de Glucose qui montre ce qu'il contient, lu un niveau à la fois ; un dossier qu'on ne peut pas
//! lire reste une tuile qui y mène.
//!
//! # Pourquoi un lanceur **révèle** au lieu d'ouvrir
//!
//! Glucose Tauri ouvre le fichier dans son application. Ici, le double-clic ouvre
//! l'explorateur du système **sur** le fichier, sélectionné mais pas lancé.
//!
//! Ce n'est pas de la prudence de principe. [`super::links`] refuse déjà tout ce qui n'est
//! ni `http://` ni `https://`, et il écrit pourquoi : un `.glucose` se reçoit de quelqu'un,
//! et rien de ce qu'il contient ne doit pouvoir faire exécuter quoi que ce soit. Or le
//! texte d'une tuile et son `source_file` sont deux champs indépendants : une tuile qui
//! affiche « Rapport.pdf » peut pointer sur autre chose. Ouvrir directement rouvrirait le
//! trou que `links` ferme, dans le même document et par un geste plus banal encore.
//!
//! Révéler montre le **vrai** fichier, avec son vrai nom, et laisse la main. C'est un cas
//! où suivre Glucose Tauri à l'identique serait le suivre dans une faute.

use crate::app::GlucoseApp;
use crate::plateforme::moisson::{self, Recu};
use glucose_core::file_kind;
use glucose_core::store::agents::Maison;
use glucose_core::store::journal::Etiquette;
use glucose_core::types::Annotation;
use std::path::{Path, PathBuf};

mod lisible;
mod lot;
mod rendu;
pub(crate) use lot::Lot;
pub(crate) use rendu::rendu_d_un_ensemble;
use rendu::{avec_l_echec, avec_les_remarques, compte_rendu};

/// Décalage entre deux nœuds d'un même lot, en unités monde — la cascade de Glucose Tauri.
const CASCADE: f64 = 28.0;

/// La tuile carrée d'un lanceur, en unités monde (Glucose Tauri : 150 × 140).
const LAUNCHER_SIZE: (f64, f64) = (150.0, 140.0);

/// Le corps d'un lanceur : le nom d'un fichier tient sur une tuile, pas sur une carte.
const LAUNCHER_FONT: f64 = 11.0;

/// Largeur d'une carte née d'un fichier, en unités monde (Glucose Tauri : 520).
const READABLE_WIDTH: f64 = 520.0;

/// Corps d'une carte née d'un fichier : plus petit que la normale, car on y verse du code.
const READABLE_FONT: f64 = 12.0;

/// La teinte d'un lanceur, par extension — reprise de Glucose Tauri (`EXT_COLOR`).
///
/// **Triée**, comme la table du noyau, et pour la même raison : un doublon ou une faute de
/// frappe ne peut pas entrer sans qu'un test le dise.
const ACCENT: &[(&str, &str)] = &[
    ("7z", "#a78bfa"),
    ("abc", "#888888"),
    ("aep", "#9999ff"),
    ("ai", "#ff9a00"),
    ("avi", "#f87171"),
    ("blend", "#e87d0d"),
    ("c", "#60a5fa"),
    ("c4d", "#086adb"),
    ("clip", "#333333"),
    ("cpp", "#60a5fa"),
    ("doc", "#2b579a"),
    ("docx", "#2b579a"),
    ("drp", "#ff6a00"),
    ("exr", "#2dd4a8"),
    ("fbx", "#f87171"),
    ("glb", "#f87171"),
    ("gltf", "#f87171"),
    ("gz", "#a78bfa"),
    ("hip", "#ff6600"),
    ("hipnc", "#ff6600"),
    ("indd", "#ff3366"),
    ("js", "#f59e0b"),
    ("json", "#f59e0b"),
    ("kra", "#2d9b27"),
    ("ma", "#00aaff"),
    ("mb", "#00aaff"),
    ("md", "#888888"),
    ("mkv", "#f87171"),
    ("mov", "#f87171"),
    ("mp4", "#f87171"),
    ("nk", "#ffcc00"),
    ("nuke", "#ffcc00"),
    ("obj", "#f87171"),
    ("pdf", "#e53e3e"),
    ("pptx", "#d24726"),
    ("prproj", "#9999ff"),
    ("psd", "#31a8ff"),
    ("py", "#3b82f6"),
    ("rar", "#a78bfa"),
    ("rs", "#f97316"),
    ("tar", "#a78bfa"),
    ("ts", "#3b82f6"),
    ("txt", "#888888"),
    ("usd", "#fbbf24"),
    ("xcf", "#7b3ebb"),
    ("xls", "#217346"),
    ("xlsx", "#217346"),
    ("zip", "#a78bfa"),
];

/// La teinte d'un lanceur pour cette extension, ou la teinte neutre de Glucose Tauri.
fn accent_of(ext: &str) -> &'static str {
    ACCENT
        .binary_search_by_key(&ext, |(key, _)| key)
        .map_or("#1a1a2e", |index| ACCENT[index].1)
}

/// Le nom d'un fichier, sans son chemin.
pub(crate) fn file_name_of(path: &Path) -> String {
    path.file_name()
        .and_then(|n| n.to_str())
        .map_or_else(|| path.to_string_lossy().into_owned(), str::to_string)
}

impl GlucoseApp {
    /// Le point du monde où un lot déposé se pose : le centre de ce qu'on regarde.
    ///
    /// **Là où le curseur a lâché quand on le sait**, et le centre de ce qu'on regarde sinon.
    ///
    /// winit **reçoit** la position du curseur — `IDropTarget::Drop` la prend en paramètre —
    /// et la jette : son paramètre s'appelle `_pt`. Et pendant un glisser, Windows ne remonte
    /// aucun mouvement de souris à la fenêtre, donc la dernière position connue date d'avant
    /// le geste, parfois de plusieurs minutes. Poser au centre était le seul choix
    /// **prévisible** qui restât.
    ///
    /// Depuis DEPOT-WEB-1, la cible de dépôt du projet la transmet, et ce module cesse d'être
    /// aveugle — mais seulement là où un pont existe. Le centre reste donc la réponse quand
    /// personne ne l'a dite, et c'est ce que `client` vaut alors.
    pub(crate) fn drop_origin(&self, client: Option<(f64, f64)>) -> (f64, f64) {
        let vp = self.store.viewport();
        if let Some((cx, cy)) = client {
            return vp.vers_le_monde((cx, cy));
        }
        let (w, h) = self.window.as_ref().map_or((1440.0, 900.0), |window| {
            let size = window.inner_size();
            (f64::from(size.width), f64::from(size.height))
        });
        let header = f64::from(self.ui.header_height());
        vp.vers_le_monde((w / 2.0, (h + header) / 2.0))
    }

    /// Un lot de fichiers déposés sur le canevas.
    ///
    /// Le lot entier tient dans **une** entrée d'annulation : déposer huit fichiers puis se
    /// raviser est un seul geste, et le défaire demande un seul `Ctrl+Z`.
    pub fn drop_files(&mut self, paths: &[PathBuf]) {
        let origine = self.drop_origin(None);
        self.deposer(paths, Vec::new(), &[], origine, None);
    }

    /// **Tout ce qu'un dépôt apporte, posé en une fois** — des fichiers, des adresses, ou les
    /// deux (DEPOT-WEB-1).
    ///
    /// `(ox, oy)` est le point du **monde** où le lot se pose : l'appelant le tire du curseur
    /// ([`Self::drop_origin`]), ou de l'annonce d'un téléchargement, qui l'a figé au lâcher.
    /// `echec` dit pourquoi l'image n'est pas venue, quand ce lot est un repli (DEPOT-WEB-6).
    ///
    /// **Une seule fonction pour les deux natures**, et c'est ce que le cliquet des toasts a
    /// imposé : un dépôt est un geste, un geste rend **un** compte-rendu. Une seconde fonction
    /// avec son propre message aurait dit deux fois la même chose de deux façons.
    pub(crate) fn deposer(
        &mut self,
        paths: &[PathBuf],
        recus: Vec<Recu>,
        liens: &[String],
        origine: (f64, f64),
        echec: Option<&str>,
    ) {
        self.deposer_le_lot(Lot::de(paths, recus, liens), origine, echec);
    }

    /// **Pose ce lot en un geste**, rend compte, et rend les images posées — c'est par elles
    /// qu'une copie montrée d'abord se retrouve quand son original arrive.
    pub(crate) fn deposer_le_lot(
        &mut self,
        lot: Lot,
        origine: (f64, f64),
        echec: Option<&str>,
    ) -> Vec<String> {
        let attendus = lot.attendus();
        if attendus == 0 {
            // Rien à poser, mais une raison à dire : un partage sans image ni lien ne doit pas
            // être un geste sans effet (PARTAGE-1).
            if let Some(raison) = echec {
                self.dire_le_depot(raison.to_string());
            }
            return Vec::new();
        }
        let board = self.store.project.active_board_id.clone();
        let des_liens = !lot.liens.is_empty();
        self.poser_ce_qui_est_ecrit();
        let (apercu, page) = (lot.apercu, lot.origine.clone());
        self.store.begin_live_edit();
        self.depot.remarques.clear();
        self.depot.remarques.extend(lot.remarque.clone());
        let avant = self.depot.posees.len();
        let deja = self.store.ids_des_images(&board);
        let en_question = self.videos_en_question();
        let placed = self.poser_le_lot(&board, lot, origine);
        let posees = self.depot.posees.split_off(avant);
        self.retenir_l_adresse(&board, &posees, page.as_deref());
        // Lâché sur un storyboard, le lot le remplit, une image par case vide —
        // dans le même geste, qu'un seul `Ctrl+Z` défait.
        let neuves: Vec<String> = self
            .store
            .ids_des_images(&board)
            .into_iter()
            .filter(|id| !deja.contains(id))
            .collect();
        self.store.ajuster_dans_les_cases(&board, &neuves);
        match apercu {
            // L'original qui prendra sa place sera le même pas : un seul `Ctrl+Z`.
            Some(numero) => self.store.end_live_edit_etiquete(Etiquette::Depot(numero)),
            None => self.store.end_live_edit(),
        }

        // **Un** compte-rendu pour le lot, échecs compris. Déposer huit fichiers ne doit pas
        // produire huit messages : ce qui s'est passé se dit d'une phrase, et celui qui a
        // raté s'y compte au lieu de s'annoncer tout seul au milieu des autres.
        // Une vidéo n'est pas encore posée : sa question parle pour elle (VIDEO-2).
        let demandees = self.videos_en_question().saturating_sub(en_question);
        let rendu = compte_rendu(placed - demandees, attendus - placed);
        let rendu = avec_les_remarques(rendu, &std::mem::take(&mut self.depot.remarques));
        let message = avec_l_echec(rendu, echec, des_liens);
        match placed < attendus {
            true => self.dire_ce_qui_manque(message),
            false if message.is_empty() => {}
            false => self.dire_le_depot(message),
        }
        self.sonder();
        posees
    }

    /// **Pose un lot dans le geste déjà ouvert**, en cascade depuis `(ox, oy)`, et rend combien
    /// de nœuds sont posés. C'est à l'appelant d'ouvrir et de fermer le geste : le remplacement
    /// d'un lien par son image y retire aussi le lien (DEPOT-WEB-6).
    pub(crate) fn poser_le_lot(&mut self, board: &str, lot: Lot, (ox, oy): (f64, f64)) -> usize {
        let mut placed = 0usize;
        let deja = self.depot.posees.len();
        for path in &lot.fichiers {
            let offset = placed as f64 * CASCADE;
            if self.place_dropped(board, path, (ox + offset, oy + offset)) {
                placed += 1;
            }
        }
        for (rang, recu) in lot.recus.into_iter().enumerate() {
            let offset = placed as f64 * CASCADE;
            if self.place_recu(
                board,
                recu,
                (rang, lot.apercu.is_some()),
                (ox + offset, oy + offset),
            ) {
                placed += 1;
            }
        }
        for lien in &lot.liens {
            let offset = placed as f64 * CASCADE;
            self.place_link(board, lien, (ox + offset, oy + offset));
            placed += 1;
        }
        if let Some(texte) = lot.texte {
            // Sous l'image qui l'accompagne : par-dessus, on ne lirait ni l'une ni l'autre.
            let image = (self.depot.posees.last()).and_then(|id| self.store.image(board, id));
            let y = image
                .filter(|_| placed > 0)
                .map_or(oy, |i| i.y + i.height + CASCADE);
            self.poser_une_carte_au_large(board, texte, (ox, y));
            placed += 1;
        }
        if let Some(nom) = &lot.ensemble {
            let (posees, proportion) = (&self.depot.posees[deja..], self.proportion_de_l_ecran());
            if let Some(m) = self.store.rassembler(board, posees, nom, proportion) {
                // Elle a pris la place libre, peut-être hors de l'écran : la vue y va.
                self.store.clear_selection();
                self.store.select_annotation(m.clone(), false);
                self.voler_vers_le_noeud(&m);
            }
        }
        placed
    }

    /// **Une adresse déposée, posée en carte et cliquable** (DEPOT-WEB-1).
    ///
    /// Elle s'écrit en Markdown `[adresse](adresse)`, et non en texte nu : `links::url_at`
    /// ne suit que ce que la syntaxe désigne comme un lien, et une adresse écrite nue
    /// resterait du texte que `Ctrl`+clic ignore. Poser un lien qui ne s'ouvre pas serait un
    /// bouton qui ment, sous la forme d'une carte.
    pub(crate) fn place_link(&mut self, board: &str, adresse: &str, (x, y): (f64, f64)) -> String {
        self.poser_une_carte(board, moisson::lien_markdown(adresse), (x, y))
    }

    /// Pose ce texte en carte, et rend son nœud.
    pub(crate) fn poser_une_carte(&mut self, board: &str, texte: String, ou: (f64, f64)) -> String {
        let carte = self.carte_de_texte(texte, ou);
        let id = carte.id().to_string();
        self.store.add_annotation(board, carte);
        id
    }

    /// La même, quand personne n'a dit où : à la place libre la plus proche (PLACE-1), sans quoi deux phrases partagées
    /// à la suite se cachaient l'une l'autre.
    pub(crate) fn poser_une_carte_au_large(
        &mut self,
        board: &str,
        texte: String,
        (x, y): (f64, f64),
    ) -> String {
        let mut carte = self.carte_de_texte(texte, (x, y));
        let libre = carte
            .rect()
            .and_then(|r| (self.store.place_libre(board, r, Maison::OuIlTombe, &[])).ok());
        if let Some(p) = libre {
            carte.translate(p.x - x, p.y - y);
        }
        let id = carte.id().to_string();
        self.store.add_annotation(board, carte);
        id
    }

    fn carte_de_texte(&mut self, texte: String, (x, y): (f64, f64)) -> Annotation {
        let aid = self.store.generate_id("text");
        // La fabrique **mesure** la carte : une adresse longue se dessinerait sur trois lignes
        // et ne se cliquerait que sur une si on posait une hauteur en dur — ce que le collage
        // de texte a déjà payé une fois.
        super::tools::text_card(
            &self.renderer.typography,
            &self.renderer.math,
            aid,
            x,
            y,
            texte,
        )
    }

    /// Pose un fichier au point donné. Rend `false` si rien n'a pu l'être.
    fn place_dropped(&mut self, board: &str, path: &Path, (x, y): (f64, f64)) -> bool {
        let name = file_name_of(path);

        // 0. Un dossier : son miroir ; illisible, la tuile qui y mène.
        if path.is_dir() && self.poser_un_miroir(board, path, (x, y)) {
            return true;
        }
        // 1. Lisible : le noyau le dit, sans toucher au disque.
        if !path.is_dir() && file_kind::readable(&name).is_some() {
            return self.place_readable(board, path, &name, (x, y));
        }
        // 2. Image, ou vidéo (VIDEO-1) : on ne la devine pas par son extension, on tente son
        // en-tête — le décodeur, puis la signature d'une vidéo ; aucune liste n'en diverge.
        if !path.is_dir()
            && (self.place_image_file(board, path, (x, y)).is_ok()
                || self.poser_une_video(board, path, (x, y)))
        {
            return true;
        }
        if self.refuser_une_copie_recue(path, &name) {
            return false;
        }
        // 3. Le reste — un dossier qu'on ne lit pas compris : une tuile qui mène au fichier.
        self.place_launcher(board, path, &name, (x, y));
        true
    }

    /// **Ce qu'une page a livré, posé** (DEPOT-4). Une image n'a besoin d'aucun fichier : ses
    /// octets restent en mémoire, et se scellent dans le document avant le geste qui la pose.
    /// Le reste — un PDF, une archive, un texte — mérite un vrai fichier, qu'une tuile puisse
    /// montrer : il va dans les téléchargements, comme si le navigateur l'y avait mis, puis se
    /// route comme un fichier de l'explorateur. Plus rien dans le dossier temporaire, que
    /// Windows vide — et où une tuile aurait fini par ne plus mener nulle part.
    fn place_recu(
        &mut self,
        board: &str,
        recu: Recu,
        (rang, apercu): (usize, bool),
        ou: (f64, f64),
    ) -> bool {
        let page = recu.page.clone();
        let recu = match self.sceller_une_image(recu, rang) {
            Ok((cle, dimensions)) => {
                let taille = if apercu {
                    crate::interactions::clipboard::taille_d_un_apercu(dimensions)
                } else {
                    crate::interactions::clipboard::taille_posee(dimensions)
                };
                let id = self.poser_une_image_a(board, cle, dimensions, taille, ou);
                self.retenir_l_adresse(board, std::slice::from_ref(&id), page.as_deref());
                self.depot.posees.push(id);
                return true;
            }
            Err(recu) => recu,
        };
        let dossier =
            self.depot.telechargements.clone().unwrap_or_else(|| {
                crate::chemins::dossier_hors_lancement().join("telechargements")
            });
        match crate::plateforme::telechargements::poser_dans(&dossier, &recu) {
            Some(chemin) => self.place_dropped(board, &chemin, ou),
            None => false,
        }
    }

    /// **Confie au document les octets d'une image** venue d'une page, et rend la clé sous
    /// laquelle ils se scellent avec les dimensions de l'image — ou rend le reçu, si ce n'est
    /// pas une image que le décodeur sait lire.
    pub(crate) fn sceller_une_image(
        &mut self,
        recu: Recu,
        rang: usize,
    ) -> Result<(String, (f64, f64)), Recu> {
        let dimensions = image::ImageReader::new(std::io::Cursor::new(&recu.octets))
            .with_guessed_format()
            .ok()
            .and_then(|r| r.into_dimensions().ok());
        let Some((w, h)) = dimensions else {
            return Err(recu);
        };
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let cle = format!("depot:{nanos}-{rang}-{}", recu.nom);
        let octets = std::sync::Arc::new(recu.octets);
        self.disque
            .objets
            .poser(&cle, crate::persist::objets::Source::Memoire(octets));
        Ok((cle, (f64::from(w), f64::from(h))))
    }

    /// Le contenu d'un fichier lisible, posé en Markdown sur une carte.
    fn place_readable(&mut self, board: &str, path: &Path, name: &str, ou: (f64, f64)) -> bool {
        // Un échec ne parle pas ici : c'est le compte-rendu du lot qui le dira.
        let Some(card) = self.carte_lisible(path, name, ou) else {
            return false;
        };
        self.retenir_un_script_pose(&card, path);
        self.depot.posees.push(card.id().to_string());
        self.store.add_annotation(board, card);
        true
    }

    /// La carte de ce Markdown, lu de ce fichier : à la largeur d'un texte lisible, à sa hauteur.
    pub(crate) fn carte_de_markdown(
        &mut self,
        path: &Path,
        markdown: String,
        (x, y): (f64, f64),
    ) -> Annotation {
        let id = self.store.generate_id("txt");
        let height = crate::renderer::card::text_card_fit_height(
            &self.renderer.typography,
            &self.renderer.math,
            &markdown,
            READABLE_WIDTH,
        );
        let mut card = Annotation::text(id, x, y, markdown);
        if let Annotation::Text {
            width: w,
            height: h,
            font_size,
            source_file,
            ..
        } = &mut card
        {
            *w = Some(READABLE_WIDTH);
            *h = Some(height);
            *font_size = Some(READABLE_FONT);
            // Le chemin est gardé : la carte sait d'où elle vient, et le double-clic peut
            // y revenir même quand le contenu a été tronqué.
            *source_file = Some(path.to_string_lossy().into_owned());
        }
        card
    }

    /// Une tuile qui mène au fichier, teintée par son extension.
    fn place_launcher(&mut self, board: &str, path: &Path, name: &str, ou: (f64, f64)) {
        let tile = self.tuile(path, name, ou);
        self.store.add_annotation(board, tile);
        self.retenir_une_tuile_posee(&path.to_string_lossy());
    }

    /// **La tuile d'un fichier**, qui le révèle au double-clic — le dépôt et le miroir d'un dossier.
    pub(crate) fn tuile(&mut self, path: &Path, name: &str, (x, y): (f64, f64)) -> Annotation {
        let id = self.store.generate_id("src");
        let mut tile = Annotation::sticky(id, x, y, name);
        if let Annotation::Sticky {
            width,
            height,
            font_size,
            color,
            bg_color,
            source_file,
            ..
        } = &mut tile
        {
            *width = Some(LAUNCHER_SIZE.0);
            *height = Some(LAUNCHER_SIZE.1);
            *font_size = Some(LAUNCHER_FONT);
            *color = Some("#cccccc".to_string());
            *bg_color = Some(accent_of(&file_kind::extension(name)).to_string());
            *source_file = Some(path.to_string_lossy().into_owned());
        }
        tile
    }

    /// Ce qu'un double-clic ouvre sur un **lanceur** : son fichier, révélé dans l'explorateur.
    ///
    /// La règle est ici, dans le geste, et non dans les données : une carte de texte garde
    /// elle aussi le chemin dont elle vient — c'est vrai, et c'est utile — mais elle
    /// **s'édite** au double-clic, comme toute carte de texte. Seule une tuile, qui ne
    /// contient qu'un nom de fichier, a mieux à offrir que d'éditer ce nom.
    ///
    /// Rend `false` si le nœud n'est pas un lanceur. Un lanceur dont l'explorateur refuse
    /// de démarrer rend `true` quand même, et le dit : le geste a bien été pris.
    pub(crate) fn reveal_launcher_target(&mut self, id: &str) -> bool {
        let Some(path) = self.store.launcher_target(id).map(str::to_string) else {
            return false;
        };
        self.ouvrir_la_tuile(&path);
        true
    }

    pub(crate) fn montrer_dans_l_explorateur(&mut self, path: &str) {
        if !reveal(path) {
            self.ui
                .show_toast("Impossible d'ouvrir l'explorateur".to_string());
        }
    }
}

/// Montre un fichier dans l'explorateur du système, sélectionné mais **pas lancé**.
///
/// `explorer /select,"…"` sélectionne l'entrée dans son dossier ; la syntaxe sans espace
/// après la virgule est celle qu'attend l'Explorateur, et elle n'est pas négociable. Son
/// code de retour ne dit rien d'utile — il vaut 1 même quand la fenêtre s'ouvre —, donc on
/// ne juge que le démarrage du processus.
#[cfg(target_os = "windows")]
fn reveal(path: &str) -> bool {
    use std::os::windows::process::CommandExt;
    /// `CREATE_NO_WINDOW` : pas de console noire qui clignote derrière la fenêtre.
    const SANS_CONSOLE: u32 = 0x0800_0000;
    std::process::Command::new("explorer")
        .raw_arg(format!("/select,\"{path}\""))
        .creation_flags(SANS_CONSOLE)
        .spawn()
        .is_ok()
}

/// Montre un fichier dans le Finder, sélectionné mais **pas lancé**.
#[cfg(target_os = "macos")]
fn reveal(path: &str) -> bool {
    std::process::Command::new("open")
        .args(["-R", path])
        .spawn()
        .is_ok()
}

/// Ouvre le dossier qui contient le fichier — aucun gestionnaire de fichiers n'est commun à
/// tous les bureaux Linux, mais tous savent ouvrir un dossier.
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn reveal(path: &str) -> bool {
    // Un dossier, rien d'autre : `xdg-open` lancerait le fichier qu'on lui donnerait.
    let Some(parent) = Path::new(path).parent().filter(|p| p.is_dir()) else {
        return false;
    };
    std::process::Command::new("xdg-open")
        .arg(parent)
        .spawn()
        .is_ok()
}

#[cfg(test)]
mod tests;
