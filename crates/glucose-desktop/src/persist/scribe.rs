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

mod alleger;
mod bout;
mod depart;
mod octets;
mod poids;
mod reparer;

pub use alleger::Allege;
pub use depart::Depart;
pub use octets::Octets;
pub use reparer::{EnPlace, Reparation};

use super::objets::{Objets, Source};
use super::verrou;
use glucose_core::hash::sha256;
use glucose_core::persist::histoire::{self, nature, ouvrir::Tranche, Chaine, Geste, Saisie};
use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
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
    /// Continuer dans un autre fichier, copie exacte de celui-ci (« Enregistrer sous »).
    /// `oublier` : supprimer l'ancien une fois copié (un brouillon).
    Deplacer {
        vers: PathBuf,
        oublier: bool,
        /// Remplacer ce qui porte déjà ce nom (« Enregistrer sous », confirmé), ou le refuser
        /// (renommer le document ouvert, 🐞 119).
        ecraser: bool,
        reponse: Sender<Result<(), String>>,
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
    /// **La prochaine écriture refusée** (🐞 120), comme un disque plein : le fil continue.
    #[cfg(test)]
    Rater,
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
    /// Baissé dès qu'une écriture est refusée ([`Scribe::entier`]).
    entier: Arc<AtomicBool>,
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
        let (e, entier) = (Arc::clone(&erreur), Arc::clone(&plume.entier));
        let fil = std::thread::Builder::new()
            .name("glucose-scribe".into())
            .spawn(move || vie(plume, &recu, &objets, &e))
            .map_err(|e| format!("le fil d'écriture n'a pas pu naître : {e}"))?;
        Ok(Self {
            vers: Some(vers),
            fil: Some(fil),
            erreur,
            mise_de_cote,
            repare,
            a_reparer,
            instantane_du,
            entier,
        })
    }

    /// **Un instantané est-il dû ?** Le prendre baisse le drapeau : qui le prend le pose.
    pub fn instantane_du(&self) -> bool {
        self.instantane_du.swap(false, Ordering::Acquire)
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
        self.synchroniser_plus_tard()
            .recv()
            .map_err(|_| "le fil d'écriture s'est arrêté".to_string())?
    }

    /// **Le demande sans l'attendre** : la réponse viendra par là, quand tout ce qui a été confié
    /// jusqu'ici sera sur le disque (REVENIR-2, la borne du partage).
    pub fn synchroniser_plus_tard(&self) -> Receiver<Result<(), String>> {
        let (r, attente) = channel();
        self.envoyer(Ordre::Synchroniser(r));
        attente
    }

    /// Continue l'écriture dans `vers`, copie exacte du fichier courant.
    pub fn deplacer(&self, vers: PathBuf, oublier: bool, ecraser: bool) -> Result<(), String> {
        let (reponse, attente) = channel();
        self.envoyer(Ordre::Deplacer {
            vers,
            oublier,
            ecraser,
            reponse,
        });
        attente
            .recv()
            .map_err(|_| "le fil d'écriture s'est arrêté".to_string())?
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

    /// **Fait rater une écriture** (🐞 120), sans arrêter le fil.
    #[cfg(test)]
    pub fn faire_rater(&self) {
        self.envoyer(Ordre::Rater);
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
    /// **Le premier échec d'écriture depuis la dernière réponse** (🐞 120) : `synchroniser` promet
    /// que tout ce qui a été confié est sur le disque ; une écriture refusée en chemin — dans ce
    /// tour ou un autre — se dit donc à qui l'attend, une fois. Sans lui, le seul `fsync` répondait
    /// « fait », et la fermeture comme la duplication s'y fiaient. Un refus qui n'est pas une
    /// écriture (une image vide, une image jamais arrivée) n'en est pas un.
    rate: Option<String>,
    /// Baissé au premier geste refusé, jusqu'à la réouverture ([`Scribe::entier`]).
    entier: Arc<AtomicBool>,
}

/// **La preuve que ce qui a été confié au fichier est sur le disque.** Seul
/// [`Plume::synchroniser`] en fabrique une, et toucher au fichier d'une saisie la demande :
/// effacer un texte en cours avant que sa validation soit écrite ne se compile pas. Aucune
/// épreuve ne saurait le voir — il y faudrait une coupure de courant à la microseconde.
struct Synchronise(());

/// Ce qu'un tour du scribe doit faire une fois ses entrées sur le disque.
#[derive(Default)]
struct Tour {
    attentes: Vec<Sender<Result<(), String>>>,
    /// La dernière demande de saisie du tour, accrochée au point où elle est arrivée.
    saisie: Option<Option<(Chaine, Saisie)>>,
}

fn vie(
    mut plume: Plume,
    recu: &Receiver<Ordre>,
    objets: &Arc<Objets>,
    erreur: &Mutex<Option<String>>,
) {
    while let Ok(premier) = recu.recv() {
        let mut tour = Tour::default();
        let mut ordre = Some(premier);
        while let Some(o) = ordre.take() {
            if let Err(e) = plume.traiter(o, objets, &mut tour) {
                signaler(erreur, &e);
            }
            ordre = recu.try_recv().ok();
        }
        let fin = plume.synchroniser();
        if let Err(e) = &fin {
            signaler(erreur, e);
        }
        // La saisie après la synchronisation, et seulement si elle a réussi : une validation
        // est sur le disque avant que le texte qu'elle remplace ne s'efface.
        if let (Ok(jeton), Some(s)) = (&fin, tour.saisie.take()) {
            if let Err(e) = plume.garder(s, jeton) {
                signaler(erreur, &e);
            }
        }
        let fin = match fin {
            Ok(_) if tour.attentes.is_empty() => Ok(()),
            Ok(_) => plume.rate.take().map_or(Ok(()), Err),
            Err(e) => Err(e),
        };
        for r in tour.attentes {
            let _ = r.send(fin.clone());
        }
    }
    let _ = plume.fichier.sync_data();
}

fn signaler(erreur: &Mutex<Option<String>>, e: &str) {
    if let Ok(mut place) = erreur.lock() {
        *place = Some(e.to_string());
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
            poids: poids::Poids::new(depart.depuis, depart.taille, instantane_du),
            rate: None,
            entier: Arc::new(AtomicBool::new(true)),
        })
    }

    fn traiter(&mut self, ordre: Ordre, objets: &Objets, tour: &mut Tour) -> Result<(), String> {
        match ordre {
            Ordre::Entree { nature, contenu } => self.entree_ou_trou(nature, &contenu),
            Ordre::Geste(g) => self.entree_ou_trou(nature::GESTE, &histoire::contenu_geste(&g)),
            Ordre::Sceller { cle, octets } => self.sceller(&cle, octets, objets),
            Ordre::Synchroniser(r) => {
                tour.attentes.push(r);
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
            Ordre::Saisie(s) => {
                tour.saisie = Some(s.map(|s| (self.dernier_geste, s)));
                Ok(())
            }
            Ordre::Deplacer {
                vers,
                oublier,
                ecraser,
                reponse,
            } => {
                let fait = self.deplacer(vers, (oublier, ecraser), objets);
                let _ = reponse.send(fait.clone());
                fait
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
            Ordre::Rater => {
                bout::RATER.set(true);
                Ok(())
            }
        }
    }

    fn entree(&mut self, nature: u8, contenu: &[u8]) -> Result<(), String> {
        self.dire_le_schema(histoire::schema_de_l_entree(nature, contenu))?;
        let e = self.chaine.encadrer(nature, contenu);
        self.ajouter(&[&e])?;
        if nature == nature::GESTE {
            self.dernier_geste = self.chaine;
        }
        self.poids.compter(nature, contenu.len());
        Ok(())
    }

    /// **🐞 97 : avant une entrée qu'une version encore en usage ne saurait pas lire**, l'en-tête
    /// dit son schéma, et le dit sur le disque avant qu'elle s'y écrive : toute version d'avant
    /// refuse alors le fichier au lieu d'en rejouer une partie et d'écrire cet état ancien comme
    /// le présent. Un arrêt entre les deux laisse un en-tête qui en dit trop : un refus de plus,
    /// jamais une perte.
    fn dire_le_schema(&mut self, schema: Option<u16>) -> Result<(), String> {
        let au_moins = glucose_core::persist::SCHEMA_ECRIT_AU_MOINS;
        let Some(schema) = schema.filter(|&s| s > au_moins && s > self.schema_dit) else {
            return Ok(());
        };
        let dire = |e: std::io::Error| format!("{} : {e}", self.chemin.display());
        let octets = glucose_core::persist::container::entete_du_schema(schema);
        self.fichier.seek(SeekFrom::Start(8)).map_err(dire)?;
        self.fichier.write_all(&octets).map_err(dire)?;
        self.fichier.sync_data().map_err(dire)?;
        self.schema_dit = schema;
        self.a_relever = false;
        Ok(())
    }

    /// Ajoute ces morceaux à la suite du fichier.
    fn sceller(&mut self, cle: &str, octets: Octets, objets: &Objets) -> Result<(), String> {
        let octets = octets::lire_les_octets(cle, octets)?;
        // Zéro octet n'est jamais une image : sceller le vide, c'est perdre l'image sans le
        // dire (COLLER-2). L'erreur se dit, et l'image reste à sceller.
        if octets.is_empty() {
            return Err(format!("image non incorporée, {cle} : aucun octet"));
        }
        let empreinte = sha256(&octets);
        let tranche = match self.objets.get(&empreinte) {
            Some(t) => *t,
            None => {
                let entete = self
                    .chaine
                    .entete_d_objet(&empreinte, octets.len() as u64)
                    .map_err(|e| e.to_string())?;
                let debut = self.fin + entete.len() as u64;
                self.ajouter(&[&entete, &octets])?;
                let t = Tranche {
                    offset: debut,
                    longueur: octets.len() as u64,
                };
                self.objets.insert(empreinte, t);
                t
            }
        };
        let lien = self
            .chaine
            .encadrer(nature::LIEN, &histoire::contenu_lien(cle, &empreinte));
        self.ajouter(&[&lien])?;
        objets.poser(
            cle,
            Source::Tranche {
                empreinte,
                offset: tranche.offset,
                longueur: tranche.longueur,
            },
        );
        Ok(())
    }

    fn synchroniser(&mut self) -> Result<Synchronise, String> {
        self.fichier
            .sync_data()
            .map(|()| Synchronise(()))
            .map_err(|e| e.to_string())
    }

    fn deplacer(
        &mut self,
        vers: PathBuf,
        (oublier, ecraser): (bool, bool),
        objets: &Objets,
    ) -> Result<(), String> {
        let jeton = self.synchroniser()?;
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
        // refuse dans le geste même, par la loi de la copie (🐞 116, 119).
        let copie = match ecraser {
            true => super::atomic::copier_d_un_bloc(&self.chemin, &vers),
            false => {
                super::atomic::copier_sous_un_nom_libre(&self.chemin, [vers.clone()]).map(drop)
            }
        };
        copie.map_err(|e| verrou::dire(&vers, &e))?;
        let nouveau = verrou::ouvrir_seul(&mut OpenOptions::new(), &vers)?;
        let ancien = std::mem::replace(&mut self.chemin, vers);
        self.fichier = nouveau;
        objets.porter(Some(self.chemin.clone()));
        if oublier {
            // Le brouillon a fini son travail : il vit désormais sous son vrai nom.
            let _ = std::fs::remove_file(ancien);
        }
        // La saisie suit le document : elle se nomme d'après lui.
        let saisie = self.saisie.take();
        let _ = self.garder(None, &jeton);
        self.fichier_de_saisie = chemin_de_saisie(&self.saisies, &self.chemin);
        match saisie {
            Some(s) => self.garder(Some(s), &jeton),
            None => Ok(()),
        }
    }

    /// Écrit la saisie, ou l'efface. Posée d'un bloc ([`super::atomic`]) : le fichier d'une
    /// saisie est toujours entier — l'ancienne ou la nouvelle, jamais un mélange.
    fn garder(&mut self, s: Option<(Chaine, Saisie)>, _: &Synchronise) -> Result<(), String> {
        let f = &self.fichier_de_saisie;
        let dire = |e: std::io::Error| format!("texte en cours, {} : {e}", f.display());
        let Some((point, mut saisie)) = s else {
            self.saisie = None;
            return match std::fs::remove_file(f) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(dire(e)),
                _ => Ok(()),
            };
        };
        saisie.document = self.chemin.to_string_lossy().into_owned();
        std::fs::create_dir_all(&self.saisies).map_err(dire)?;
        super::atomic::ecrire_d_un_bloc(f, &histoire::saisie::ecrire(point, &saisie))
            .map_err(dire)?;
        self.saisie = Some((point, saisie));
        Ok(())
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

/// Le fichier de la saisie d'un document : nommé par l'empreinte de son chemin, dans le
/// dossier des saisies. Un document n'en a qu'un, qu'il retrouve en s'ouvrant.
pub fn chemin_de_saisie(dossier: &Path, document: &Path) -> PathBuf {
    let canonique = std::fs::canonicalize(document).unwrap_or_else(|_| document.to_path_buf());
    let e = sha256(canonique.as_os_str().as_encoded_bytes());
    let nom: String = e[..8].iter().map(|o| format!("{o:02x}")).collect();
    dossier.join(format!("{nom}.saisie"))
}
