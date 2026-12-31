//! Le décodage des images, hors de l'image (DECODE-1).
//!
//! # Ce que ce module répare
//!
//! Le décodage avait lieu **dans la boucle de rendu**. Une photo de téléphone de douze
//! mégapixels coûte 351 ms à ouvrir, convertir et prémultiplier : à 400 images par seconde,
//! c'est **cent quarante images perdues** pour une seule photo. Vu de l'utilisateur, importer
//! une image fige l'application — et aucune optimisation du dessin n'y pouvait quoi que ce
//! soit, puisque le dessin n'avait pas encore commencé.
//!
//! C'est exactement le cas que la charte décrit : une action lourde a le droit de durer, mais
//! **le rendu ne l'attend jamais**. Le décodage part donc sur des fils de fond, et l'image qui
//! n'est pas encore prête se dessine comme ce qu'elle est — une image en chemin.
//!
//! # Pourquoi aucun nombre d'ouvriers n'est choisi
//!
//! Un ouvrier suffirait à ne plus bloquer le rendu, mais un lot de trente photos déposées
//! ensemble se décoderait alors l'une après l'autre. Le nombre d'ouvriers est donc celui que
//! la machine annonce — [`std::thread::available_parallelism`] — et il n'apparaît nulle part
//! comme constante. Un cœur de moins gardé pour le fil de rendu, parce que c'est lui qui tient
//! la cadence et qu'il ne doit jamais attendre son tour.
//!
//! # Trois gestes, et leur ordre est la priorité (ETAGES-1)
//!
//! Depuis la mémoire par étages, l'atelier ne fait plus que décoder. Il **reprend** au système
//! les niveaux que l'écran redemande, et il lui **offre** ceux qui ne servent plus — deux
//! gestes de trois à cinq millisecondes pour dix mégaoctets, trop chers pour le fil qui
//! dessine. Un ouvrier libre prend d'abord ce qui a été **promis** — les octets d'une image
//! collée, que le scribe peut attendre (COLLER-3) —, puis une reprise (l'écran l'attend, et
//! elle coûte sept fois moins qu'un décodage), puis une offre ou l'écriture d'un aperçu, puis
//! un décodage. Aucune priorité chiffrée : des files, lues dans cet ordre.
//!
//! # MEMOIRE-4 — ce qui rend la mémoire passe devant ce qui en prend (fiche 82)
//!
//! L'offre passait en dernier — « rien ne l'attend », disait ce paragraphe. C'était faux : la
//! **mémoire** l'attend. Un niveau qui part à l'offre emporte ses octets dans la file, et
//! l'écriture d'un aperçu emporte ses pixels ; derrière six mille décodages (« Tout cadrer » sur
//! un grand tableau), ni l'une ni l'autre ne passait jamais, et chaque image décodée ajoutait
//! ses mégaoctets à la file. Sur le téléphone virtuel (4 Go), le processus a monté de 0,9 à
//! 3,1 Go en cinq secondes, et Android l'a tué au premier plan — le tableau de plus de six mille
//! images que deux téléphones ont perdu le 15/10. Passant devant les décodages, ce qui attend
//! d'être rendu est borné par le nombre d'ouvriers, quelle que soit la taille du tableau.
//!
//! # Ce que ce module ne fait pas
//!
//! Il ne décide pas quoi garder : le cache et sa borne appartiennent à l'appelant. Il ne
//! décide pas non plus ce qu'on dessine en attendant. Il répond à une seule question — « ces
//! octets, décodés, les voici » — et il y répond quand il peut.

pub mod admission;
mod annonce;
mod ouvrier;

use super::apercu::{self, Apercu};
use super::photo::{Pyramide, Retour, Transit};
use crate::persist::objets::Parole;
pub use ouvrier::decoder_les_octets;
use ouvrier::ouvrier;
pub(crate) use ouvrier::{decoder, encoder_en_png, est_une_video, par_son_image_fixe};

