//! **Les photos d'un participant à l'autre** (B1, fiches 113 et 117 § 7 bis).
//!
//! Un geste ne porte que la place d'une photo et sa clé ; ses octets vivent dans le registre de
//! celui qui l'a posée. Ils passent par la salle **sans y être gardés** (l'offre gratuite de
//! Cloudflare tient 5 Go pour tous les canevas) :
//!
//! * **ce que je pose part avec mon geste** — les octets de chaque photo qu'il pose, juste après
//!   lui ;
//! * **ce qui manque ici se demande quand quelqu'un entre** : moi, à chaque « à jour » de la salle
//!   (une entrée, un retour du réseau) — c'est mon *bonjour*, qui part même s'il ne manque rien ;
//!   les autres, au bonjour d'un nouveau venu, qui a peut-être ce qui leur manque. Aucune minuterie :
//!   seule une entrée peut apporter des octets qui n'étaient pas là ;
//! * **qui l'a la renvoie** — s'il écrit : la salle refuse les octets d'un lecteur. À l'arrivée, les
//!   octets entrent dans le registre, le scribe les scelle dans mon document, et le magasin oublie
//!   l'échec de la photo — même celui que rendra un décodage parti avant eux : le geste arrive
//!   avant ses octets, l'atelier a déjà cherché.
//!
//! **Le facteur** est un fil à part : il lit les octets hors de l'image (une tranche sur le disque,
//! quelques mégaoctets copiés), et attend ceux qu'un ouvrier a promis — une photo collée part avec
//! son geste avant d'être encodée. **Il ne lit que le registre** : jamais un chemin qu'une clé
//! nommerait, sans quoi n'importe qui demanderait `~/.ssh/…` et le recevrait.
//!
//! **Son nom** suit ses octets, dans une lettre à lui, si elle part entière ([`noms`]).

mod noms;

use super::signature::Qui;
use crate::app::GlucoseApp;
use crate::persist::objets::{Objets, Source};
use crate::salle::lien::Passe;
use glucose_core::salle::lettre::{Corps, Lettre};
use glucose_core::store::journal::Main;
use glucose_core::store::noms_de_tableaux::est_d_ici;
use glucose_core::store::participation::nom_imprevisible;
use glucose_core::types::Project;
use std::collections::HashSet;
use std::sync::{mpsc, Arc};

/// **Ce que le partage retient des photos.**
#[derive(Debug)]
pub struct Photos {
    /// La boîte du facteur.
    facteur: mpsc::Sender<Course>,
    /// Ce qu'il faut demander au prochain tour.
    a_demander: Demander,
    /// **Les vidéos en chemin** (fiche 239), par leur clé : où elles en sont, et où les mettre dans
    /// le document quand elles seront entières (le tableau et les nœuds qui l'ont demandée).
    pub(super) venues:
        std::collections::HashMap<String, (super::videos_venues::Venue, Vec<(String, String)>)>,
}

/// Ce qu'on demande au prochain tour, du moins au plus : un bonjour vaut une relance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Demander {
    Rien,
    /// Quelqu'un est entré : ce qui manque se redemande, s'il manque quelque chose.
    Relancer,
    /// J'entre : je le dis, avec ce qui me manque.
    Bonjour,
}

/// **Une course du facteur.**
#[derive(Debug)]
enum Course {
    /// Les octets de cette photo, s'ils sont au registre — attendus s'ils sont promis ; `entiere` : avec tout ce que son
    /// fichier dit de plus ([`crate::persist::photo_discrete`]).
    Photo {
        cle: String,
        entiere: bool,
    },
    /// Le nom de cette photo, si ce document le garde : après ses octets (fiche 329).
    Nom {
        cle: String,
    },
    Demande {
        cles: Vec<String>,
        bonjour: bool,
    },
    /// **Faire venir** la vidéo `cle` à partir de l'octet `depuis` : une demande à tous ; celui qui
    /// l'a posée répond, au seul demandeur.
    VideoDemande {
        cle: String,
        depuis: u64,
    },
    /// **Le morceau suivant d'une vidéo posée ici** (fiche 239), pour le seul demandeur `de`.
    Morceau {
        registre: super::videos_posees::Registre,
        cle: String,
        depuis: u64,
        de: String,
    },
    /// **Son nom ou sa couleur ont changé** (IDENTITE-2) : ses lettres suivantes les portent.
    Signer(Qui),
}

