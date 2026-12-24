//! **Le scribe** : le fil qui écrit l'histoire du document sur le disque.
//!
//! Le fil qui dessine ne touche jamais au disque pour enregistrer (charte, règle de la
//! cascade) : il confie au scribe des entrées déjà encodées, et continue. Le scribe les ajoute
//! à la suite du fichier, dans l'ordre reçu.
//!
//! # Quand le disque est synchronisé — sans constante
//!
//! Le scribe dort tant que rien n'arrive. Réveillé, il écrit tout ce qui attend, puis
//! synchronise le fichier (`sync_data`), puis se rendort. Pendant qu'il synchronise, ce qui
//! arrive s'accumule, et s'écrira d'un bloc au tour suivant. La fréquence des
//! synchronisations suit donc **la vitesse du disque** : chaque geste sur un disque rapide,
//! par paquets sur un disque lent. Aucune période n'est choisie (Redis en choisit une : une
//! seconde).
//!
//! # Sceller une image
//!
//! Une image qui arrive dans le document vient d'un fichier qu'on a déposé, d'un autre
//! document, ou d'octets sans fichier — une image collée, que l'atelier encode et **promet**
//! (COLLER-3). Le scribe lit ses octets — ou les attend, à leur place dans sa file —, calcule
//! leur empreinte (15 ms pour 4,7 Mo : jamais sur le fil qui dessine), ajoute un **objet** si
//! ces octets ne sont pas déjà dans le fichier, puis un **lien** de sa clé vers l'empreinte,
//! et pose la tranche dans le registre des [`Objets`]. Dès lors l'image ne dépend plus de rien.
//!
//! # Garder le texte en cours de frappe
//!
//! Le texte d'une carte en édition n'est pas encore un geste ([`histoire::saisie`]). Le scribe
//! le garde dans un petit fichier à côté, **après** avoir synchronisé les entrées qui le
//! précèdent, et l'accroche à la chaîne après le dernier geste qu'il a écrit. Passant par la
//! même file que les gestes, l'ordre est celui du travail : la validation s'écrit, se
//! synchronise, et alors seulement le fichier de la saisie s'efface.
//!
//! Le fichier du document s'ouvre pour y écrire **seul** ([`super::verrou`]).

pub(crate) mod abri;
mod alleger;
mod bout;
mod depart;
mod frappe;
mod octets;
mod poids;
mod refus;
mod remplace;
mod reparer;

pub use alleger::Allege;
#[cfg(test)]
pub use bout::essais_au_bout;
pub use depart::Depart;
pub use frappe::chemin_de_saisie;
pub use octets::Octets;
pub use refus::brancher;
use refus::{Attente, Venu};
pub use reparer::{EnPlace, Reparation};

use super::objets::Objets;
use super::verrou;
use glucose_core::persist::histoire::{ouvrir::Tranche, Chaine, Geste, Saisie};
use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

