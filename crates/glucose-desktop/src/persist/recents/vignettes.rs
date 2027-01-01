//! **La vignette de chaque document** (RECENTS-3) : la miniature que l'explorateur de fichiers montre
//! déjà ([`crate::persist::miniature`]), rangée dans le dossier de Glucose — jamais à côté du
//! document —, et montrée à gauche de sa ligne dans la liste.
//!
//! # Quand elle se refait
//!
//! Glucose enregistre à chaque geste : la refaire à chaque enregistrement relirait le document sans
//! fin. Elle se refait donc
//!
//! * **quand on quitte son document** pour un autre, et quand Glucose passe derrière une autre
//!   application, au téléphone : elle sera prête quand la liste s'ouvrira ;
//! * **quand sa ligne se montre et que le document a changé depuis** : ce qui rattrape une fermeture
//!   de Glucose, une coupure, un document d'avant les vignettes. Le document ouvert change à chaque
//!   geste : il ne se rattrape que s'il n'en a aucune.
//!
//! # À côté de l'enregistrement, jamais dedans
//!
//! Le fil qui dessine ne fait qu'envoyer un chemin : aucun document ne se copie. Un seul fil relit le
//! fichier, le dessine et range l'image ; il fait tout dans l'ordre où on le lui a dit, un renommage
//! ne croise donc jamais une vignette en route. Rien de ce qui rate ici ne remonte : pas de vignette,
//! et la ligne se lit sans elle.
//!
//! **Sa date est celle du document qu'elle montre**, prise avant de le lire : elle dit seule si elle
//! est à jour, et un geste écrit pendant qu'on la dessinait la rend vieille.
//!
//! # Ce qu'elle dit, et à qui
//!
//! Elle ne se lit que de son utilisateur, ne part dans aucun envoi, et le journal ne la nomme pas. Un
//! rideau personnel ne s'y voit jamais, même regardé en dernier (`miniature`).

use super::{Document, Sorte};
use crate::persist::{atomic, miniature};
use crate::plateforme::{priorite, Reveil};
use crate::ui::question::tuiles::Image;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Instant, SystemTime};

/// **Le côté d'une vignette rangée**, en pixels : assez pour la ligne d'un téléphone très dense, et
/// quelques dizaines de kilo-octets.
const COTE: u32 = 256;

/// **Les vignettes**, vues du fil qui dessine. Sans [`Vignettes::brancher`] (une épreuve, un banc),
/// aucune ne se fait : seul le vrai lancement relit des documents.
#[derive(Default)]
pub struct Vignettes {
    dossier: PathBuf,
    fil: Option<Sender<Ordre>>,
    partage: Arc<Partage>,
}

/// Ce que le fil a prêt à montrer.
#[derive(Default)]
struct Partage {
    /// Réduites à la taille d'une ligne : une liste entière tient en quelques mégaoctets.
    pretes: Mutex<HashMap<PathBuf, Image>>,
    /// Combien de fois elles ont changé : la palette se repose quand il change.
    version: AtomicU64,
}

impl Partage {
    fn pretes(&self) -> MutexGuard<'_, HashMap<PathBuf, Image>> {
        self.pretes.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Ce qu'on demande au fil.
enum Ordre {
    /// On quitte ce document.
    Quitter(PathBuf),
    /// Ces lignes se montrent.
    Montrer(Vue),
    /// La liste ne porte plus que ces documents : les autres vignettes s'en vont.
    Ranger(HashSet<PathBuf>),
    Suivre(PathBuf, PathBuf),
    Oublier(PathBuf),
}

/// Les documents des lignes montrées, celui qui est ouvert, et le côté de leur case en pixels.
struct Vue {
    documents: Vec<PathBuf>,
    ouvert: Option<PathBuf>,
    cote: u32,
}

impl Vignettes {
    /// Où elles se rangent.
    pub(super) fn habiter(&mut self, dossier: PathBuf) {
        self.dossier = dossier;
    }