/// Ce qu'un atelier prête à un autre : où lire les octets des images, et ses aperçus.
#[derive(Clone, Default)]
pub struct Partage {
    objets: Option<Arc<crate::persist::objets::Objets>>,
    apercus: Option<Arc<std::path::Path>>,
    /// La boucle à réveiller quand une photo est prête : la même pour les deux.
    reveil: Option<crate::plateforme::Reveil>,
}
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

/// Ce qu'un ouvrier rend : le chemin demandé, et la **pyramide** s'il a su lire le fichier.
///
/// # Pourquoi une pyramide et non une image
///
/// Rendre le seul niveau natif laissait au fil de rendu tout ce qui s'en déduit : constater
/// l'opacité (un parcours de quarante-huit mégaoctets) et construire les réductions. Mesuré
/// dans cet état : **73 ms sur la récolte**, en pleine image, pour une seule photo. Le
/// décodage était bien parti sur un fil de fond, et le travail était resté.
///
/// L'invariant DECODE-1 porte donc sur tout ce qui dérive du fichier, pas sur le seul appel à
/// la bibliothèque de décodage. Ce qu'un ouvrier rend est **prêt à poser**, sans reste.
///
/// `None` n'est pas une erreur à signaler : un fichier absent ou illisible est un cas normal
/// du document, et l'appelant en fait un cache négatif.
/// Une image décodée : sa source, sa pyramide (ou pourquoi elle n'en a pas), ce qu'elle a coûté,
/// et ce que sont ses octets — une image fixe, une image qui bouge (GIF-2, fiche 159 § 6), ou
/// une vidéo, dont la pyramide est la première image (VIDEO-1, fiche 169).
pub type Decodee = (String, Result<Pyramide, admission::Refus>, Duration, Sorte);

/// **Ce que sont les octets d'une image décodée.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sorte {
    Fixe,
    Animee,
    Video,
}

/// **Un niveau qui voyage** : de quelle image, de quelle pyramide, quel rang — et ce qu'il
/// porte, à l'aller comme au retour.
///
/// La **génération** dit quelle pyramide l'a envoyé : une image redécodée entre-temps en a
/// une neuve, et ce qui revient pour l'ancienne ne doit pas s'y poser.
pub struct Deplacement<T> {
    pub src: String,
    pub generation: u64,
    pub rang: usize,
    pub charge: T,
}

/// Ce qu'un ouvrier rend.
pub enum Fait {
    Decodee(Decodee),
    Deplace(Deplacement<Retour>),
}

enum Travail {
    /// Une image à décoder — par son aperçu d'abord, s'il y a un dossier où le chercher —,
    /// et le registre qui dit où sont ses octets.
    Decoder(
        String,
        Option<std::sync::Arc<std::path::Path>>,
        Option<Arc<crate::persist::objets::Objets>>,
    ),
    Deplacer(Deplacement<Transit>),
    /// **Ce qui part de la mémoire** : le rendre coûte un `munmap` par niveau, et le fil qui
    /// dessine en faisait des milliers en une image (JETER-1, fiche 87). Et ce que ça occupe.
    Jeter(Box<dyn Send>, usize),
    /// La vue d'ensemble d'une image à garder sur le disque (ETAGES-4) : la source, le
    /// dossier, l'aperçu, et l'empreinte de ses octets si un document les porte (APERCU-5).
    Ecrire(
        String,
        std::sync::Arc<std::path::Path>,
        Apercu,
        Option<[u8; 32]>,
    ),
    /// Des pixels déjà là — une image collée — à poser en pyramide, et dont les octets encodés
    /// sont promis au scribe (COLLER-1, COLLER-3).
    Adopter(String, Vec<u8>, (u32, u32), Parole),
}

/// Les files, lues dans l'ordre de leur urgence.
#[derive(Default)]
struct Files {
    /// Ce qui a été **promis** : le scribe peut attendre ces octets, et `Ctrl+S` avec lui.
    promesses: VecDeque<Travail>,
    reprises: VecDeque<Travail>,
    decodages: VecDeque<Travail>,
    offres: VecDeque<Travail>,
    fermee: bool,
}