/// Ce qu'on demande au scribe.
pub enum Ordre {
    /// Une entrée déjà encodée : vue, jalon, instantané, note.
    Entree {
        nature: u8,
        contenu: Vec<u8>,
    },
    /// L'état ajusté à l'ouverture (🐞 239) : un instantané que les gestes suivants supposent. Lui ne s'abandonne pas.
    Ajuste(Vec<u8>),
    /// Un geste, que le scribe encode : sa différence ne se calcule jamais sur le fil qui
    /// dessine (fiche 326).
    Geste(Geste),
    /// Mettre les octets d'une image dans le document, sous cette clé.
    Sceller {
        cle: String,
        octets: Octets,
    },
    /// Répondre quand tout ce qui précède est sur le disque.
    Synchroniser(Sender<Result<(), String>>),
    /// Le même, et il l'a demandé (`Ctrl+S`) : ce document doit avoir un fichier à son nom (🐞 281).
    Enregistrer(Sender<Result<(), String>>),
    /// Le même, sans attendre les images : l'histoire se lit sans elles (🐞 278).
    Textes(Sender<Result<(), String>>),
    /// Ce brouillon s'efface : rien de lui n'attend plus.
    Abandonner,
    /// Les textes en file ne valent rien : l'endroit où l'on regardait, refusé en fermant.
    OublierLesTextes,
    /// Continuer dans un autre fichier, copie exacte de celui-ci (« Enregistrer sous »).
    /// `oublier` : supprimer l'ancien une fois copié (un brouillon).
    Deplacer {
        vers: PathBuf,
        oublier: bool,
        /// Remplacer ce qui porte déjà ce nom (« Enregistrer sous », confirmé), ou le refuser
        /// (renommer le document ouvert, 🐞 119).
        ecraser: bool,
        /// L'ancien fichier, si son nom est encore le nôtre ; sinon, il n'est plus à nous de l'effacer (🐞 281).
        reponse: Sender<Result<Option<PathBuf>, String>>,
    },
    /// Récrire le fichier à côté, comparer, le remplacer (fiche 331).
    Alleger(Sender<Result<Allege, String>>),
    /// Réparer les en-têtes qui attendent sa réponse (fiche 334) ; remettre des octets réparés.
    Reparer(Sender<Result<Reparation, String>>),
    Recrire(EnPlace),
    /// Garder ce texte en cours de frappe, ou l'oublier (`None`). Le document qu'il porte est
    /// posé par le scribe, qui sait où il écrit.
    Saisie(Option<Saisie>),
    /// **Les épreuves seules** : attendre qu'on relâche le scribe — de quoi faire perdre à
    /// coup sûr une course contre lui (DOCUMENTS-2).
    #[cfg(test)]
    Retenir(std::sync::mpsc::Receiver<()>),
    /// **Le fil tombe** (🐞 115) : ce qui l'attend apprend qu'il s'est arrêté.
    #[cfg(test)]
    Tomber,
    /// **Le disque n'a plus que cette place** (🐞 120, 278), ou de nouveau bien assez : le fil continue.
    #[cfg(test)]
    Place(Option<usize>),
    /// **Une poussée n'accepte que ce poids** : un dossier réseau plein.
    #[cfg(test)]
    Poussee(Option<u64>),
}

/// La poignée du fil d'écriture. Le lâcher attend que tout soit écrit et synchronisé.
pub struct Scribe {
    vers: Option<Sender<Ordre>>,
    fil: Option<JoinHandle<()>>,
    /// La dernière erreur d'écriture, que le fil qui dessine doit dire.
    erreur: Arc<Mutex<Option<String>>>,
    /// Où la fin ignorée du fichier a été mise de côté avant d'être recouverte (FIN-1).
    mise_de_cote: Option<PathBuf>,
    /// Où le fichier abîmé a été rangé avant que ses en-têtes soient réparés (fiche 330).
    repare: Option<PathBuf>,
    /// Combien d'en-têtes attendaient sa réponse à l'ouverture (fiche 334).
    a_reparer: usize,
    /// Levé quand les gestes écrits depuis le dernier instantané pèsent autant que lui.
    instantane_du: Arc<AtomicBool>,
    /// Combien d'écritures le disque a refusées et n'a pas encore reprises ([`refus`]), et si un autre les a ([`abri`]).
    attente: Arc<AtomicUsize>,
    a_l_abri: Arc<AtomicBool>,
    /// Un autre programme a pris le nom de ce fichier ([`remplace`]).
    pris: Arc<AtomicBool>,
}