    /// **Lance le fil**, au vrai lancement ; `reveil` réveille la boucle quand une vignette est prête.
    pub fn brancher(&mut self, reveil: Reveil) {
        let (envoi, recus) = channel();
        let mut atelier = Atelier {
            dossier: self.dossier.clone(),
            partage: Arc::clone(&self.partage),
            reveil,
            cote: 0,
            essayes: HashMap::new(),
        };
        let lance = std::thread::Builder::new()
            .name("vignettes".into())
            .spawn(move || atelier.servir(&recus));
        self.fil = lance.is_ok().then_some(envoi);
    }

    /// Un fil absent ou tombé ne coûte que les vignettes.
    fn confier(&self, ordre: Ordre) {
        if let Some(fil) = &self.fil {
            let _ = fil.send(ordre);
        }
    }

    /// **On quitte ce document** ; un travail sans nom n'en a pas.
    pub fn quitter(&self, document: Option<&Path>) {
        if let Some(document) = document {
            self.confier(Ordre::Quitter(document.to_path_buf()));
        }
    }

    /// **Ces lignes se montrent**, dans des cases de ce côté : leurs vignettes se lisent, et celles
    /// qui ont vieilli se refont.
    pub fn montrer(&self, documents: Vec<PathBuf>, ouvert: Option<PathBuf>, cote: u32) {
        self.confier(Ordre::Montrer(Vue {
            documents,
            ouvert,
            cote,
        }));
    }

    /// **La liste ne porte plus que ces documents** : les vignettes des autres s'effacent, elles ne
    /// grossissent donc pas sans fin. Un introuvable perd la sienne : supprimé hors de Glucose, ou sur
    /// un disque qu'on a fermé, son image ne lui survit pas. Revenu, elle se refait.
    pub fn ranger(&self, documents: &[Document]) {
        let gardes = (documents.iter())
            .filter(|d| d.sorte == Sorte::Recent)
            .map(|d| d.chemin.clone())
            .collect();
        self.confier(Ordre::Ranger(gardes));
    }

    pub(super) fn suivre(&self, avant: &Path, apres: &Path) {
        self.confier(Ordre::Suivre(avant.to_path_buf(), apres.to_path_buf()));
    }

    pub(super) fn oublier(&self, document: &Path) {
        self.confier(Ordre::Oublier(document.to_path_buf()));
    }

    /// La vignette de ce document, si elle est prête.
    pub fn de(&self, document: &Path) -> Option<Image> {
        self.partage.pretes().get(document).cloned()
    }

    /// Combien de fois elles ont changé.
    pub fn version(&self) -> u64 {
        self.partage.version.load(Ordering::Acquire)
    }

    /// Les épreuves seules : celles de ce dossier, leur fil lancé.
    #[cfg(test)]
    pub(crate) fn dans(dossier: PathBuf) -> Self {
        let mut v = Self {
            dossier,
            ..Self::default()
        };
        v.brancher(Arc::new(|| {}));
        v
    }

    /// Les épreuves seules : ce document a-t-il une image rangée ?
    #[cfg(test)]
    pub(crate) fn a_une_image(&self, document: &Path) -> bool {
        self.dossier.join(nom(document)).is_file()
    }