impl Photos {
    /// Le facteur part, avec le registre où lire et le fil où confier ses lettres ; il s'arrête
    /// avec le partage (sa boîte se ferme) ou avec le fil.
    pub(super) fn lancer(
        objets: Arc<Objets>,
        expediteur: mpsc::SyncSender<Passe>,
        qui: Qui,
    ) -> Self {
        let (facteur, courses) = mpsc::channel();
        let lance = std::thread::Builder::new()
            .name("glucose-facteur".into())
            .spawn(move || porter(&objets, &expediteur, qui, &courses));
        if let Err(e) = lance {
            crate::dire_erreur!("[Glucose] le facteur des photos ne part pas : {e}");
        }
        Self {
            facteur,
            a_demander: Demander::Rien,
            venues: Default::default(),
        }
    }

    /// Les octets de cette photo partiront dès qu'ils seront là ; son nom les suit si elle part `entiere`.
    pub(super) fn porter(&self, cle: String, entiere: bool) {
        let nom = entiere.then(|| Course::Nom { cle: cle.clone() });
        for course in std::iter::once(Course::Photo { cle, entiere }).chain(nom) {
            let _ = self.facteur.send(course);
        }
    }

    /// Faire venir la vidéo `cle` à partir de l'octet `depuis` (fiche 239).
    pub(super) fn demander_la_video(&self, cle: String, depuis: u64) {
        let _ = self.facteur.send(Course::VideoDemande { cle, depuis });
    }

    /// Le demandeur `de` veut la vidéo `cle` à partir de l'octet `depuis` : le facteur lit le
    /// morceau dans le registre de cet appareil, ou se tait si elle n'y est pas.
    pub(super) fn servir_la_video(
        &self,
        registre: super::videos_posees::Registre,
        cle: String,
        depuis: u64,
        de: String,
    ) {
        let _ = self.facteur.send(Course::Morceau {
            registre,
            cle,
            depuis,
            de,
        });
    }

    /// Ses lettres suivantes porteront ce nom et cette couleur (IDENTITE-2).
    pub(super) fn signer(&self, qui: Qui) {
        let _ = self.facteur.send(Course::Signer(qui));
    }

    /// **La salle est à jour** — j'entre, ou le réseau revient : ce qui était en route a pu se
    /// perdre. Mon bonjour partira dès que je serai dedans.
    pub(super) fn dire_bonjour(&mut self) {
        self.a_demander = Demander::Bonjour;
    }
}

/// **Le travail du facteur**, une course après l'autre : la mémoire ne tient qu'une photo à la fois,
/// même pour un lot de deux cents.
fn porter(
    objets: &Objets,
    expediteur: &mpsc::SyncSender<Passe>,
    mut qui: Qui,
    courses: &mpsc::Receiver<Course>,
) {
    // Un nom qui ne se devine pas (PARTAGE-6) : un autre y mêlerait d'avance un morceau à lui.
    let secret = crate::plateforme::hasard::octets().ok();
    for (n, course) in courses.iter().enumerate() {
        let (corps, photo, a) = match course {
            Course::Photo { cle, entiere } => {
                // Ce qui reste dehors ne part pas, ni ce que le registre ne connaît pas.
                if matches!(objets.source(&cle), None | Some(Source::Dehors(_))) {
                    continue;
                }
                let Some(octets) = objets.lire_en_attendant(&cle) else {
                    continue;
                };
                let Some(octets) = crate::persist::photo_discrete::ce_qui_sort(octets, entiere)
                else {
                    continue;
                };
                (Corps::Objet { cle, octets }, true, None)
            }
            Course::Nom { cle } => match noms::a_dire(objets, cle) {
                Some(corps) => (corps, true, None),
                None => continue,
            },
            Course::Demande { cles, bonjour } => (Corps::Demande { cles, bonjour }, false, None),
            Course::VideoDemande { cle, depuis } => {
                (Corps::VideoDemande { cle, depuis }, false, None)
            }
            Course::Morceau {
                registre,
                cle,
                depuis,
                de,
            } => {
                let Some((octets, total)) = super::videos_posees::tranche(&registre, &cle, depuis)
                else {
                    continue;
                };
                let empreinte = super::videos_posees::empreinte(&registre, &cle);
                let corps = Corps::VideoMorceau {
                    cle,
                    debut: depuis,
                    total,
                    octets,
                    empreinte,
                };
                (corps, true, Some(de))
            }
            Course::Signer(nouveau) => {
                qui = nouveau;
                continue;
            }
        };
        let passe = Passe {
            id: nom_imprevisible(&qui.marque, &format!("p{n}"), secret),
            clair: qui.lettre(Main::Humain, corps).ecrire(),
            photo,
            a,
        };
        if expediteur.send(passe).is_err() {
            return;
        }
    }
}