impl Scribe {
    /// Ouvre le fichier — ou le crée avec sa base — **ici**, puis lance le fil.
    ///
    /// Ouvrir sur le fil qui appelle, et non sur celui du scribe, est ce qui rend l'échec
    /// honnête : un chemin impossible, un fichier en lecture seule se disent avant que le
    /// moindre geste ait été confié. Confiés à un fil déjà mort, ils seraient perdus pour tout
    /// fichier suivant. La base d'un document neuf ne pèse que son document (quelques
    /// kilo-octets) : l'écrire ici ne coûte rien de visible.
    pub fn commencer(depart: Depart, objets: Arc<Objets>) -> Result<Self, String> {
        let instantane_du = Arc::new(AtomicBool::new(depart.depuis >= depart.taille));
        let mut plume = Plume::ouvrir(depart, Arc::clone(&instantane_du))?;
        let mise_de_cote = plume.mise_de_cote.take();
        let repare = plume.repare.take();
        let a_reparer = plume.a_reparer.len();
        objets.porter(Some(plume.chemin.clone()));
        let (vers, recu) = channel();
        let erreur = Arc::new(Mutex::new(None));
        let attente = Arc::new(AtomicUsize::new(0));
        let a_l_abri = Arc::new(AtomicBool::new(true));
        let pris = Arc::clone(&plume.pris);
        let (e, a, b) = (
            Arc::clone(&erreur),
            Arc::clone(&attente),
            Arc::clone(&a_l_abri),
        );
        let fil = std::thread::Builder::new()
            .name("glucose-scribe".into())
            .spawn(move || vie(plume, &recu, &objets, (&e, &a, &b)))
            .map_err(|e| format!("le fil d'écriture n'a pas pu naître : {e}"))?;
        Ok(Self {
            vers: Some(vers),
            fil: Some(fil),
            erreur,
            mise_de_cote,
            repare,
            a_reparer,
            instantane_du,
            attente,
            a_l_abri,
            pris,
        })
    }

    /// **Un instantané est-il dû ?** Le prendre baisse le drapeau : qui le prend le pose.
    pub fn instantane_du(&self) -> bool {
        self.instantane_du.swap(false, Ordering::Acquire)
    }

    /// **Combien d'écritures attendent le disque** : rien n'est tout à fait enregistré tant qu'il y en a (🐞 278).
    pub fn en_attente(&self) -> usize {
        self.attente.load(Ordering::Acquire)
    }

    /// Un autre programme a-t-il remplacé ou effacé le fichier où l'on écrit ? ([`remplace`])
    pub fn son_nom_est_pris(&self) -> bool {
        self.pris.load(Ordering::Acquire)
    }

    /// Ce qui attend survivrait-il à Glucose ? ([`abri`])
    pub fn a_l_abri(&self) -> bool {
        self.a_l_abri.load(Ordering::Acquire)
    }

    /// Où la fin ignorée du fichier a été mise de côté à l'ouverture, s'il en avait une.
    pub fn mise_de_cote(&self) -> Option<&Path> {
        self.mise_de_cote.as_deref()
    }

    /// Où le fichier abîmé a été rangé avant la réparation de ses en-têtes, s'il en avait.
    pub fn repare(&self) -> Option<&Path> {
        self.repare.as_deref()
    }

    /// Combien d'en-têtes abîmés attendaient sa réponse à l'ouverture (fiche 334).
    pub fn a_reparer(&self) -> usize {
        self.a_reparer
    }

    /// **Réparer, maintenant qu'il a dit oui** (fiche 334), sans l'attendre.
    pub fn reparer(&self) -> Receiver<Result<Reparation, String>> {
        let (reponse, attente) = channel();
        self.envoyer(Ordre::Reparer(reponse));
        attente
    }

    pub fn envoyer(&self, ordre: Ordre) {
        if let Some(v) = &self.vers {
            // Un fil tombé a déjà laissé son erreur : l'envoi raté n'a rien de plus à dire.
            let _ = v.send(ordre);
        }
    }

    /// Attend que tout ce qui a été confié soit sur le disque.
    pub fn synchroniser(&self) -> Result<(), String> {
        self.repondre(self.synchroniser_plus_tard())
    }

    /// **Il a demandé d'enregistrer** : le même, et le fichier doit encore porter son nom.
    pub fn enregistrer(&self) -> Result<(), String> {
        let (r, attente) = channel();
        self.envoyer(Ordre::Enregistrer(r));
        self.repondre(attente)
    }

    /// Attend que toute l'histoire y soit ; une image trop grosse pour la place peut attendre encore.
    pub fn textes_ecrits(&self) -> Result<(), String> {
        let (r, attente) = channel();
        self.envoyer(Ordre::Textes(r));
        self.repondre(attente)
    }

    /// Sa réponse — ou rien, s'il est tombé : ce qui l'attendait n'est alors promis nulle part (🐞 280).
    fn repondre<T>(&self, attente: Receiver<Result<T, String>>) -> Result<T, String> {
        attente.recv().map_err(|_| {
            self.a_l_abri.store(false, Ordering::Release);
            "le fil d'écriture s'est arrêté".to_string()
        })?
    }