impl Files {
    /// Range un travail dans la file de son urgence.
    fn ranger(&mut self, travail: Travail) {
        match &travail {
            Travail::Adopter(..) => self.promesses.push_back(travail),
            Travail::Decoder(..) => self.decodages.push_back(travail),
            Travail::Deplacer(d) => match d.charge {
                Transit::AReprendre(_) => self.reprises.push_back(travail),
                Transit::AOffrir(_) => self.offres.push_back(travail),
            },
            Travail::Ecrire(..) | Travail::Jeter(..) => self.offres.push_back(travail),
        }
    }

    /// Le plus urgent : ce que le scribe et l'écran attendent, puis ce qui rend la mémoire, puis
    /// ce qui en prend (MEMOIRE-4).
    fn prochain(&mut self) -> Option<Travail> {
        self.promesses
            .pop_front()
            .or_else(|| self.reprises.pop_front())
            .or_else(|| self.offres.pop_front())
            .or_else(|| self.decodages.pop_front())
    }
}

/// **Ce qui est parti chez les ouvriers sans rien leur demander de rendre.**
#[derive(Default)]
struct Partis {
    ecritures: AtomicUsize,
    jets: AtomicUsize,
    /// Ce que les jets occupent encore.
    octets: AtomicUsize,
}

#[derive(Default)]
struct Commandes {
    files: Mutex<Files>,
    reveil: Condvar,
    annonce: annonce::Annonce,
}

/// Les fils qui décodent, reprennent et offrent, et ce qu'ils ont en chantier.
pub struct Atelier {
    commandes: Arc<Commandes>,
    prets: Receiver<Fait>,
    /// Ce qui est parti au décodage et n'est pas revenu. Sert à ne pas redemander à chaque
    /// image la même photo — sans quoi une seule image en cours de décodage saturerait la
    /// file en quelques dixièmes de seconde. Et la dernière image du rendu qui l'a voulu.
    en_cours: HashMap<String, u64>,
    /// L'image du rendu en cours : elle avance quand une image se ferme.
    image: u64,
    /// Les reprises parties et pas revenues : comme un décodage, elles apporteront quelque
    /// chose à montrer.
    reprises: usize,
    /// Les offres parties et pas revenues : elles n'apportent rien à montrer, et ne
    /// réveillent donc personne — mais un témoin qui veut un état fini les attend.
    offres: usize,
    /// Où chercher et garder les aperçus, si l'application le veut (ETAGES-4). Sans lui,
    /// l'atelier ne touche jamais au disque que pour lire les sources — ce que veulent les
    /// épreuves, qui ne doivent rien écrire chez l'utilisateur.
    apercus: Option<std::sync::Arc<std::path::Path>>,
    /// Les écritures et ce qui est à jeter : comme les offres, un état fini les attend.
    partis: Arc<Partis>,
    /// Où sont les octets de chaque image (HISTOIRE-1). Sans lui — les épreuves —, une clé
    /// se lit comme un chemin de fichier, ce qu'elle était avant le registre.
    objets: Option<Arc<crate::persist::objets::Objets>>,
}

impl Default for Atelier {
    fn default() -> Self {
        Self::nouveau()
    }
}

impl Drop for Atelier {
    /// Les ouvriers se terminent d'eux-mêmes : la file se ferme, et chacun le voit en se
    /// réveillant. Ce qui restait à faire tombe avec elle — des niveaux à offrir ou à
    /// reprendre, dont la mémoire est rendue au système.
    fn drop(&mut self) {
        if let Ok(mut files) = self.commandes.files.lock() {
            files.fermee = true;
        }
        self.commandes.reveil.notify_all();
    }
}

impl Atelier {
    /// Ouvre l'atelier et lance ses ouvriers.
    pub fn nouveau() -> Self {
        Self::avec(ouvriers())
    }

    /// Un atelier où rien ne se fait : ce qu'on lui confie reste dans ses files, à regarder.
    #[cfg(test)]
    pub fn sans_ouvriers() -> Self {
        Self::avec(0)
    }

