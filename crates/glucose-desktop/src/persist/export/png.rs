//! **L'export en image** (EXPORT-PNG-1, fiche 62).
//!
//! # Ce qu'on exporte : la sélection, sinon le tableau
//!
//! La règle d'Ordonner : une sélection vide veut dire tout le tableau. Choisir trois images et
//! exporter donne **ces trois images, dans leur disposition** — idée du 09/10 (fiche 59) ;
//! ce qui n'est pas choisi n'y est pas, même posé entre elles. Glucose Tauri n'exportait que le
//! tableau entier.
//!
//! # À quelle taille
//!
//! **À 100 %** : une unité du canevas, un pixel — la composition telle qu'on la voit au zoom
//! 100 %, comme PureRef, où 100 % est la taille réelle des images. **Ou aux originaux**, au
//! choix, quand une photo y est montrée plus petite que ses pixels ([`taille`], fiche 207). Une image se pose à sa taille
//! réelle jusqu'à six cents unités (`taille_posee`) : jusque-là, elle sort pixel pour pixel.
//! Glucose Tauri rendait deux fois plus grand, plafonné à 8 000 pixels de côté et à 40 millions
//! de pixels — trois nombres réglés à l'œil. Ici, aucun plafond : la taille est celle du
//! contenu, et la mémoire ne la borne pas (plus bas).
//!
//! La marge autour du contenu n'est pas choisie non plus (Tauri : 120) : c'est **ce que le
//! contenu peint au-delà de ses boîtes**. Une photo ne déborde pas de la sienne : des photos
//! seules sortent bord à bord. Une annotation peut déborder — la lueur d'une carte, la courbe
//! ou la pointe d'une flèche — et la portée de la lueur au repos, au-delà de laquelle plus aucun
//! pixel ne change, borne ce débord.
//!
//! # Par bandes, au fil de l'eau, sur un fil à soi
//!
//! L'image se dessine par **bandes de la surface d'un écran** — le travail pour lequel le
//! moteur de rendu est fait —, et chaque bande s'écrit dans le fichier dès qu'elle est faite
//! (`png`, decisions/12) : la mémoire tient une bande, quelle que soit l'image. Le tout sur un
//! fil à lui, avec son propre moteur : l'écran garde sa cadence pendant l'export, et rien de ce
//! que l'export décode ne chasse ce que l'écran tient. Le fil réveille la boucle à chaque bande,
//! qui dit où il en est ; le fichier ne prend sa place qu'entier (SAVE-1).
//!
//! # Ce qu'il ne porte pas
//!
//! Ni la grille de points, ni le cadre de la sélection, ni les poignées : du contenu, seulement.

use crate::app::GlucoseApp;
use crate::persist::atomic;
use crate::plateforme::Reveil;
use crate::renderer::atelier::Partage;
use crate::renderer::Renderer;
use crate::theme::Theme;
use crate::ui::UiState;
use glucose_core::geometry::Rect;
use glucose_core::store::Store;
use glucose_core::types::Viewport;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc};

/// **À 100 %** : une unité du canevas, un pixel.
pub const ECHELLE: f64 = 1.0;

/// Ce qu'un export dessine : un document réduit à ce qu'on exporte, la vue qui place son contenu
/// dans l'image, et la taille de l'image.
pub struct Scene {
    pub(in crate::persist) store: Store,
    pub(in crate::persist) vue: Viewport,
    pub largeur: u32,
    pub hauteur: u32,
    /// Ce qu'elle cadre, en unités du canevas : la même région à toute échelle (fiche 207).
    region: Rect,
}

/// **Ce qu'on exporte** : la sélection si elle existe, sinon tout le tableau, **à 100 %** ;
/// `None` pour un tableau vide.
///
/// Le cadre est celui de **la copie qu'on dessine**, ses textes à la hauteur qu'ils y montrent
/// (🐞 204, fiche 444) : cadrée par le document, l'image d'un texte que son mur ne plafonnait plus
/// le coupait.
pub fn preparer(app: &GlucoseApp) -> Option<Scene> {
    let store = &app.store;
    let tableau = &store.project.active_board_id;
    let choisi = app.exporte_la_selection();
    let copie = (app.renderer).telle_que_montree(store.copie_a_exporter(choisi));
    let region = copie.content_bounds(tableau)?;
    Some(Scene::cadrer(copie, region, ECHELLE))
}