    /// **Le demande sans l'attendre** : la réponse viendra par là, quand tout ce qui a été confié
    /// jusqu'ici sera sur le disque (REVENIR-2, la borne du partage).
    pub fn synchroniser_plus_tard(&self) -> Receiver<Result<(), String>> {
        let (r, attente) = channel();
        self.envoyer(Ordre::Synchroniser(r));
        attente
    }

    /// Continue l'écriture dans `vers`, copie exacte du fichier courant ; rend l'ancien, si son nom est encore le nôtre.
    pub fn deplacer(
        &self,
        vers: PathBuf,
        oublier: bool,
        ecraser: bool,
    ) -> Result<Option<PathBuf>, String> {
        let (reponse, attente) = channel();
        self.envoyer(Ordre::Deplacer {
            vers,
            oublier,
            ecraser,
            reponse,
        });
        self.repondre(attente)
    }

    /// **Alléger le fichier** (fiche 331), sans l'attendre : la réponse viendra par là. Les
    /// gestes confiés d'ici là s'écriront dans le fichier neuf.
    pub fn alleger(&self) -> Receiver<Result<Allege, String>> {
        let (reponse, attente) = channel();
        self.envoyer(Ordre::Alleger(reponse));
        attente
    }

    /// **Les épreuves seules** : le scribe s'arrête ici jusqu'à ce que le rendu parte.
    #[cfg(test)]
    pub fn retenir(&self) -> Sender<()> {
        let (relache, attente) = channel();
        self.envoyer(Ordre::Retenir(attente));
        relache
    }

    /// **Fait tomber le fil d'écriture** (🐞 115) : la synchronisation suivante échoue.
    #[cfg(test)]
    pub fn faire_tomber(&self) {
        self.envoyer(Ordre::Tomber);
    }

    /// **Ne laisse que cette place sur le disque** (🐞 120, 278), sans arrêter le fil ; `None` : il se vide.
    #[cfg(test)]
    pub fn laisser_la_place(&self, octets: Option<usize>) {
        self.envoyer(Ordre::Place(octets));
    }

    /// **N'accepte de pousser que ce poids à la fois**, en épreuve.
    #[cfg(test)]
    pub fn pousser_au_plus(&self, octets: Option<u64>) {
        self.envoyer(Ordre::Poussee(octets));
    }

    /// L'erreur d'écriture survenue depuis le dernier appel, s'il y en a une.
    pub fn prendre_l_erreur(&self) -> Option<String> {
        self.erreur.lock().ok()?.take()
    }
}

impl Drop for Scribe {
    fn drop(&mut self) {
        // Lâcher l'envoyeur réveille le fil une dernière fois : il écrit ce qui reste,
        // synchronise, et s'arrête.
        self.vers = None;
        if let Some(fil) = self.fil.take() {
            let _ = fil.join();
        }
    }
}

/// L'état du fil d'écriture.
struct Plume {
    chemin: PathBuf,
    fichier: File,
    fin: u64,
    chaine: Chaine,
    /// Vrai tant que l'en-tête dit encore « version 2 » : il passe à 3 avant la première
    /// entrée, pour qu'une build plus ancienne refuse le fichier au lieu d'en montrer une
    /// base périmée.
    a_relever: bool,
    /// Le plus haut schéma que l'en-tête dit écrit dans le fichier (🐞 97).
    schema_dit: u16,
    objets: HashMap<[u8; 32], Tranche>,
    dernier_geste: Chaine,
    saisies: PathBuf,
    /// Le fichier de la saisie de ce document, et ce qu'il garde.
    fichier_de_saisie: PathBuf,
    saisie: Option<(Chaine, Saisie)>,
    /// Où la fin ignorée a été mise de côté à l'ouverture — rendu par [`Scribe::commencer`].
    mise_de_cote: Option<PathBuf>,
    /// Où le fichier abîmé a été rangé avant la réparation de ses en-têtes — rendu de même.
    repare: Option<PathBuf>,
    /// Les en-têtes qui attendent sa réponse pour être réparés (fiche 334).
    a_reparer: Vec<glucose_core::persist::histoire::EnTeteRefait>,
    poids: poids::Poids,
    /// **Ce que le disque a refusé, et ce qui n'est pas encore poussé** ([`refus`]) : vide, le fichier a tout.
    attente: Attente,
    poussee_ratee: bool,
    abri: abri::Abri,
    /// Quelque chose de nous s'est écrit ici depuis l'ouverture : regarder ne fait rien craindre ([`remplace`]).
    ecrit: bool,
    pris: Arc<AtomicBool>,
}