/// **Une photo manque ici** si le registre ne dit pas où lire ses octets.
pub(super) fn manque(objets: &Objets, cle: &str) -> bool {
    !cle.is_empty() && objets.source(cle).is_none()
}

/// Les clés des photos du document dont les octets manquent ici, chacune une fois.
pub(super) fn cles_qui_manquent(projet: &Project, objets: &Objets) -> Vec<String> {
    let mut cles: Vec<String> = projet
        .toutes_les_images()
        .flat_map(|i| i.cles_qui_voyagent())
        .filter(|c| manque(objets, c))
        .map(str::to_string)
        .collect();
    cles.sort();
    cles.dedup();
    cles
}

/// **Les clés qui ne sont que dans un rideau fermé** : une clé porte le nom de son fichier. Elles ne se demandent à personne —
/// personne d'autre ne les a —, et ne se servent à personne, même à qui les devine.
fn d_un_rideau_ferme(projet: &Project) -> HashSet<&str> {
    let cles = |ferme: bool| {
        (projet.boards.iter())
            .filter(move |b| est_d_ici(&b.id) == ferme)
            .flat_map(|b| b.les_images())
            .flat_map(|i| i.src.as_deref().into_iter().chain(i.affiche.as_deref()))
    };
    let ouvertes: HashSet<&str> = cles(false).collect();
    cles(true).filter(|c| !ouvertes.contains(c)).collect()
}

/// **Q18 — les photos qui attendent quelqu'un qui les a** (demandé : *« une fonctionnalité
/// super intéressante et visible »*) : la salle ne garde aucune photo ; tant que personne qui l'a
/// n'est là, son cadre reste gris. Collaborer le dit, avec ce qui la fera venir.
pub(super) fn en_attente(projet: &Project, objets: &Objets) -> Option<String> {
    match cles_qui_manquent(projet, objets).len() {
        0 => None,
        1 => Some("1 photo attend quelqu'un qui l'a : elle viendra dès qu'il sera là.".into()),
        n => Some(format!(
            "{n} photos attendent quelqu'un qui les a : elles viendront dès qu'il sera là."
        )),
    }
}

impl GlucoseApp {
    /// **Qui pose une photo, d'un canevas partagé** (Q18) : son cadre gris dira de qui elle attend
    /// ses octets, tant qu'ils ne sont pas là.
    pub(super) fn retenir_qui_pose(&mut self, main: &Main, corps: &Corps) {
        let (Main::Participant { marque, nom }, Corps::Geste(geste)) = (main, corps) else {
            return;
        };
        for cle in (geste.images_posees().into_iter()).flat_map(|i| i.cles_qui_voyagent()) {
            self.renderer.magasin.posee_par(cle, marque, nom);
        }
    }

    /// **Qui est là** (Q18), pour les cadres gris : un participant dont rien n'est venu depuis
    /// `SILENCE` n'y est plus. Hors partage, les cadres reprennent leur libellé.
    pub(super) fn dire_qui_est_la(&mut self) {
        match self.lancement.agents.partage.as_ref() {
            Some(cp) => {
                let la = cp.presents_par_marque().map(str::to_string).collect();
                self.renderer.magasin.presents(la);
            }
            None => self.renderer.magasin.hors_partage(),
        }
    }