/// **Ce tableau, ou cette membrane, réduit pour tenir dans un carré** ; `None` s'il est vide ou n'existe pas.
pub fn vue_reduite(
    app: &GlucoseApp,
    (tableau, dans): (&str, Option<&str>),
    cote: impl FnOnce((u32, u32)) -> u32,
) -> Option<Scene> {
    let copie = app.store.copie_a_montrer(tableau, dans)?;
    let copie = app.renderer.telle_que_montree(copie);
    let entiere = cotes(&copie, copie.content_bounds(tableau)?, ECHELLE);
    Scene::reduite(copie, cote(entiere))
}

impl Scene {
    /// La scène de ce document, qui cadre cette région à cette échelle.
    fn cadrer(store: Store, region: Rect, echelle: f64) -> Self {
        let (largeur, hauteur) = cotes(&store, region, echelle);
        let marge = marge(&store, echelle);
        Scene {
            store,
            vue: Viewport {
                scale: echelle,
                x: marge - region.left * echelle,
                y: marge - region.top * echelle,
            },
            largeur,
            hauteur,
            region,
        }
    }

    /// **La scène de ce document, réduite pour tenir dans un carré** (MINIATURE-1), jamais grossie ;
    /// `None` si son tableau est vide. La marge se retire d'abord : elle rétrécit avec l'échelle,
    /// celle qu'on trouve laisse donc la place de la sienne.
    pub(in crate::persist) fn reduite(copie: Store, cote: u32) -> Option<Self> {
        let region = copie.content_bounds(copie.active_board_id())?;
        let (long, cote) = (region.width.max(region.height).max(1.0), f64::from(cote));
        let marge = marge(&copie, (cote / long).min(ECHELLE)).min(cote / 4.0);
        let echelle = ((cote - 2.0 * marge) / long).min(ECHELLE);
        let mut scene = Self::cadrer(copie, region, echelle);
        scene.largeur = scene.largeur.min(cote as u32);
        scene.hauteur = scene.hauteur.min(cote as u32);
        Some(scene)
    }

    /// Ce que cadre son image, marges comprises, en unités du canevas ; et combien de pixels vaut l'une d'elles.
    pub fn cadre(&self) -> (Rect, f64) {
        let (e, (l, h)) = (self.vue.scale, (self.largeur, self.hauteur));
        let cadre = Rect::new(
            -self.vue.x / e,
            -self.vue.y / e,
            f64::from(l) / e,
            f64::from(h) / e,
        );
        (cadre, e)
    }

    /// **Son image, d'un bloc**, pour ce qui tient dans un écran.
    pub fn en_png(self, peintre: Peintre) -> std::io::Result<Vec<u8>> {
        let vue = (self.vue, self.largeur, self.hauteur);
        let (mut moteur, mut png) = (moteur(peintre), Vec::new());
        rendre_en_png(
            &mut moteur,
            &self.store,
            vue,
            self.hauteur,
            &mut png,
            &mut |_| Ok(()),
        )?;
        Ok(png)
    }

    /// **La même scène à une autre échelle** : la même région, plus ou moins de pixels.
    pub fn a_l_echelle(self, echelle: f64) -> Self {
        Self::cadrer(self.store, self.region, echelle)
    }

    /// La taille de son image à cette échelle, sans la dessiner.
    pub fn taille_a(&self, echelle: f64) -> (u32, u32) {
        cotes(&self.store, self.region, echelle)
    }
}

/// La marge autour du contenu : ce qu'une annotation peint au-delà de sa boîte, à cette échelle.
fn marge(store: &Store, echelle: f64) -> f64 {
    if store.a_des_annotations() {
        crate::renderer::export::debord(echelle)
    } else {
        0.0
    }
}

/// Les côtés de l'image de cette région, marges comprises.
fn cotes(store: &Store, region: Rect, echelle: f64) -> (u32, u32) {
    let marge = marge(store, echelle);
    let cote = |l: f64| (l * echelle + 2.0 * marge).ceil().max(1.0) as u32;
    (cote(region.width), cote(region.height))
}

