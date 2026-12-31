//! **Les objets du document** : où sont les octets de chaque image.
//!
//! # Pourquoi un registre, et pas un nouveau nom d'image
//!
//! Tout le rendu — l'atelier qui décode, le magasin des pyramides, les textures de la carte,
//! les aperçus sur le disque — connaît une image par une **clé** : son `src`. Changer cette clé
//! au moment où l'image entre dans le document obligerait à renommer une entrée dans chacun
//! de ces caches, à l'instant précis où ils la tiennent. Ici, la clé ne change jamais ; c'est
//! **sa source** qui change :
//!
//! * d'abord le fichier d'où elle vient, pour qu'elle s'affiche tout de suite ;
//! * puis, dès que le fil d'écriture l'a **scellée** — lue, hachée, ajoutée au document si ses
//!   octets n'y étaient pas —, la tranche du `.glucose` qui porte ses octets.
//!
//! Une image scellée ne dépend plus d'aucun fichier extérieur : le dossier temporaire de
//! Windows peut faire son ménage (fiche 33 § 5.1).
//!
//! # L'intégrité se vérifie à la lecture
//!
//! Ouvrir un document ne hache pas ses images (fiche 32, 180 Mo). Chaque tranche annonce
//! l'empreinte de ses octets ; [`Objets::lire`] la vérifie au moment où l'atelier en a besoin.
//! Une tranche abîmée rend `None` — l'image se dessine comme introuvable, jamais avec les
//! octets d'une autre.

mod noms;
pub(super) mod tranches;

use crate::plateforme::disque_d_ici::est_sans_fin;
use glucose_core::hash::sha256;
use glucose_core::types::NomsDesPhotos;
pub use noms::nom_du_fichier;
use noms::sans_nom;
use std::collections::{HashMap, HashSet};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, OnceLock, RwLock};

/// D'où lire les octets d'une image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// Un fichier que la main d'ici a posé : l'image n'est pas encore scellée dans le document.
    Fichier(PathBuf),
    /// **Un fichier d'ici qui reste dehors** : une photo d'un dossier du disque, une vidéo gardée à
    /// côté. Il se montre ; il ne se scelle ni ne part que si la main d'ici le fait entrer
    /// ([`Objets::sortir`]).
    Dehors(PathBuf),
    /// Des octets que le document portait lui-même hors d'un fichier — une image en base64
    /// d'un vieux document Tauri —, le temps que le scribe les scelle.
    Memoire(Arc<Vec<u8>>),
    /// Une tranche du document, et l'empreinte que ses octets doivent avoir.
    Tranche {
        empreinte: [u8; 32],
        offset: u64,
        longueur: u64,
    },
    /// Une tranche d'**un autre** document : une image qu'un import vient d'apporter
    /// (BOARDS-2), le temps que le scribe la copie dans celui-ci.
    Ailleurs {
        fichier: PathBuf,
        empreinte: [u8; 32],
        offset: u64,
        longueur: u64,
    },
    /// Des octets **promis** : une image collée, que l'atelier encode (COLLER-3).
    Promise(Arc<Promesse>),
}

/// **Des octets promis** — ceux d'une image collée, que l'atelier est en train d'encoder
/// (COLLER-3).
///
/// # Pourquoi plus de fichier
///
/// Une image collée n'a pas de fichier : on lui en écrivait un dans le dossier temporaire du
/// système, que le scribe relisait pour la sceller. Deux fils se passaient ainsi un fichier, et
/// le 28/09 le scribe l'a lu au moment où il venait d'être créé, vide : trois images scellées
/// vides (COLLER-2). Et ces fichiers restaient pour toujours — 1 638 chez lui, 2,9 Go — dans un
/// dossier que Windows peut vider.
///
/// Les octets passent désormais de l'atelier au scribe **sans disque**, par cette promesse. Le
/// scribe ne l'attend pas : ce qu'on écrit ensuite passe devant, et elle le réveille une fois
/// tenue (🐞 562). Un arrêt pendant l'encodage laisse le nœud sans son image, encore dans le
/// presse-papiers, et tout ce qui a été écrit après elle.
pub struct Promesse {
    etat: Mutex<Etat>,
    tenue: Condvar,
}

/// Ce qu'on fait une fois une promesse tenue, ou abandonnée.
type Suite = Box<dyn FnOnce() + Send>;