/// **La preuve que ce qui a été confié au fichier est sur le disque.** Seul
/// [`Plume::synchroniser`] en fabrique une, et toucher au fichier d'une saisie la demande :
/// effacer un texte en cours avant que sa validation soit écrite ne se compile pas. Aucune
/// épreuve ne saurait le voir — il y faudrait une coupure de courant à la microseconde.
struct Synchronise(());

/// Ceux qui attendent la fin d'un tour, et s'il leur faut aussi les images.
type Attentes = Vec<(Sender<Result<(), String>>, bool)>;

fn vie(
    mut plume: Plume,
    recu: &Receiver<Ordre>,
    objets: &Arc<Objets>,
    (erreur, attente, a_l_abri): (&Mutex<Option<String>>, &AtomicUsize, &AtomicBool),
) {
    loop {
        let mut ordre = match plume.attendre(recu) {
            Venu::Ordre(o) => Some(o),
            Venu::Rien => None,
            Venu::Fin => break,
        };
        let mut attentes = Attentes::new();
        while let Some(o) = ordre.take() {
            if let Err(e) = plume.traiter(o, objets, &mut attentes) {
                signaler(erreur, &e);
            }
            ordre = recu.try_recv().ok();
        }
        // Il demande si tout y est : ce qui pèse se réessaie maintenant.
        let maintenant = attentes.iter().any(|(_, tout)| *tout);
        let lourd = maintenant || plume.attente.c_est_l_heure();
        let textes = plume.finir_le_tour(objets, |e| signaler(erreur, e), maintenant);
        let (combien, abri) = (plume.attente.combien(), plume.s_abriter(lourd));
        let change = a_l_abri.swap(abri, Ordering::Release) != abri;
        if attente.swap(combien, Ordering::Release) != combien || change {
            refus::reveiller();
        }
        let tout = plume.attente.tout();
        for (r, les_images_aussi) in attentes {
            let _ = r.send(if les_images_aussi { &tout } else { &textes }.clone());
        }
    }
    // Une dernière chance, avant que Glucose ne se ferme.
    let _ = plume.finir_le_tour(objets, |_| {}, true);
    plume.s_abriter(true);
}

/// La dernière nouvelle du disque, que le fil qui dessine dira.
fn signaler(erreur: &Mutex<Option<String>>, e: &str) {
    if let Ok(mut place) = erreur.lock() {
        *place = Some(match place.take() {
            Some(d_avant) if d_avant != e => format!("{d_avant} ; {e}"),
            _ => e.to_string(),
        });
    }
}