/// Ce que le moteur de l'export emprunte à l'application : le thème de quelqu'un, et de quoi lire les
/// images comme l'écran. **Lui seul se compose** ([`GlucoseApp::peintre_de_l_export`]) : aucun essai ne peut donc
/// sortir par une image (fiche 731).
pub struct Peintre {
    theme: Theme,
    atelier: Partage,
}

impl Peintre {
    /// Les couleurs du papier, pour ce qui s'imprime.
    pub(super) fn sur_papier(self) -> Self {
        Self {
            theme: Theme::papier(),
            ..self
        }
    }
}

/// Ce que le fil de l'export dit à la boucle.
pub enum Nouvelle {
    /// Tant de rangées sont écrites.
    Rangees(u32),
    /// Fini : le poids du fichier, ou ce qui l'a empêché.
    Fini(Result<u64, String>),
}

/// **Un export en cours** : son fichier, combien de rangées il écrira en tout, ce qu'il dira
/// de lui à la fin — « 1192 × 843 pixels », « 5 planches » —, et ce que son fil dit.
pub struct EnCours {
    recu: mpsc::Receiver<Nouvelle>,
    pub chemin: PathBuf,
    total: u32,
    resume: String,
    /// Ce qui sortira moins net, faute de mémoire : dit pendant, et à la fin.
    reserve: Option<String>,
    /// Les rangées écrites, à la dernière nouvelle relevée.
    ecrites: u32,
}

impl EnCours {
    pub fn new(
        recu: mpsc::Receiver<Nouvelle>,
        chemin: PathBuf,
        (total, resume): (u32, String),
    ) -> Self {
        Self {
            recu,
            chemin,
            total,
            resume,
            reserve: None,
            ecrites: 0,
        }
    }

    /// Le même, avec ce qu'il n'écrira pas à sa pleine taille.
    pub fn avec_reserve(self, reserve: Option<String>) -> Self {
        Self { reserve, ..self }
    }

    /// Le nom de son fichier : « tableau.png ».
    pub fn nom(&self) -> String {
        self.chemin
            .file_name()
            .map_or_else(|| "l'image".into(), |n| n.to_string_lossy().into_owned())
    }

    fn la_reserve(&self) -> String {
        (self.reserve.as_ref()).map_or_else(String::new, |r| format!(". {r}"))
    }

    /// Où il en est : « 42 % ».
    pub fn avancee(&self) -> String {
        pourcent(self.ecrites, self.total)
    }

    /// Les nouvelles arrivées depuis la dernière fois, sans attendre.
    pub fn nouvelles(&self) -> Vec<Nouvelle> {
        self.recu.try_iter().collect()
    }
}

/// « 42 % » : tant de rangées sur tant.
fn pourcent(ecrites: u32, total: u32) -> String {
    format!("{} %", u64::from(ecrites) * 100 / u64::from(total.max(1)))
}

/// **Ce qu'un travail d'export dit de son avancée** : tant de rangées écrites. Une erreur en
/// retour l'arrête — personne n'attend plus son image (fiche 208).
pub type Avancee<'a> = &'a mut dyn FnMut(u32) -> std::io::Result<()>;