    /// **Les épreuves seules : attend que tout ce qu'on a demandé soit fait**, et arrête le fil.
    #[cfg(test)]
    pub(crate) fn finir(&mut self) {
        self.fil = None;
        let debut = Instant::now();
        while Arc::strong_count(&self.partage) > 1 {
            assert!(debut.elapsed().as_secs() < 120, "le fil ne finit pas");
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
}

/// **Le fil des vignettes**, et ce qu'il est seul à tenir.
struct Atelier {
    dossier: PathBuf,
    partage: Arc<Partage>,
    reveil: Reveil,
    /// Le côté des cases ; zéro tant qu'aucune liste ne s'est ouverte.
    cote: u32,
    /// L'état où chaque document a déjà été dessiné : celui qui n'a pas d'image — vide, chiffré,
    /// abîmé — ne se relit pas à chaque lettre qu'on tape.
    essayes: HashMap<PathBuf, SystemTime>,
}

impl Atelier {
    /// **Ce qu'on demande passe devant ce qui reste à refaire** : une ligne qui se montre n'attend pas
    /// les vignettes de celles d'avant.
    fn servir(&mut self, recus: &Receiver<Ordre>) {
        priorite::ceder_au_fil_qui_dessine();
        let mut a_refaire: VecDeque<PathBuf> = VecDeque::new();
        loop {
            let ordre = if a_refaire.is_empty() {
                let Ok(ordre) = recus.recv() else {
                    return;
                };
                Some(ordre)
            } else {
                recus.try_recv().ok()
            };
            match ordre {
                Some(Ordre::Quitter(document)) => {
                    if !self.a_jour(&document) {
                        a_refaire.retain(|d| *d != document);
                        a_refaire.push_front(document);
                    }
                }
                Some(Ordre::Montrer(vue)) => a_refaire = self.montrer(vue),
                Some(Ordre::Ranger(gardes)) => self.ranger(&gardes),
                Some(Ordre::Suivre(avant, apres)) => self.suivre(&avant, &apres),
                Some(Ordre::Oublier(document)) => self.oublier(&document),
                None => {
                    if let Some(document) = a_refaire.pop_front() {
                        self.refaire(&document);
                    }
                }
            }
        }
    }

    fn fichier(&self, document: &Path) -> PathBuf {
        self.dossier.join(nom(document))
    }

    /// Du neuf à montrer.
    fn dire(&self) {
        self.partage.version.fetch_add(1, Ordering::AcqRel);
        (self.reveil)();
    }

    /// **La vignette dit-elle encore ce document ?** Un document parti n'a rien à refaire.
    fn a_jour(&self, document: &Path) -> bool {
        let Some(date) = date_de(document) else {
            return true;
        };
        self.essayes.get(document) == Some(&date)
            || date_de(&self.fichier(document)).is_some_and(|v| en_ms(v) == en_ms(date))
    }

    /// **Relit, dessine, range.** Un document qui n'a plus d'image perd celle d'avant : elle montrerait
    /// ce qu'on a retiré.
    fn refaire(&mut self, document: &Path) {
        // Il a fait tomber Glucose en s'ouvrant : le dessiner ici le referait (🐞 590).
        let glucose = self.dossier.parent();
        if glucose.is_some_and(|g| crate::persist::reprise::tombe::attend(g, document)) {
            return;
        }
        // Lue avant le document : ce qui s'y écrit pendant le dessin rend la vignette vieille.
        let Some(date) = date_de(document) else {
            return;
        };
        self.essayes.insert(document.to_path_buf(), date);
        let fichier = self.fichier(document);
        let limite = Instant::now() + miniature::PHOTOS;
        match miniature::dessiner(document, COTE, limite) {
            Some(png) => {
                if self.ecrire(&fichier, &png, date).is_err() {
                    return;
                }
            }
            None => {
                let _ = std::fs::remove_file(&fichier);
            }
        }
        self.partage.pretes().remove(document);
        self.lire(document);
        self.dire();
        crate::plateforme::tas::rendre();
    }

    /// D'un bloc, lisible de son seul utilisateur, puis datée du document.
    fn ecrire(&self, fichier: &Path, png: &[u8], date: SystemTime) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.dossier)?;
        atomic::poser_un_secret_d_un_bloc(fichier, png)?;
        let ouvert = std::fs::File::options().write(true).open(fichier)?;
        ouvert.set_modified(date)
    }