enum Etat {
    /// Et ce qu'il faut appeler quand elle ne le sera plus ([`Promesse::une_fois_la`]).
    Attendue(Vec<Suite>),
    Tenue(Arc<Vec<u8>>),
    /// Celui qui avait promis a disparu sans tenir : on n'attend pas pour rien.
    Abandonnee,
}

/// Ce que tient celui qui a promis : la tenir — ou, s'il disparaît sans l'avoir tenue,
/// l'abandonner, pour que personne ne l'attende sans fin.
pub struct Parole(Arc<Promesse>);

impl Promesse {
    /// Une promesse, et la parole de celui qui la tiendra.
    pub fn nouvelle() -> (Arc<Self>, Parole) {
        let p = Arc::new(Self {
            etat: Mutex::new(Etat::Attendue(Vec::new())),
            tenue: Condvar::new(),
        });
        (Arc::clone(&p), Parole(p))
    }

    /// Les octets s'ils sont déjà là, sans attendre.
    pub fn deja(&self) -> Option<Arc<Vec<u8>>> {
        match &*self.etat.lock().ok()? {
            Etat::Tenue(o) => Some(Arc::clone(o)),
            Etat::Attendue(_) | Etat::Abandonnee => None,
        }
    }

    /// Est-elle encore attendue — ni tenue, ni abandonnée ?
    pub fn attendue(&self) -> bool {
        self.etat
            .lock()
            .is_ok_and(|e| matches!(*e, Etat::Attendue(_)))
    }

    /// **Fait ceci une fois les octets là, ou la promesse abandonnée**, sur le fil qui la tient. Rien si c'est déjà fait.
    pub fn une_fois_la(&self, suite: impl FnOnce() + Send + 'static) {
        if let Ok(mut etat) = self.etat.lock() {
            if let Etat::Attendue(suites) = &mut *etat {
                suites.push(Box::new(suite));
            }
        }
    }

    /// Attend les octets. `None` si la promesse a été abandonnée.
    pub fn attendre(&self) -> Option<Arc<Vec<u8>>> {
        let mut etat = self.etat.lock().ok()?;
        loop {
            match &*etat {
                Etat::Tenue(o) => return Some(Arc::clone(o)),
                Etat::Abandonnee => return None,
                Etat::Attendue(_) => etat = self.tenue.wait(etat).ok()?,
            }
        }
    }

    fn poser(&self, nouveau: Etat) {
        let mut suites = Vec::new();
        if let Ok(mut etat) = self.etat.lock() {
            if let Etat::Attendue(s) = &mut *etat {
                suites = std::mem::take(s);
                *etat = nouveau;
            }
        }
        self.tenue.notify_all();
        for suite in suites {
            suite();
        }
    }
}

impl Parole {
    /// Tient la promesse : ces octets sont ceux de l'image.
    pub fn tenir(self, octets: Vec<u8>) {
        self.0.poser(Etat::Tenue(Arc::new(octets)));
    }
}

impl Drop for Parole {
    fn drop(&mut self) {
        // Tenue, elle ne change plus ; sinon, celui qui attend l'apprend maintenant.
        self.0.poser(Etat::Abandonnee);
    }
}

impl std::fmt::Debug for Promesse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Promesse")
    }
}

/// Deux promesses sont la même si c'est la même : leurs octets ne se comparent pas.
impl PartialEq for Promesse {
    fn eq(&self, autre: &Self) -> bool {
        std::ptr::eq(self, autre)
    }
}

impl Eq for Promesse {}

/// Le registre, partagé entre le fil qui dessine, les ouvriers de l'atelier et le fil
/// d'écriture.
#[derive(Debug, Default)]
pub struct Objets {
    table: RwLock<HashMap<String, Source>>,
    /// Le fichier qui porte les tranches : le document ouvert, ou son brouillon.
    document: RwLock<Option<PathBuf>>,
    /// Ce que ce lancement mêle à la clé de chaque fichier posé ([`cle_d_un_fichier`]).
    sel: OnceLock<[u8; 32]>,
    /// Les tableaux des dossiers du disque qui se lisent ici ([`crate::interactions::ici`]).
    dossiers: RwLock<HashSet<String>>,
    /// Les photos sorties de leur dossier dont les pixels n'ont pas encore suivi ([`Self::sortir`]).
    sorties: Mutex<Vec<(String, String)>>,
    /// Le nom des photos, que leur clé ne dit pas (fiche 329).
    noms: RwLock<Arc<NomsDesPhotos>>,
}