    fn avec(combien: usize) -> Self {
        let commandes = Arc::new(Commandes::default());
        let (retour, prets) = channel::<Fait>();
        let partis: Arc<Partis> = Arc::default();
        for _ in 0..combien {
            let (commandes, retour, partis) =
                (Arc::clone(&commandes), retour.clone(), Arc::clone(&partis));
            std::thread::spawn(move || ouvrier(&commandes, &retour, &partis));
        }
        Self {
            commandes,
            prets,
            en_cours: HashMap::new(),
            image: 0,
            reprises: 0,
            offres: 0,
            apercus: None,
            partis,
            objets: None,
        }
    }

    /// Demande le décodage de ce fichier, s'il n'est pas déjà en chantier.
    ///
    /// Rend `true` si la demande est partie — ce qui n'arrive qu'une fois par fichier tant
    /// qu'il n'est pas revenu.
    pub fn demander(&mut self, src: &str) -> bool {
        self.decoder_par(src, self.apercus.clone())
    }

    /// Demande le décodage **entier** de ce fichier, sans passer par son aperçu : un niveau
    /// que l'écran veut n'y est pas (ETAGES-4).
    pub fn redecoder(&mut self, src: &str) -> bool {
        self.decoder_par(src, None)
    }

    fn decoder_par(&mut self, src: &str, apercus: Option<std::sync::Arc<std::path::Path>>) -> bool {
        if let Some(voulue) = self.en_cours.get_mut(src) {
            *voulue = self.image;
            return false;
        }
        if !self.confier(Travail::Decoder(
            src.to_string(),
            apercus,
            self.objets.clone(),
        )) {
            return false;
        }
        self.en_cours.insert(src.to_string(), self.image);
        true
    }

    /// **L'image se ferme : ce qu'elle n'a pas voulu ne se décode plus.**
    ///
    /// Un décodage attend son tour derrière tous ceux demandés avant lui. En traversant mille
    /// photos, l'écran où l'on s'arrête attendait celles qu'on avait seulement survolées : trois
    /// secondes de flou. Ce qui n'a pas commencé et que cette image n'a pas redemandé sort de la
    /// file ; l'image qui le reverra le redemandera. Un décodage commencé va à son terme.
    ///
    /// À n'appeler qu'après une image **entière** : une photo visible qu'une image partielle
    /// n'aurait pas regardée serait oubliée, et rien ne la redemanderait.
    pub fn oublier_ce_que_l_image_ne_veut_plus(&mut self) {
        let image = self.image;
        self.image += 1;
        let Ok(mut files) = self.commandes.files.lock() else {
            return;
        };
        let en_cours = &mut self.en_cours;
        files.decodages.retain(|travail| {
            let Travail::Decoder(src, ..) = travail else {
                return true;
            };
            let voulu = en_cours.get(src).is_none_or(|voulue| *voulue == image);
            if !voulu {
                en_cours.remove(src);
            }
            voulu
        });
    }

    /// **Adopte des pixels déjà là** — une image collée — sous cette clé : un ouvrier encode
    /// ses octets et tient la promesse faite au scribe, puis en fait la pyramide et la rend
    /// comme un décodage (COLLER-1, COLLER-3). Aucun fichier.
    ///
    /// La promesse d'abord, la pyramide ensuite : une image relue avant d'être tenue passerait
    /// pour illisible, et ne se redemanderait jamais. Refusée, la parole tombe avec le travail,
    /// et la promesse est abandonnée : personne ne l'attend pour rien.
    pub fn adopter(
        &mut self,
        src: &str,
        rgba: Vec<u8>,
        dimensions: (u32, u32),
        parole: Parole,
    ) -> bool {
        if self.en_cours.contains_key(src)
            || !self.confier(Travail::Adopter(src.to_string(), rgba, dimensions, parole))
        {
            return false;
        }
        self.en_cours.insert(src.to_string(), self.image);
        true
    }

    /// **Lit les octets des images par ce registre** : le document pour une image scellée,
    /// le fichier d'origine pour une image qui ne l'est pas encore (HISTOIRE-1).
    pub fn brancher_les_objets(&mut self, objets: Arc<crate::persist::objets::Objets>) {
        self.objets = Some(objets);
    }