    /// Lit la vignette rangée, réduite à sa case ; rend vrai s'il y a de quoi montrer.
    fn lire(&self, document: &Path) -> bool {
        if self.cote == 0 {
            return false;
        }
        let fichier = self.fichier(document);
        let Ok(png) = std::fs::read(&fichier) else {
            return false;
        };
        let Some(image) = reduire(&png, self.cote) else {
            // Abîmée, sa date la dirait à jour pour toujours : elle part, et se refera.
            let _ = std::fs::remove_file(&fichier);
            return false;
        };
        self.partage.pretes().insert(document.to_path_buf(), image);
        true
    }

    /// Lit ce qui est rangé — tout paraît d'un coup —, et rend ce qui reste à refaire.
    fn montrer(&mut self, vue: Vue) -> VecDeque<PathBuf> {
        if self.cote != vue.cote {
            self.cote = vue.cote;
            self.partage.pretes().clear();
        }
        let mut neuf = false;
        for document in &vue.documents {
            let prete = self.partage.pretes().contains_key(document);
            neuf |= !prete && self.lire(document);
        }
        if neuf {
            self.dire();
        }
        let ouvert = vue.ouvert;
        (vue.documents.into_iter())
            .filter(|d| !(ouvert.as_ref() == Some(d) && self.fichier(d).exists()))
            .filter(|d| !self.a_jour(d))
            .collect()
    }

    fn ranger(&mut self, gardes: &HashSet<PathBuf>) {
        self.essayes.retain(|d, _| gardes.contains(d));
        self.partage.pretes().retain(|d, _| gardes.contains(d));
        let noms: HashSet<String> = gardes.iter().map(|d| nom(d)).collect();
        let Ok(entrees) = std::fs::read_dir(&self.dossier) else {
            return;
        };
        for entree in entrees.flatten() {
            if !noms.contains(&*entree.file_name().to_string_lossy()) {
                let _ = std::fs::remove_file(entree.path());
            }
        }
    }

    fn suivre(&mut self, avant: &Path, apres: &Path) {
        let ancienne = self.fichier(avant);
        if ancienne.exists() {
            let _ = atomic::remplacer_par_le_voisin(&ancienne, &self.fichier(apres));
        }
        self.essayes.remove(avant);
        let image = self.partage.pretes().remove(avant);
        if let Some(image) = image {
            self.partage.pretes().insert(apres.to_path_buf(), image);
        }
    }

    fn oublier(&mut self, document: &Path) {
        let _ = std::fs::remove_file(self.fichier(document));
        self.essayes.remove(document);
        self.partage.pretes().remove(document);
    }
}

/// Le nom de sa vignette : une empreinte de son chemin, qui ne dit rien du document.
fn nom(document: &Path) -> String {
    crate::chemins::nom_d_une_vignette(&document.to_string_lossy())
}

/// Quand ce fichier a été écrit ; `None` s'il n'est pas là.
fn date_de(fichier: &Path) -> Option<SystemTime> {
    std::fs::metadata(fichier).ok()?.modified().ok()
}

/// En millisecondes : deux systèmes de fichiers ne notent pas les dates avec la même finesse.
fn en_ms(date: SystemTime) -> u128 {
    date.duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis())
}

/// **La vignette à la taille de sa case**, chaque pixel la moyenne de ceux qu'il couvre ; jamais
/// grossie.
fn reduire(png: &[u8], cote: u32) -> Option<Image> {
    let entiere = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .ok()?
        .to_rgba8();
    let (l, h) = entiere.dimensions();
    let part = (f64::from(cote) / f64::from(l.max(h).max(1))).min(1.0);
    let reduit = |c: u32| ((f64::from(c) * part).round() as u32).max(1);
    let petite = image::imageops::thumbnail(&entiere, reduit(l), reduit(h));
    let taille = tiny_skia::IntSize::from_wh(petite.width(), petite.height())?;
    // Le PNG est opaque : ses pixels sont déjà prémultipliés.
    let pixels = tiny_skia::Pixmap::from_vec(petite.into_raw(), taille)?;
    Some(Image::nouvelle(pixels))
}

#[cfg(test)]
mod tests;