impl Objets {
    pub fn nouveau() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Oublie tout, et rend les clés oubliées : un autre document s'ouvre, qui peut porter les
    /// mêmes pour d'autres octets.
    pub fn vider(&self) -> Vec<String> {
        self.porter(None);
        if let Ok(mut d) = self.dossiers.write() {
            d.clear();
        }
        self.reprendre_les_noms(NomsDesPhotos::default());
        let table = self.table.write().map(|mut t| std::mem::take(&mut *t));
        table.unwrap_or_default().into_keys().collect()
    }

    /// Le fichier dont les tranches sont lues désormais. Un « Enregistrer sous » copie le
    /// fichier octet pour octet : les tranches restent justes, seul le chemin change.
    pub fn porter(&self, document: Option<PathBuf>) {
        if let Ok(mut d) = self.document.write() {
            *d = document;
        }
    }

    /// **Le document a été récrit à côté puis a pris sa place** (fiche 331) : ses images ont
    /// changé de place dans le fichier. Chaque tranche prend la sienne, et se lit désormais dans
    /// `document` — sous le même verrou, pour qu'aucune ne se lise à l'ancienne place du neuf.
    pub fn replacer(
        &self,
        document: PathBuf,
        tranches: &HashMap<[u8; 32], glucose_core::persist::histoire::ouvrir::Tranche>,
    ) {
        if let Ok(mut t) = self.table.write() {
            for s in t.values_mut() {
                if let Source::Tranche {
                    empreinte,
                    offset,
                    longueur,
                } = s
                {
                    if let Some(n) = tranches.get(empreinte) {
                        (*offset, *longueur) = (n.offset, n.longueur);
                    }
                }
            }
            self.porter(Some(document));
        }
    }

    /// **Le document quitte son fichier sans l'emporter** (🐞 100, 278) : ce qui s'écrira ira dans un autre, qui n'a rien de
    /// celui-ci. Ses images se lisent toujours là-bas, et s'y copieront : prises pour déjà scellées, elles manquaient au
    /// neuf, et l'écran disait les y avoir mises.
    pub fn quitter_le_fichier(&self) {
        let (Some(document), Ok(mut t)) = (self.document(), self.table.write()) else {
            return;
        };
        for s in t.values_mut() {
            if let Source::Tranche {
                empreinte,
                offset,
                longueur,
            } = *s
            {
                let fichier = document.clone();
                *s = Source::Ailleurs {
                    fichier,
                    empreinte,
                    offset,
                    longueur,
                };
            }
        }
    }

    /// Ce fichier, où des images se lisent encore, a changé de place.
    pub fn suivre_ailleurs(&self, ancien: &Path, neuf: &Path) {
        if let Ok(mut t) = self.table.write() {
            for s in t.values_mut() {
                match s {
                    Source::Ailleurs { fichier, .. } if fichier == ancien => {
                        *fichier = neuf.to_path_buf();
                    }
                    _ => {}
                }
            }
        }
    }

    pub fn document(&self) -> Option<PathBuf> {
        self.document.read().ok().and_then(|d| d.clone())
    }

    pub fn poser(&self, cle: &str, source: Source) {
        if let Ok(mut t) = self.table.write() {
            t.insert(cle.to_string(), source);
        }
    }

    pub fn source(&self, cle: &str) -> Option<Source> {
        self.table.read().ok()?.get(cle).cloned()
    }

    /// **Attend que la promesse de cette clé soit tenue ou abandonnée**, s'il y en a une (🐞 90,
    /// 🐞 98) — sur le fil d'un ouvrier, jamais celui de l'écran. Regarder l'état de la promesse
    /// à la récolte venait trop tard : tenue entre la lecture et la récolte, l'image passait pour
    /// illisible, et pour toujours.
    pub fn attendre_sa_promesse(&self, cle: &str) {
        if let Some(Source::Promise(p)) = self.source(cle) {
            let _ = p.attendre();
        }
    }