/// **Un travail d'export sur un fil à lui** — une image, ou des planches (fiche 68) : il dit
/// les rangées écrites, puis sa fin, et réveille la boucle à chaque nouvelle.
///
/// **Le canal est le signal d'arrêt** (fiche 208) : l'export abandonné, son [`EnCours`] lâche le
/// récepteur, et la nouvelle suivante ne trouve plus personne — l'avancée rend une erreur, le
/// travail s'arrête à la fin de sa bande, et l'écriture atomique ne laisse rien de commencé.
/// Aucun drapeau à partager, aucun délai.
pub fn lancer_le_travail(
    reveil: Option<Reveil>,
    travail: impl FnOnce(Avancee<'_>) -> std::io::Result<u64> + Send + 'static,
) -> mpsc::Receiver<Nouvelle> {
    let (envoi, recu) = mpsc::channel();
    let dire = move |nouvelle| {
        let ecoute = envoi.send(nouvelle).is_ok();
        if let (true, Some(r)) = (ecoute, &reveil) {
            r();
        }
        ecoute
    };
    let fil = std::thread::Builder::new()
        .name("glucose-export".into())
        .spawn(move || {
            let mut rangees = |n| match dire(Nouvelle::Rangees(n)) {
                true => Ok(()),
                false => Err(std::io::Error::new(
                    std::io::ErrorKind::Interrupted,
                    "l'export est arrêté",
                )),
            };
            let fin = travail(&mut rangees);
            dire(Nouvelle::Fini(fin.map_err(|e| e.to_string())));
        });
    // Un fil que le système refuse dit son échec par le même chemin qu'un export qui échoue.
    match fil {
        Ok(_) => recu,
        Err(e) => {
            let (envoi, recu) = mpsc::channel();
            let _ = envoi.send(Nouvelle::Fini(Err(e.to_string())));
            recu
        }
    }
}

/// **Le moteur d'un export** : le sien, avec ce thème et l'atelier de l'écran, prêté.
pub fn moteur(peintre: Peintre) -> Renderer {
    let mut moteur = Renderer::new();
    moteur.theme = peintre.theme;
    moteur.magasin.atelier.partager_avec(peintre.atelier);
    moteur
}

/// Dessine la scène bande après bande et l'écrit au fil de l'eau ; rend le poids du fichier.
fn ecrire(
    scene: Scene,
    peintre: Peintre,
    chemin: &Path,
    surface: u64,
    rangees: Avancee<'_>,
) -> std::io::Result<u64> {
    let Scene {
        store,
        vue,
        largeur,
        hauteur,
        ..
    } = scene;
    let mut moteur = moteur(peintre);
    let bande = (surface / u64::from(largeur)).clamp(1, u64::from(hauteur)) as u32;
    atomic::ecrire_en_flux(chemin, |sortie| {
        rendre_en_png(
            &mut moteur,
            &store,
            (vue, largeur, hauteur),
            bande,
            sortie,
            rangees,
        )
    })?;
    Ok(std::fs::metadata(chemin)?.len())
}

/// **Rend cette vue en PNG, bande après bande, dans `sortie`** — un fichier, ou la mémoire d'une
/// planche (fiche 68) : rouge, vert, bleu sur huit bits, la forme qu'un PDF pose telle quelle.
/// `rangees` dit combien de rangées sont écrites.
pub fn rendre_en_png(
    moteur: &mut Renderer,
    store: &Store,
    (vue, largeur, hauteur): (Viewport, u32, u32),
    bande: u32,
    sortie: impl Write,
    rangees: Avancee<'_>,
) -> std::io::Result<()> {
    let mut ui = UiState::new();
    let mut encodeur = png::Encoder::new(sortie, largeur, hauteur);
    encodeur.set_color(png::ColorType::Rgb);
    encodeur.set_depth(png::BitDepth::Eight);
    let mut ecrivain = encodeur.write_header().map_err(std::io::Error::other)?;
    let mut flux = ecrivain.stream_writer().map_err(std::io::Error::other)?;
    let mut y = 0;
    while y < hauteur {
        let h = bande.min(hauteur - y);
        let mut pixmap = tiny_skia::Pixmap::new(largeur, h)
            .ok_or_else(|| std::io::Error::other("une bande trop grande pour la mémoire"))?;
        let ici = Viewport {
            y: vue.y - f64::from(y),
            ..vue
        };
        moteur.rendre_pour_l_export(&mut pixmap.as_mut(), store, &mut ui, ici);
        flux.write_all(&en_rvb(&pixmap))?;
        y += h;
        rangees(y)?;
    }
    flux.finish().map_err(std::io::Error::other)
}

/// Les pixels prémultipliés d'une bande, en rouge, vert, bleu : le fond est opaque, donc
/// l'image aussi.
fn en_rvb(pixmap: &tiny_skia::Pixmap) -> Vec<u8> {
    pixmap
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue()]
        })
        .collect()
}

impl GlucoseApp {
    /// **Exporte en image** la sélection, ou le tableau, à `chemin` : à 100 % — ou, si une
    /// photo y est montrée plus petite que ses pixels, à la taille qu'on choisit ([`taille`]).
    pub fn exporter_en_image(&mut self, chemin: PathBuf) {
        let Some(scene) = self.scene_a_exporter() else {
            return;
        };
        match taille::aux_originaux(&scene) {
            Some(originaux) => self.demander_la_taille(chemin, &scene, originaux),
            None => self.lancer_l_image(scene, chemin),
        }
    }