    /// **Garde les aperçus dans ce dossier** — dans le sous-dossier de leur version, ceux des
    /// versions d'avant retirés : les décodages y cherchent d'abord, et les vues d'ensemble
    /// s'y écrivent.
    pub fn brancher_les_apercus(&mut self, dossier: std::path::PathBuf) {
        self.apercus = Some(apercu::dossier_de_cette_version(&dossier).into());
    }

    /// **Ce qu'un autre atelier partage** — où lire les octets des images, et ses aperçus, déjà
    /// rangés : le moteur d'un export lit ceux de l'écran (EXPORT-PNG-1). Brancher le dossier
    /// des aperçus une seconde fois le rangerait de nouveau — et le rangement retire tout
    /// aperçu posé à sa racine, donc tous ceux de l'écran.
    pub fn a_partager(&self) -> Partage {
        Partage {
            objets: self.objets.clone(),
            apercus: self.apercus.clone(),
            reveil: self.commandes.annonce.reveil(),
        }
    }

    /// **Lit comme cet autre atelier** : ses objets, et ses aperçus tels qu'ils sont rangés.
    pub fn partager_avec(&mut self, partage: Partage) {
        self.objets = partage.objets;
        self.apercus = partage.apercus;
        if let Some(reveil) = partage.reveil {
            self.brancher_le_reveil(reveil);
        }
    }

    /// **Ce qui réveille la boucle** quand un ouvrier rend de quoi montrer.
    pub fn brancher_le_reveil(&self, reveil: crate::plateforme::Reveil) {
        self.commandes.annonce.brancher(reveil);
    }

    /// **Un ouvrier a-t-il rendu de quoi montrer**, qu'aucune image n'a encore pris ?
    pub fn du_neuf(&self) -> bool {
        self.commandes.annonce.entendue()
    }

    /// **Où lire les octets des images** — pour un joueur de GIF (GIF-2).
    pub(crate) fn objets(&self) -> Option<Arc<crate::persist::objets::Objets>> {
        self.objets.clone()
    }

    /// Les aperçus sont-ils gardés ?
    pub fn garde_les_apercus(&self) -> bool {
        self.apercus.is_some()
    }

    /// Où les aperçus s'écrivent, s'ils s'écrivent.
    pub fn dossier_des_apercus(&self) -> Option<&std::path::Path> {
        self.apercus.as_deref()
    }

    /// **Écrit la vue d'ensemble de cette image**, sur un fil et sans rien attendre.
    pub fn ecrire_l_apercu(&mut self, src: &str, apercu: Apercu) {
        let Some(dossier) = self.apercus.clone() else {
            return;
        };
        let empreinte = self.objets.as_ref().and_then(|o| o.empreinte(src));
        // Sans empreinte, il se nomme par son fichier : il en faut un d'ici.
        let nommable =
            |o: &std::sync::Arc<_>| crate::persist::objets::Objets::fichier(o, src).is_some();
        if empreinte.is_none() && !self.objets.as_ref().is_none_or(nommable) {
            return;
        }
        if self.confier(Travail::Ecrire(src.to_string(), dossier, apercu, empreinte)) {
            self.partis.ecritures.fetch_add(1, Relaxed);
        }
    }

    /// **Confie un niveau à un ouvrier**, qui l'offrira ou le reprendra.
    pub fn deplacer(&mut self, deplacement: Deplacement<Transit>) {
        let reprise = matches!(deplacement.charge, Transit::AReprendre(_));
        if self.confier(Travail::Deplacer(deplacement)) {
            match reprise {
                true => self.reprises += 1,
                false => self.offres += 1,
            }
        }
    }

    /// **Confie plusieurs niveaux d'un coup** : un seul verrou, un seul réveil. Un vol peut changer
    /// le niveau de milliers de photos dans la même image.
    pub fn deplacer_tout(&mut self, deplacements: Vec<Deplacement<Transit>>) {
        if deplacements.is_empty() {
            return;
        }
        let Ok(mut files) = self.commandes.files.lock() else {
            return;
        };
        for deplacement in deplacements {
            match deplacement.charge {
                Transit::AReprendre(_) => self.reprises += 1,
                Transit::AOffrir(_) => self.offres += 1,
            }
            files.ranger(Travail::Deplacer(deplacement));
        }
        drop(files);
        self.commandes.reveil.notify_all();
    }