    /// **Un fichier que la main d'ici vient de poser**, et la clé que son nœud portera (🐞 223).
    /// Une clé que le registre ne connaît pas ne se lit jamais : rien ne se lit sur la foi du
    /// document.
    #[must_use = "la clé du fichier posé : le nœud la porte"]
    pub fn poser_un_fichier(&self, chemin: &str) -> String {
        let chemin_lu = Path::new(chemin);
        let cle = cle_d_un_fichier(self.sel.get_or_init(un_sel), chemin_lu);
        self.nommer_d_apres(&cle, chemin_lu);
        self.poser_s_il_manque(&cle, Source::Fichier(PathBuf::from(chemin)));
        cle
    }

    /// **Le même, dont on a déjà lu la taille et la date** : le disque ne se touche pas ici.
    pub fn poser_un_fichier_lu(&self, chemin: &str, (taille, date): (u64, u128)) -> String {
        let sel = self.sel.get_or_init(un_sel);
        let cle = cle_d_un_fichier_lu(sel, Path::new(chemin), (taille, date));
        self.nommer_d_apres(&cle, Path::new(chemin));
        self.poser_s_il_manque(&cle, Source::Fichier(PathBuf::from(chemin)));
        cle
    }

    /// **Les dossiers du disque qui se lisent ici**, par tableau : ce que la liste de ce poste en dit,
    /// gardé en mémoire pour qu'un menu s'ouvre sans rien lire. Un dossier gardé n'est plus un miroir,
    /// mais un `Ctrl+Z` le refait : il reste su tant que le document est ouvert.
    pub fn retenir_des_dossiers<'a>(&self, tableaux: impl IntoIterator<Item = &'a str>) {
        if let Ok(mut d) = self.dossiers.write() {
            d.extend(tableaux.into_iter().map(str::to_string));
        }
    }

    pub fn dossier_d_ici(&self, tableau: &str) -> bool {
        self.dossiers.read().is_ok_and(|d| d.contains(tableau))
    }

    /// Le même, qui reste dehors ([`Source::Dehors`]).
    pub fn laisser_dehors(&self, cle: &str) {
        self.poser_s_il_manque(cle, Source::Dehors(PathBuf::from(cle)));
    }

    /// Ce que le registre sait déjà l'emporte : des octets scellés ne redeviennent pas un fichier.
    fn poser_s_il_manque(&self, cle: &str, source: Source) {
        if let Ok(mut t) = self.table.write() {
            t.entry(cle.to_string()).or_insert(source);
        }
    }

    /// **La main d'ici fait entrer au document un fichier resté dehors** : une photo sortie de son
    /// dossier du disque, une vidéo mise dans le document. Rend la clé qu'elle y porte
    /// ([`glucose_core::store::sorties`]) ; le chemin, lui, montre toujours le disque.
    pub fn sortir(&self, cle: &str) -> Option<String> {
        let Some(Source::Dehors(chemin)) = self.source(cle) else {
            return None;
        };
        let neuve = self.poser_un_fichier(chemin.to_str()?);
        if let Ok(mut s) = self.sorties.lock() {
            s.push((cle.to_string(), neuve.clone()));
        }
        Some(neuve)
    }

    /// Les clés changées depuis le dernier appel : l'ancienne, la neuve.
    pub fn prendre_les_sorties(&self) -> Vec<(String, String)> {
        let prises = self.sorties.lock().map(|mut s| std::mem::take(&mut *s));
        prises.unwrap_or_default()
    }

    /// **Des octets qu'un autre rangeait sous leur chemin** prennent une clé faite d'eux-mêmes : leur
    /// nom se garde à côté, pas celui de leurs dossiers. Rien pour une clé qui n'est pas un chemin.
    pub fn cle_sans_chemin(&self, cle: &str, empreinte: &[u8; 32]) -> Option<String> {
        let chemin = Path::new(cle);
        chemin.is_absolute().then(|| {
            let cle = cle_salee(self.sel.get_or_init(un_sel), chemin, &hexa(empreinte, 16));
            self.nommer_d_apres(&cle, chemin);
            cle
        })
    }

    /// Le fichier d'ici que cette clé désigne, s'il y en a un.
    pub fn fichier(&self, cle: &str) -> Option<PathBuf> {
        match self.source(cle)? {
            Source::Fichier(c) | Source::Dehors(c) => Some(c),
            _ => None,
        }
    }

    /// **Rien ne dit ici où lire cette clé**, ou son fichier n'y est plus.
    pub fn introuvable(&self, cle: &str) -> bool {
        match self.source(cle) {
            None => true,
            Some(Source::Fichier(c) | Source::Dehors(c)) => !c.is_file(),
            Some(_) => false,
        }
    }

    /// Vrai si les octets de cette clé sont dans le document.
    pub fn est_scellee(&self, cle: &str) -> bool {
        matches!(self.source(cle), Some(Source::Tranche { .. }))
    }

    /// **L'empreinte des octets de cette clé**, si un document les porte — celui-ci, ou celui
    /// d'où un ajout les apporte. C'est ce qui nomme son aperçu (APERCU-5) : une identité qui
    /// ne change jamais, et qu'aucun fichier extérieur ne porte.
    pub fn empreinte(&self, cle: &str) -> Option<[u8; 32]> {
        match self.source(cle)? {
            Source::Tranche { empreinte, .. } | Source::Ailleurs { empreinte, .. } => {
                Some(empreinte)
            }
            _ => None,
        }
    }

    /// Les octets d'une image, d'où qu'ils viennent ; rien pour une clé que le registre ne connaît
    /// pas.
    pub fn lire(&self, cle: &str) -> Option<Vec<u8>> {
        match self.source(cle) {
            Some(Source::Tranche {
                empreinte,
                offset,
                longueur,
            }) => self.lire_la_tranche(&empreinte, offset, longueur),
            Some(Source::Ailleurs {
                fichier,
                empreinte,
                offset,
                longueur,
            }) => lire_une_tranche(&fichier, &empreinte, offset, longueur),
            Some(Source::Fichier(chemin) | Source::Dehors(chemin)) => {
                // Un tube ferait attendre sans fin l'ouvrier qui décode (🐞 306).
                (!est_sans_fin(&chemin))
                    .then(|| std::fs::read(chemin).ok())
                    .flatten()
            }
            Some(Source::Memoire(octets)) => Some(octets.as_ref().clone()),
            // Jamais d'attente ici : un ouvrier qui décode l'a déjà attendue
            // (`attendre_sa_promesse`) ; les autres lecteurs ne se bloquent pas.
            Some(Source::Promise(p)) => p.deja().map(|o| o.as_ref().clone()),
            None => None,
        }
    }

    /// **Les `n` premiers octets d'une image** — sa signature, pour la reconnaître sans la lire
    /// entière (un GIF, GIF-2, fiche 159 § 6). L'empreinte ne se vérifie pas : ce début ne sert
    /// qu'à choisir ; ce qui se montre passe toujours par [`Objets::lire`], qui la vérifie.
    pub fn debut(&self, cle: &str, n: usize) -> Option<Vec<u8>> {
        let tranche = |fichier: &std::path::Path, offset: u64, longueur: u64| {
            let mut f = std::fs::File::open(fichier).ok()?;
            f.seek(SeekFrom::Start(offset)).ok()?;
            let mut octets = vec![0u8; n.min(usize::try_from(longueur).ok()?)];
            f.read_exact(&mut octets).ok()?;
            Some(octets)
        };
        match self.source(cle) {
            Some(Source::Tranche {
                offset, longueur, ..
            }) => tranche(&self.document()?, offset, longueur),
            Some(Source::Ailleurs {
                fichier,
                offset,
                longueur,
                ..
            }) => tranche(&fichier, offset, longueur),
            Some(Source::Memoire(octets)) => Some(octets.iter().take(n).copied().collect()),
            Some(Source::Promise(p)) => p.deja().map(|o| o.iter().take(n).copied().collect()),
            Some(Source::Fichier(chemin) | Source::Dehors(chemin)) => tranche(&chemin, 0, u64::MAX),
            None => None,
        }
    }

    /// Les octets d'une image, **en attendant** ceux qu'un ouvrier a promis. Pour un fil qui a
    /// le droit d'attendre — la copie d'un lot (fiche 51 § 2) —, jamais pour l'atelier, qui est
    /// celui qui tient la promesse.
    pub fn lire_en_attendant(&self, cle: &str) -> Option<Vec<u8>> {
        if let Some(Source::Promise(p)) = self.source(cle) {
            return p.attendre().map(|o| o.as_ref().clone());
        }
        self.lire(cle)
    }

    fn lire_la_tranche(&self, empreinte: &[u8; 32], offset: u64, longueur: u64) -> Option<Vec<u8>> {
        lire_une_tranche(&self.document()?, empreinte, offset, longueur)
    }
}