impl Plume {
    fn ouvrir(depart: Depart, instantane_du: Arc<AtomicBool>) -> Result<Self, String> {
        let dire = |e: std::io::Error| verrou::dire(&depart.chemin, &e);
        let mut fichier = match &depart.base {
            Some(base) => {
                // Aucun dossier n'est créé ici : un chemin choisi par l'utilisateur existe, et
                // enregistrer ne doit jamais en inventer un. Seul le dossier des brouillons,
                // qui appartient à l'application, se crée — par qui l'y met.
                //
                // Le fichier qu'on remplace n'est jamais ouvert pour être vidé : la base
                // s'écrit à côté, se pousse sur le disque, puis prend sa place (SAUVER-1). Le
                // document d'hier reste entier jusqu'à ce que le nouveau le soit. Sous Windows,
                // prendre la place d'un fichier qu'une autre fenêtre tient est refusé ; ailleurs,
                // rien ne l'empêcherait, d'où la question posée d'abord.
                #[cfg(not(windows))]
                if depart.chemin.exists() && verrou::tenu_ailleurs(&depart.chemin) {
                    return Err(verrou::deja_tenu(&depart.chemin));
                }
                super::atomic::ecrire_d_un_bloc(&depart.chemin, base).map_err(dire)?;
                abri::oublier(&chemin_de_saisie(&depart.saisies, &depart.chemin));
                verrou::ouvrir_seul(&mut OpenOptions::new(), &depart.chemin)?
            }
            None => verrou::ouvrir_seul(&mut OpenOptions::new(), &depart.chemin)?,
        };
        // Réparé d'abord : la copie rangée garde le fichier entier, fin comprise (fiche 330) —
        // sauf s'il faut d'abord sa réponse (fiche 334) : ils attendent.
        let (seuls, a_reparer) = match depart.reparer_seul {
            true => (depart.en_tetes.as_slice(), Vec::new()),
            false => (&[][..], depart.en_tetes.clone()),
        };
        let repare = super::recuperation::refaire_les_en_tetes(
            &mut fichier,
            &depart.chemin,
            seuls,
            &depart.saisies,
        )
        .map_err(|e| format!("son en-tête abîmé n'a pas pu être réparé ({e})"))?;
        let mise_de_cote = recouvrir_la_fin(&mut fichier, &depart)?;
        let sur = bout::Point {
            fin: depart.fin,
            chaine: depart.chaine,
            dernier_geste: depart.dernier_geste,
            a_relever: depart.version < glucose_core::persist::container::CONTAINER_VERSION,
            schema_dit: depart.schema_dit,
            poids: poids::Compte::de(depart.depuis, depart.taille),
        };
        Ok(Self {
            a_relever: depart.version < glucose_core::persist::container::CONTAINER_VERSION,
            schema_dit: depart.schema_dit,
            fichier_de_saisie: chemin_de_saisie(&depart.saisies, &depart.chemin),
            chemin: depart.chemin,
            fichier,
            fin: depart.fin,
            chaine: depart.chaine,
            objets: depart.objets,
            dernier_geste: depart.dernier_geste,
            saisies: depart.saisies,
            saisie: None,
            mise_de_cote,
            repare,
            a_reparer,
            poids: poids::Poids::new(sur.poids, instantane_du),
            attente: Attente::nouvelle(sur),
            poussee_ratee: false,
            abri: abri::Abri::default(),
            ecrit: false,
            pris: Arc::default(),
        })
    }