    /// **Rend ceci à la mémoire, sur un ouvrier** (JETER-1). Ces `octets` restent comptés tant
    /// qu'il ne l'a pas fait : un état que personne ne compte a déjà tué Glucose (fiche 83).
    pub fn jeter(&mut self, ce_qui_part: impl Send + 'static, octets: usize) {
        self.partis.jets.fetch_add(1, Relaxed);
        self.partis.octets.fetch_add(octets, Relaxed);
        if !self.confier(Travail::Jeter(Box::new(ce_qui_part), octets)) {
            self.partis.jets.fetch_sub(1, Relaxed);
            self.partis.octets.fetch_sub(octets, Relaxed);
        }
    }

    /// Ce qu'un ouvrier doit encore rendre à la mémoire.
    pub fn octets_a_jeter(&self) -> usize {
        self.partis.octets.load(Relaxed)
    }

    fn confier(&self, travail: Travail) -> bool {
        let Ok(mut files) = self.commandes.files.lock() else {
            return false;
        };
        files.ranger(travail);
        drop(files);
        self.commandes.reveil.notify_one();
        true
    }

    /// Récolte tout ce qui est prêt, sans jamais attendre.
    ///
    /// C'est le seul point de contact entre les fils de fond et le rendu, et il ne bloque
    /// pas : ce qui n'est pas fini sera récolté à l'image suivante.
    pub fn recolter(&mut self) -> Vec<Fait> {
        self.commandes.annonce.prendre();
        let mut moisson = Vec::new();
        while let Ok(fait) = self.prets.try_recv() {
            match &fait {
                Fait::Decodee((src, ..)) => {
                    self.en_cours.remove(src);
                }
                Fait::Deplace(d) => match d.charge {
                    Retour::Repris(_) => self.reprises = self.reprises.saturating_sub(1),
                    Retour::Offerts(_) => self.offres = self.offres.saturating_sub(1),
                },
            }
            moisson.push(fait);
        }
        moisson
    }

    /// Les images qui attendent un ouvrier, dans l'ordre où il les prendra.
    #[cfg(test)]
    pub fn a_decoder(&self) -> Vec<String> {
        let files = self.commandes.files.lock().expect("les files");
        (files.decodages.iter())
            .filter_map(|t| match t {
                Travail::Decoder(src, ..) => Some(src.clone()),
                _ => None,
            })
            .collect()
    }

    /// Combien de décodages et de reprises sont encore en chantier.
    ///
    /// C'est ce qui dit à la boucle d'événements de repasser bientôt : tant qu'il reste du
    /// travail qui apportera quelque chose à montrer, l'application a une raison de se
    /// réveiller même si l'utilisateur ne fait rien. Une offre n'en apporte pas.
    pub fn en_travail(&self) -> usize {
        self.en_cours.len() + self.reprises
    }

    /// Si cette image est en chantier : un décodage parti, pas encore récolté.
    pub fn en_cours(&self, src: &str) -> bool {
        self.en_cours.contains_key(src)
    }

    /// Tout ce qui est parti et pas revenu, offres et écritures comprises.
    pub fn en_route(&self) -> usize {
        self.en_travail()
            + self.offres
            + self.partis.ecritures.load(Relaxed)
            + self.partis.jets.load(Relaxed)
    }
}

/// Combien d'ouvriers, sur cette machine.
///
/// Tous les cœurs sauf un : celui qui reste tient la cadence, et il ne doit jamais se
/// retrouver en concurrence avec le décodage pour son propre temps — ce que seul l'ordre de
/// passage garantit ([`crate::plateforme::priorite`]). Au moins un ouvrier, même
/// sur une machine qui n'annonce qu'un cœur — sinon l'atelier ne décoderait jamais rien.
pub(crate) fn ouvriers() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get().saturating_sub(1))
        .unwrap_or(1)
        .max(1)
}

#[cfg(test)]
mod tests;