/// **La clé d'un fichier posé** (🐞 223) : `fichier:<dossier>/<empreinte>/image.jpg`.
///
/// Elle était son chemin. Une image retouchée puis redéposée gardait donc sa clé, et montrait
/// l'ancienne ; deux appareils aux mêmes chemins partageaient une clé pour deux images ; et le nom
/// de ses dossiers partait chez les autres. L'empreinte mêle le chemin, la taille, la date et le sel
/// du lancement : le même fichier posé deux fois garde sa clé, retouché il en prend une autre, et
/// aucun autre appareil ne la refait. **Aucun octet du fichier ne se lit** : une vidéo de plusieurs
/// gigaoctets se pose aussi vite. Les octets pareils ne s'écrivent toujours qu'une fois : le scribe
/// les reconnaît à leur empreinte.
///
/// `<dossier>` est l'empreinte salée de son dossier : « Ordonner » par chemin garde ensemble les
/// photos d'un même dossier, sans que la clé en dise le nom.
fn cle_d_un_fichier(sel: &[u8; 32], chemin: &Path) -> String {
    let fiche = std::fs::metadata(chemin).ok();
    let date = (fiche.as_ref())
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos());
    cle_d_un_fichier_lu(sel, chemin, (fiche.map_or(0, |m| m.len()), date))
}