    /// **Ce qui manque ici se demande**, si quelqu'un vient d'entrer — sauf à qui attend la base :
    /// il n'a rien à demander, son bonjour attend avec lui. Celui qui a ouvert le partage dit
    /// bonjour comme les autres : son réseau aussi revient.
    pub(super) fn demander_ce_qui_manque(&mut self) {
        let Some(cp) = self.lancement.agents.partage.as_mut() else {
            return;
        };
        if cp.photos.a_demander == Demander::Rien || cp.entree.attend() {
            return;
        }
        let bonjour = cp.photos.a_demander == Demander::Bonjour;
        cp.photos.a_demander = Demander::Rien;
        let mut cles = cles_qui_manquent(&self.store.project, &self.disque.objets);
        let tues = d_un_rideau_ferme(&self.store.project);
        cles.retain(|c| !tues.contains(c.as_str()));
        if bonjour || !cles.is_empty() {
            let _ = cp.photos.facteur.send(Course::Demande { cles, bonjour });
        }
    }

    /// **Une lettre qui passe, avec son demandeur** : une vidéo demandée se sert par morceaux (si
    /// l'on écrit) ; le reste suit son chemin.
    pub(super) fn une_lettre_qui_passe_de(&mut self, lettre: Lettre, de: Option<String>) {
        let (cle, depuis) = match lettre.corps {
            Corps::VideoDemande { cle, depuis } => (cle, depuis),
            Corps::VideoMorceau {
                cle,
                debut,
                total,
                octets,
                empreinte,
            } => return self.une_video_arrive(&cle, debut, total, &octets, empreinte),
            _ => return self.une_lettre_qui_passe(lettre),
        };
        let registre = self.registre(&self.disque.videos_posees);
        let Some((cp, de)) = self.lancement.agents.partage.as_ref().zip(de) else {
            return;
        };
        if cp.code.peut_ecrire() && !d_un_rideau_ferme(&self.store.project).contains(&*cle) {
            cp.photos.servir_la_video(registre, cle, depuis, de);
        }
    }

    /// **Une lettre qui passe** : des octets qu'on attendait, ou une demande — à laquelle on répond
    /// si l'on écrit ; et si c'est un bonjour, on redemande ce qui nous manque.
    pub(super) fn une_lettre_qui_passe(&mut self, lettre: Lettre) {
        match lettre.corps {
            Corps::Objet { cle, octets } => self.recevoir_la_photo(cle, octets),
            Corps::NomDePhoto { cle, nom } => self.recevoir_un_nom(&cle, &nom),
            Corps::Demande { cles, bonjour } => {
                let entieres = self.photos_entieres();
                let Some(cp) = self.lancement.agents.partage.as_mut() else {
                    return;
                };
                if cp.code.peut_ecrire() {
                    let tues = d_un_rideau_ferme(&self.store.project);
                    for cle in cles.into_iter().filter(|c| !tues.contains(c.as_str())) {
                        cp.photos.porter(cle, entieres);
                    }
                }
                if bonjour {
                    cp.photos.a_demander = cp.photos.a_demander.max(Demander::Relancer);
                    // Qui arrive ne sait pas encore sur quoi l'on se concentre (REGARD-1).
                    self.dire_mon_regard();
                }
            }
            _ => {}
        }
    }

    /// **Les octets d'une photo sont là** : au registre, scellés dans le document par le scribe,
    /// et l'échec oublié, pour que l'atelier la décode enfin.
    pub(super) fn recevoir_la_photo(&mut self, cle: String, octets: Vec<u8>) {
        if !manque(&self.disque.objets, &cle) {
            return;
        }
        self.disque
            .objets
            .poser(&cle, Source::Memoire(Arc::new(octets)));
        self.sceller_ce_qui_attend();
        self.renderer.magasin.octets_arrives(&cle);
        // Une photo arrive : ses pixels changent, pas sa donnée (fiche 281).
        self.tout_repeindre();
    }
}

#[cfg(test)]
mod tests;