    /// **Ce qu'on exporte en image, à 100 %** — ou rien, et pourquoi : un export déjà en cours, ou
    /// un tableau vide.
    pub(crate) fn scene_a_exporter(&mut self) -> Option<Scene> {
        if self.un_export_attend() {
            return None;
        }
        let scene = preparer(self);
        if scene.is_none() {
            self.ui.show_toast("Rien à exporter : ce tableau est vide");
        }
        scene
    }

    /// **Dessine cette scène** dans `chemin`, sur un fil à soi ; la boucle relève où il en est
    /// ([`Self::suivre_l_export`]).
    pub(crate) fn lancer_l_image(&mut self, scene: Scene, chemin: PathBuf) {
        let resume = format!("{} × {} pixels", scene.largeur, scene.hauteur);
        let total = scene.hauteur;
        let reserve = self.photos_moins_nettes(&scene.store, scene.vue.scale);
        let (peintre, surface) = (self.peintre_de_l_export(), self.surface_d_une_bande());
        let ici = chemin.clone();
        let travail = move |rangees: Avancee<'_>| ecrire(scene, peintre, &ici, surface, rangees);
        let recu = lancer_le_travail(self.reveil_de_l_export(), travail);
        let en_cours = EnCours::new(recu, chemin, (total, resume));
        self.attentes.export = Some(en_cours.avec_reserve(reserve));
        self.dire_l_avancee(0, total);
    }

    /// Ce que le moteur d'un export emprunte à celui de l'écran.
    pub(crate) fn peintre_de_l_export(&self) -> Peintre {
        Peintre {
            theme: self.theme_qui_sort(),
            atelier: self.renderer.magasin.atelier.a_partager(),
        }
    }

    /// **Une bande d'export a la surface de la fenêtre** : le travail pour lequel le moteur est
    /// fait.
    pub(crate) fn surface_d_une_bande(&self) -> u64 {
        let (l, h) = self.taille_de_la_fenetre();
        (f64::from(l) * f64::from(h)).max(1.0) as u64
    }

    /// De quoi réveiller la boucle depuis le fil de l'export.
    pub(crate) fn reveil_de_l_export(&self) -> Option<Reveil> {
        self.lancement.reveil.clone().map(|proxy| -> Reveil {
            Arc::new(move || {
                let _ = proxy.send_event(());
            })
        })
    }

    /// Un export en image est-il en cours ?
    pub fn exporte_encore(&self) -> bool {
        self.attentes.export.is_some()
    }

    /// **Ce que dit le fil de l'export** — relevé à chaque réveil de la boucle : où il en est,
    /// puis ce qu'il a écrit, ou ce qui l'en a empêché.
    pub fn suivre_l_export(&mut self) {
        let Some(export) = self.attentes.export.as_ref() else {
            return;
        };
        let (nouvelles, total) = (export.nouvelles(), export.total);
        let (resume, nom, reserve) = (export.resume.clone(), export.nom(), export.la_reserve());
        let mut faites = None;
        for nouvelle in nouvelles {
            match nouvelle {
                Nouvelle::Rangees(n) => faites = Some(n),
                Nouvelle::Fini(fin) => {
                    let chemin = self.attentes.export.take().map(|e| e.chemin);
                    if let (Ok(_), Some(chemin)) = (&fin, &chemin) {
                        self.offrir_si_partage(chemin);
                    }
                    self.ui.show_toast(match fin {
                        Ok(octets) => format!(
                            "{nom} exporté — {resume}, {}{reserve}",
                            crate::persist::human_size(octets as usize)
                        ),
                        Err(e) => format!("L'export n'a pas pu s'écrire : {e}"),
                    });
                    return;
                }
            }
        }
        if let Some(n) = faites {
            if let Some(export) = self.attentes.export.as_mut() {
                export.ecrites = n;
            }
            self.dire_l_avancee(n, total);
        }
    }

    /// Où en est l'export : la part des rangées écrites — au départ, zéro.
    pub(crate) fn dire_l_avancee(&mut self, ecrites: u32, total: u32) {
        let reserve = (self.attentes.export.as_ref()).map_or_else(String::new, EnCours::la_reserve);
        self.ui
            .show_toast(format!("Export : {}{reserve}", pourcent(ecrites, total)));
    }
}

pub mod arreter;
mod moins_nettes;
pub mod taille;

#[cfg(test)]
mod tests;