fn cle_d_un_fichier_lu(sel: &[u8; 32], chemin: &Path, (taille, date): (u64, u128)) -> String {
    let mut graine = sel.to_vec();
    graine.extend(taille.to_le_bytes());
    graine.extend(date.to_le_bytes());
    graine.extend(chemin.to_string_lossy().as_bytes());
    cle_salee(sel, chemin, &hexa(&sha256(&graine), 16))
}

fn hexa(empreinte: &[u8; 32], n: usize) -> String {
    empreinte[..n].iter().map(|o| format!("{o:02x}")).collect()
}

/// La clé de ce fichier, sous cette empreinte : son dossier salé, et sa sorte. **Jamais son nom** (fiche 329) : elle part
/// dans chaque geste, chez tous ceux qui partagent le canevas, et ne se reprend pas ([`Objets::noms`]).
///
/// **Une clé ne dit rien des octets, et n'en est jamais la preuve** (🐞 323) : la même photo est plus légère chez les autres, sans
/// son lieu ni son auteur ([`glucose_core::discretion`]). Rien ne doit se vérifier contre elle.
fn cle_salee(sel: &[u8; 32], chemin: &Path, empreinte: &str) -> String {
    let mut dossier = sel.to_vec();
    let parent = chemin.parent().unwrap_or(Path::new(""));
    dossier.extend(parent.to_string_lossy().as_bytes());
    let dossier = hexa(&sha256(&dossier), 4);
    format!(
        "{PREFIXE_D_UN_FICHIER}{dossier}/{empreinte}/{}",
        sans_nom(chemin)
    )
}

/// Ce qui ouvre la clé d'un fichier posé.
const PREFIXE_D_UN_FICHIER: &str = glucose_core::types::BoardImage::PREFIXE_D_UN_FICHIER;

/// Le sel d'un lancement. Sans hasard du système, l'heure et le processus : il sépare deux
/// lancements, il ne garde aucun secret.
fn un_sel() -> [u8; 32] {
    crate::plateforme::hasard::octets().unwrap_or_else(|_| {
        let heure = std::time::UNIX_EPOCH.elapsed().unwrap_or_default();
        sha256(format!("{}:{}", heure.as_nanos(), std::process::id()).as_bytes())
    })
}

/// **Les octets d'une tranche de ce fichier**, s'ils ont l'empreinte annoncée — `None` sinon :
/// une tranche abîmée se dessine introuvable, jamais avec les octets d'une autre image.
pub fn lire_une_tranche(
    fichier: &std::path::Path,
    empreinte: &[u8; 32],
    offset: u64,
    longueur: u64,
) -> Option<Vec<u8>> {
    let mut f = std::fs::File::open(fichier).ok()?;
    f.seek(SeekFrom::Start(offset)).ok()?;
    let mut octets = vec![0u8; usize::try_from(longueur).ok()?];
    f.read_exact(&mut octets).ok()?;
    (sha256(&octets) == *empreinte).then_some(octets)
}

#[cfg(test)]
mod tests;