    fn traiter(
        &mut self,
        ordre: Ordre,
        objets: &Objets,
        attentes: &mut Attentes,
    ) -> Result<(), String> {
        match ordre {
            ordre @ (Ordre::Entree { .. }
            | Ordre::Ajuste(_)
            | Ordre::Geste(_)
            | Ordre::Sceller { .. }
            | Ordre::Saisie(_)) => self.a_la_suite(ordre),
            Ordre::Synchroniser(r) => {
                attentes.push((r, true));
                Ok(())
            }
            Ordre::Enregistrer(r) => {
                self.ecrit = true;
                attentes.push((r, true));
                Ok(())
            }
            Ordre::Textes(r) => {
                attentes.push((r, false));
                Ok(())
            }
            Ordre::Abandonner => {
                self.abandonner();
                Ok(())
            }
            Ordre::OublierLesTextes => {
                self.attente.textes.clear();
                self.attente.changee = true;
                Ok(())
            }
            Ordre::Alleger(reponse) => {
                let _ = reponse.send(self.alleger(objets));
                Ok(())
            }
            Ordre::Reparer(reponse) => {
                let _ = reponse.send(self.reparer());
                Ok(())
            }
            Ordre::Recrire(octets) => self.recrire(&octets),
            Ordre::Deplacer {
                vers,
                oublier,
                ecraser,
                reponse,
            } => {
                let fait = self.deplacer(vers, ecraser, objets);
                // Le brouillon a fini son travail : il vit désormais sous son vrai nom, copié entier. Ce que son disque
                // refusait part dans le nouveau, à la fin de ce tour (🐞 278).
                if let (Ok(Some(ancien)), true) = (&fait, oublier) {
                    let _ = std::fs::remove_file(ancien);
                }
                let _ = reponse.send(fait.clone());
                fait.map(drop)
            }
            #[cfg(test)]
            Ordre::Retenir(relache) => {
                let _ = relache.recv();
                Ok(())
            }
            #[cfg(test)]
            Ordre::Tomber => {
                std::panic::resume_unwind(Box::new("le fil d'écriture tombe (épreuve)"))
            }
            #[cfg(test)]
            Ordre::Place(octets) => {
                crate::persist::pousser::INCONNUE.set(octets == Some(bout::INCONNUE));
                bout::PLACE.set(octets);
                Ok(())
            }
            #[cfg(test)]
            Ordre::Poussee(octets) => {
                bout::POUSSEE.set(octets);
                Ok(())
            }
        }
    }
    /// **Continue dans une copie de ce fichier** ; rend l'ancien, si son nom est encore le nôtre. Ce qui attend un disque qui
    /// refuse n'y est pas encore : il reste en file, et partira dans le nouveau.
    fn deplacer(
        &mut self,
        vers: PathBuf,
        ecraser: bool,
        objets: &Objets,
    ) -> Result<Option<PathBuf>, String> {
        // La place revenue à l'instant, ce qui attendait entre dans la copie.
        self.ecrire_les_textes();
        let _ = self.synchroniser();
        self.montrer_les_scellees(objets);
        // Hors de Windows, renommer par-dessus un document qu'un autre écrit réussirait : il
        // écrirait ensuite dans un fichier que plus personne ne voit.
        #[cfg(not(windows))]
        if vers.exists() && verrou::tenu_ailleurs(&vers) {
            return Err(verrou::deja_tenu(&vers));
        }
        // La copie entière, poussée sur le disque, puis à sa place : un « Enregistrer sous »
        // interrompu — une coupure de courant comprise — ne laisse jamais sous ce nom un
        // fichier à moitié copié, ni ne retire celui qu'il remplace (SAUVER-1). La copie
        // était renommée **avant** d'être poussée sur le disque. Sans écraser, le nom pris se
        // refuse dans le geste même, par la loi de la copie (🐞 116, 119). **On copie ce qu'on tient,
        // jamais ce que le nom désigne** : il peut être le fichier d'un autre (🐞 281).
        let encore_a_nous = self.son_nom_est_a_lui();
        let verser = |temp: &Path| self.verser(temp);
        let copie = match ecraser {
            true => super::atomic::poser_d_un_bloc(&vers, verser),
            false => super::atomic::poser_sous_un_nom_libre([vers.clone()], verser).map(drop),
        };
        copie.map_err(|e| verrou::dire(&vers, &e))?;
        let nouveau = verrou::ouvrir_seul(&mut OpenOptions::new(), &vers)?;
        let ancien = std::mem::replace(&mut self.chemin, vers);
        self.fichier = nouveau;
        objets.porter(Some(self.chemin.clone()));
        self.la_frappe_suit();
        Ok(encore_a_nous.then_some(ancien))
    }
}

/// **Recouvre ce qui ne suit pas la chaîne** — une fin déchirée par un plantage, ou toute une
/// histoire qu'une entrée abîmée a coupée — après l'avoir mis de côté ([`super::recuperation`]).
/// Rend où, s'il y avait quelque chose. Une copie qui échoue refuse la troncature : le fichier
/// reste tel quel, et le document s'ouvre sans s'écrire sur place.
fn recouvrir_la_fin(fichier: &mut File, depart: &Depart) -> Result<Option<PathBuf>, String> {
    let dire = |e: std::io::Error| verrou::dire(&depart.chemin, &e);
    let taille = fichier.metadata().map_err(dire)?.len();
    if taille <= depart.fin {
        return Ok(None);
    }
    let cote = super::recuperation::mettre_de_cote(
        fichier,
        &depart.chemin,
        (depart.fin, taille),
        &depart.saisies,
    )
    .map_err(|e| format!("sa fin interrompue n'a pas pu être mise de côté ({e})"))?;
    fichier.set_len(depart.fin).map_err(dire)?;
    Ok(Some(cote))
}
