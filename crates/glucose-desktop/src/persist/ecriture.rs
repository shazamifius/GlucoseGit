//! **L'écriture du document** : ce que le fil qui dessine confie au scribe, et quand.
//!
//! # Chaque geste s'écrit
//!
//! Le journal du noyau garde dans sa file de sortie chaque transaction appliquée au document
//! (JRN-5). À chaque image, [`Ecriture::consigner`] la vide : chaque transaction devient un
//! **geste** confié au scribe. Enregistrer n'est plus une action : c'est ce qui arrive,
//! toujours, pendant qu'on travaille — comme Glucose Tauri, qui réécrivait son fichier une
//! seconde et demie après chaque changement, mais au coût du geste et non du document.
//!
//! # Quand écrire un instantané — sans seuil
//!
//! Rouvrir un document rejoue ce qui suit son dernier instantané. Un instantané s'écrit donc
//! quand les gestes écrits depuis **pèsent autant que lui** : rejouer ne coûte alors jamais
//! plus que relire un instantané, et l'histoire ne grossit que d'un facteur borné. C'est la
//! règle qu'Automerge applique à ses morceaux incrémentaux ; aucun nombre n'est choisi.
//! Ce poids, le scribe le tient ([`super::scribe`]) : c'est lui qui encode chaque geste, et le fil
//! qui dessine ne calcule rien de ce qui s'écrit (fiche 326).
//!
//! # Les images à sceller
//!
//! Une image qui entre dans le document porte une clé : le chemin du fichier qu'on a déposé,
//! ou un nom pour ce qui n'a pas de fichier — une image collée, un document de Tauri. Tant que
//! ses octets ne sont pas dans le document, elle est confiée au scribe ([`super::scribe`]),
//! **avant** le geste qui la pose. Une image collée confie la promesse de ses octets : le
//! scribe les attend là, dans la file (COLLER-3). Plus rien n'attend qu'un fichier paraisse.
//!
//! # Le texte en cours de frappe
//!
//! Ce qu'une carte en édition contient se confie au scribe à chaque changement
//! ([`Ecriture::saisir`]) ; il le garde à côté du document jusqu'à ce que la saisie devienne
//! un geste. Rouvrir le document le retrouve ([`Ecriture::reprendre`]).
//!
//! # Qui a fait chaque geste, et ce qu'on en écrit (MAIN-1, NOTE-1 — fiche 108)
//!
//! Chaque geste porte la main qui l'a fait : l'humain signe de l'identifiant de ce lancement,
//! un agent de l'identifiant tiré de son nom, déclaré une fois par document avant son premier
//! geste. Un écrit s'attache à un geste par son rang ([`Ecriture::noter`]) : la Time Machine
//! devient le socle de l'IA de Glucose (demande du 12/11/2026).

mod ajuste;
mod arrivee;
pub mod attente;
mod fichier;
mod muet;
pub mod noms;
mod reparer;
mod retenue;
mod sceller;
pub mod trace;

use super::frappe::illisible::{relire, Illisible};
use super::objets::Objets;
use super::scribe::{chemin_de_saisie, Depart, Ordre, Scribe};
use glucose_core::miroir_disque::{reste_dehors, tableaux_du_disque};
use glucose_core::persist::histoire::{self, nature, Genre, Jalon, Ouvert, Saisie, Vue};
use glucose_core::persist::histoire::{Auteur, Note, NoteVisee, Retrait};
use glucose_core::store::journal::{Ecrit, Main};
use glucose_core::text::Selection;
use glucose_core::types::{NomsDesPhotos, Project};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Le document en train de s'écrire.
pub struct Ecriture {
    scribe: Scribe,
    /// Le fichier qui reçoit l'histoire : celui de l'utilisateur, ou un brouillon.
    pub chemin: PathBuf,
    /// Vrai pour un document qui n'a pas encore de nom : son fichier est un brouillon, dans le
    /// dossier de l'application, et « Enregistrer » lui en donnera un.
    pub brouillon: bool,
    /// Qui écrit : un identifiant par lancement — l'humain (MAIN-1).
    auteur: u64,
    /// Les auteurs que ce fichier déclare déjà (MAIN-1).
    declares: HashSet<u64>,
    /// Le rang du dernier geste de chaque auteur : ce qu'un écrit commente par défaut (NOTE-1).
    derniers: HashMap<u64, usize>,
    /// Les clés confiées au scribe et pas encore revenues scellées.
    confiees: HashSet<String>,
    /// Le texte en cours de frappe confié au scribe — ce que son fichier garde. `None` : il
    /// n'y en a pas.
    saisie: Option<Saisie>,
    /// Combien de gestes le fichier porte, et après combien le dernier jalon a été posé : un
    /// `Ctrl+S` sans rien de nouveau depuis n'en pose pas un de plus.
    gestes: usize,
    dernier_jalon: Option<usize>,
    /// **L'histoire déjà relue** (fiche 183) : la Time Machine et les IA la relisent à chaque
    /// appel ; elle se prolonge des seules entrées écrites depuis. Elle meurt avec l'écriture :
    /// un autre fichier, une autre écriture.
    histoire: Option<Arc<Ouvert>>,
    /// Le nom de chaque geste partagé écrit pendant ce lancement, et son rang (fiche 269).
    noms: noms::Noms,
    /// Les pas d'une saisie, pas encore écrits (fiche 326).
    retenue: Option<retenue::Retenue>,
    /// Les gestes écrits que la réglette de la Time Machine ne compte pas encore.
    a_noter: usize,
    /// L'état affiché à l'ouverture, quand il diffère du fichier ([`ajuste`]).
    ajuste: Option<Vec<u8>>,
    /// Où l'on regardait, la dernière fois que ce lancement l'a écrit.
    vue_ecrite: Option<Vue>,
    /// La largeur des rideaux que ce fichier dit déjà.
    largeurs_ecrites: histoire::Largeurs,
    /// Les noms de photos que le fichier dit déjà.
    noms_ecrits: NomsDesPhotos,
    /// Les origines de mots que le fichier dit déjà, par l'empreinte de ces mots.
    origines_ecrites: HashSet<u64>,
    /// De quoi reconnaître ce document, et jusqu'où il va ([`trace`]).
    trace: trace::Trace,
    tenu: Option<fichier::Tenu>,
    /// La frappe trouvée à l'ouverture, qui ne se lit pas : à dire (🐞 454).
    pub frappe_illisible: Option<Illisible>,
}

impl Ecriture {
    /// Continue l'histoire d'un document qu'on vient d'ouvrir. Échoue si le fichier ne
    /// s'ouvre pas en écriture — lecture seule, disque retiré, document tenu ailleurs.
    ///
    /// Rend aussi le texte qu'un arrêt a laissé en cours de frappe dans ce document, s'il
    /// vaut encore : aucun geste ne l'a suivi. Celui qui ne vaut plus s'effacera.
    pub fn reprendre(
        ouvert: &Ouvert,
        chemin: PathBuf,
        objets: &Arc<Objets>,
        (saisies, reparer_seul): (&Path, bool),
    ) -> Result<(Self, Option<Saisie>), String> {
        let depart = Depart {
            chemin: chemin.clone(),
            base: None,
            fin: ouvert.fin,
            chaine: ouvert.chaine,
            version: ouvert.version_du_conteneur,
            schema_dit: ouvert.schema_de_l_entete,
            objets: ouvert.objets.iter().map(|(e, t)| (*e, *t)).collect(),
            dernier_geste: ouvert.dernier_geste,
            saisies: saisies.to_path_buf(),
            depuis: ouvert.octets_depuis_l_instantane,
            taille: ouvert.taille_de_l_instantane,
            en_tetes: ouvert.en_tetes_refaits.clone(),
            reparer_seul,
        };
        let fichier = chemin_de_saisie(saisies, &chemin);
        let (lue, illisible) = match relire(&fichier, saisies) {
            Ok(lue) => (lue, None),
            Err(illisible) => (None, Some(illisible)),
        };
        let mut e = Self::avec(
            Scribe::commencer(depart, Arc::clone(objets))?,
            chemin,
            false,
            trace::Trace::de(ouvert),
        );
        e.frappe_illisible = illisible;
        e.gestes = ouvert.gestes.len();
        e.dernier_jalon = ouvert.jalons.last().map(|(apres, _)| *apres);
        e.declares = ouvert.auteurs.keys().copied().collect();
        e.largeurs_ecrites.clone_from(&ouvert.largeurs);
        e.noms_ecrits.clone_from(&ouvert.noms);
        e.origines_ecrites = ouvert.provenances.apprises().map(|o| o.mots).collect();
        e.derniers = (ouvert.gestes.iter().enumerate())
            .map(|(rang, g)| (g.auteur, rang))
            .collect();
        // Une saisie qui ne vaut plus est à effacer dès qu'aucune autre ne l'occupe : un geste
        // l'a suivie, et pendant qu'on tape seule la validation écrit — son texte est dans
        // l'histoire.
        e.saisie = lue.as_ref().map(|(_, s)| s.clone());
        let rendue = lue
            .filter(|(point, _)| *point == ouvert.dernier_geste)
            .map(|(_, s)| s);
        Ok((e, rendue))
    }

    /// Commence un fichier neuf, dont la base est l'état `depart` du document.
    pub fn nouvelle(
        chemin: PathBuf,
        depart: &Project,
        brouillon: bool,
        objets: &Arc<Objets>,
        instant: i64,
        saisies: &Path,
    ) -> Result<Self, String> {
        #[cfg(test)]
        super::scribe::chute::tomber_a(super::scribe::chute::Lieu::Base);
        let base =
            glucose_core::persist::encode(depart, &glucose_core::types::AssetStore::new(), instant);
        let taille = glucose_core::persist::encode_document(depart).len() as u64;
        let d = Depart::neuf(chemin.clone(), base, saisies.to_path_buf(), taille)?;
        Ok(Self::avec(
            Scribe::commencer(d, Arc::clone(objets))?,
            chemin,
            brouillon,
            trace::Trace::neuve(instant),
        ))
    }

    fn avec(scribe: Scribe, chemin: PathBuf, brouillon: bool, trace: trace::Trace) -> Self {
        let tenu = Some(fichier::Tenu::de(&scribe, &chemin));
        Self {
            scribe,
            chemin,
            brouillon,
            auteur: auteur_de_ce_lancement(),
            declares: HashSet::new(),
            derniers: HashMap::new(),
            confiees: HashSet::new(),
            saisie: None,
            gestes: 0,
            dernier_jalon: None,
            histoire: None,
            noms: noms::Noms::default(),
            retenue: None,
            a_noter: 0,
            ajuste: None,
            vue_ecrite: None,
            largeurs_ecrites: histoire::Largeurs::new(),
            noms_ecrits: NomsDesPhotos::default(),
            origines_ecrites: HashSet::new(),
            trace,
            tenu,
            frappe_illisible: None,
        }
    }

    /// La carte en édition — `(annotation, texte, sélection)` sur ce tableau — ou `None`
    /// quand aucune ne l'est. Ne dérange le scribe que si quelque chose a changé : le texte,
    /// ou seulement le curseur — c'est là qu'on reprendra.
    pub fn saisir(&mut self, tableau: &str, en_cours: Option<(&str, &str, Selection)>) {
        let pareille = match (&self.saisie, en_cours) {
            (None, None) => true,
            (Some(s), Some((annotation, texte, selection))) => {
                s.texte == texte
                    && s.selection == selection
                    && s.annotation == annotation
                    && s.tableau == tableau
            }
            _ => false,
        };
        if pareille {
            return;
        }
        self.saisie = en_cours.map(|(annotation, texte, selection)| Saisie {
            document: String::new(),
            tableau: tableau.to_string(),
            annotation: annotation.to_string(),
            texte: texte.to_string(),
            selection,
        });
        self.scribe.envoyer(Ordre::Saisie(self.saisie.clone()));
    }

    /// Confie au scribe les transactions appliquées depuis la dernière fois, et scelle les
    /// images qui entrent. Les pas d'une saisie sont retenus tant qu'elle dure (`en_saisie`) :
    /// ils s'écriront en un geste ([`retenue`]). Rend le rang du geste qui portera chacune.
    pub fn consigner(
        &mut self,
        ecrits: Vec<Ecrit>,
        projet: &Project,
        objets: &Objets,
        instant: i64,
        en_saisie: bool,
    ) -> Vec<usize> {
        let disque = tableaux_du_disque(projet);
        let mut rangs = Vec::with_capacity(ecrits.len());
        for ecrit in ecrits {
            for (board, img) in ecrit.transaction.images_posees_et_ou() {
                if !reste_dehors(&disque, board, img) {
                    self.sceller(img, objets);
                }
                self.sceller_l_affiche(img, objets);
            }
            rangs.push(self.confier(ecrit, instant));
        }
        if !en_saisie {
            self.liberer();
        }
        rangs
    }

    /// **Pose l'instantané que le scribe dit dû** — à chaque image : le scribe pèse les gestes
    /// sur son fil, et le dit après coup (fiche 326). Un geste encore ouvert a déjà changé
    /// `projet` sans être écrit : l'instantané le compterait deux fois au rejeu (la graine
    /// 7548). Il attend la fin du geste — le drapeau reste levé jusque-là.
    ///
    /// **Il attend aussi les pas retenus d'une saisie** (🐞 136, fiche 370) : chaque pas se ferme,
    /// mais l'instantané les libérerait, et la saisie s'écrirait en deux gestes. Le journal ne
    /// grandit pas pendant ce temps — les pas restent en mémoire, le texte en cours va au fichier
    /// de saisie ; tout autre geste écrit les libère d'abord, et l'instantané passe alors.
    pub fn instantane_s_il_est_du(&mut self, projet: &Project, geste_ouvert: bool) {
        if !geste_ouvert && self.retenue.is_none() && self.scribe.instantane_du() {
            self.instantane(projet);
        }
    }

    /// Pose un instantané de l'état courant, tout de suite.
    pub fn instantane(&mut self, projet: &Project) {
        // Il contient déjà ce que les pas retenus ont changé : ils s'écrivent avant lui.
        self.liberer();
        self.ajuste = None;
        let contenu = histoire::contenu_instantane(projet);
        self.envoyer(nature::INSTANTANE, contenu);
    }

    /// **L'identifiant dont cette main signe** (MAIN-1) : celui du lancement pour l'humain ; pour
    /// un agent ou un participant (CLIENT-1), le sien, déclaré une fois par fichier, avant son
    /// premier geste.
    fn signer(&mut self, main: &Main) -> u64 {
        let Some(auteur) = Auteur::d_une_main(main) else {
            return self.auteur;
        };
        if self.declares.insert(auteur.id) {
            self.envoyer(nature::AUTEUR, histoire::contenu_auteur(&auteur));
        }
        auteur.id
    }

    /// L'identifiant de cette main, sans rien écrire.
    fn identifiant(&self, main: &Main) -> u64 {
        Auteur::d_une_main(main).map_or(self.auteur, |a| a.id)
    }

    /// **Attache un écrit à un geste** (NOTE-1) : celui de rang `geste`, ou le dernier que cette
    /// main a fait. Rend le rang commenté ; refuse un geste qui n'existe pas, et un écrit vide —
    /// sans rien écrire.
    pub fn noter(
        &mut self,
        main: &Main,
        (geste, texte): (Option<usize>, &str),
        instant: i64,
    ) -> Result<usize, String> {
        if texte.trim().is_empty() {
            return Err("un écrit vide ne dit rien".to_string());
        }
        let rang = match geste {
            Some(rang) if rang < self.gestes => rang,
            Some(rang) => {
                return Err(format!(
                    "le geste {rang} n'existe pas : l'histoire en compte {}",
                    self.gestes
                ))
            }
            None => *self
                .derniers
                .get(&self.identifiant(main))
                .ok_or("tu n'as encore fait aucun geste dans ce document : donne son rang")?,
        };
        let auteur = self.signer(main);
        let note = Note {
            instant,
            auteur,
            geste: rang as u64,
            texte: texte.to_string(),
            sujets: Vec::new(),
        };
        self.envoyer(nature::NOTE, histoire::contenu_note(&note));
        Ok(rang)
    }

    /// **Retire un écrit de ce que les IA relisent, ou l'y remet** (RETRAIT-1, fiche 153) : une
    /// entrée de plus — l'écrit, lui, reste dans l'histoire.
    pub fn retirer(&self, note: NoteVisee, retire: bool, instant: i64) {
        let r = Retrait {
            instant,
            note,
            retire,
        };
        self.envoyer(nature::RETRAIT, histoire::contenu_retrait(&r));
    }

    /// **Écrit une rectification** (RECTIF-1, fiche 110) : signée de l'IA de Glucose — déclarée
    /// une fois par fichier, comme un agent —, attachée au geste de rang `geste`, ou au dernier du
    /// document (suivre une flèche n'est pas un geste : l'écrit dit où en était le document), et
    /// nommant les nœuds dont elle parle. Rien dans un document sans geste.
    pub fn rectifier(
        &mut self,
        geste: Option<usize>,
        (sujets, texte): (&[String], &str),
        instant: i64,
    ) {
        let Some(rang) = geste.or(self.gestes.checked_sub(1)) else {
            return;
        };
        if !self.retenir_la_note(rang, (sujets, texte)) {
            return;
        }
        let ia = Auteur::de_glucose();
        if self.declares.insert(ia.id) {
            self.envoyer(nature::AUTEUR, histoire::contenu_auteur(&ia));
        }
        let note = Note {
            instant,
            auteur: ia.id,
            geste: rang as u64,
            texte: texte.to_string(),
            sujets: sujets.to_vec(),
        };
        self.envoyer(nature::NOTE, histoire::contenu_note(&note));
    }

    fn envoyer(&self, nature: u8, contenu: Vec<u8>) {
        self.scribe.envoyer(Ordre::Entree { nature, contenu });
    }

    /// Pose un jalon, écrit la vue, et attend que tout soit sur le disque.
    ///
    /// Un `Ctrl+S` qui suit un jalon sans qu'aucun geste les sépare n'en pose pas un second :
    /// quatre « Enregistré » au même geste ne disent rien de plus qu'un seul. Il attend
    /// seulement que tout soit sur le disque.
    pub fn jalon(
        &mut self,
        projet: &Project,
        genre: Genre,
        libelle: &str,
        instant: i64,
    ) -> Result<(), String> {
        self.liberer();
        if genre == Genre::Enregistrement && self.dernier_jalon == Some(self.gestes) {
            return self.scribe.enregistrer();
        }
        self.dernier_jalon = Some(self.gestes);
        self.vue(projet);
        let contenu = histoire::contenu_jalon(&Jalon {
            instant,
            genre,
            libelle: libelle.to_string(),
        });
        self.envoyer(nature::JALON, contenu);
        self.scribe.enregistrer()
    }

    /// Écrit où l'on regarde : tableau actif, caméras, signets. Toujours, en fermant : cette entrée
    /// confirme aussi le dernier geste — sans rien après lui, un geste abîmé passerait pour une fin
    /// déchirée, et s'oublierait (fiche 328).
    pub fn vue(&mut self, projet: &Project) {
        let vue = Vue::de(projet);
        self.envoyer(nature::VUE, histoire::contenu_vue(&vue));
        self.vue_ecrite = Some(vue);
    }

    /// D'où l'on regarde, dès la naissance du fichier. Son départ date d'avant le premier regard : arrêté sans fermer,
    /// Glucose rouvrirait à l'origine du tableau, le haut du premier texte derrière la barre.
    pub fn premier_regard(&mut self, store: &glucose_core::store::Store) {
        self.vue(&store.project);
        self.largeurs(&store.largeurs_des_rideaux);
    }

    /// La même, si elle a changé depuis la dernière écrite : passer dix fois derrière une autre
    /// application n'allonge pas le fichier (🐞 266).
    pub fn vue_si_elle_a_change(&mut self, projet: &Project) {
        if self.vue_ecrite.as_ref() != Some(&Vue::de(projet)) {
            self.vue(projet);
        }
    }

    /// Écrit la largeur des rideaux, si le fichier en dit une autre.
    pub fn largeurs(&mut self, largeurs: &histoire::Largeurs) {
        if self.largeurs_ecrites != *largeurs {
            self.envoyer(nature::LARGEURS, histoire::contenu_largeurs(largeurs));
            self.largeurs_ecrites.clone_from(largeurs);
        }
    }

    /// Continue dans `vers`, copie exacte du fichier courant — en remplaçant ce qui y est, ou en
    /// le refusant (`ecraser`, 🐞 119). Un brouillon est oublié. Rend l'ancien fichier, si son nom est encore le nôtre.
    pub fn deplacer(&mut self, vers: PathBuf, ecraser: bool) -> Result<Option<PathBuf>, String> {
        let ancien = (self.scribe).deplacer(vers.clone(), self.brouillon, ecraser)?;
        self.chemin = vers;
        self.brouillon = false;
        Ok(ancien)
    }

    /// Un changement fait-il tomber Glucose à chaque essai ? (🐞 286)
    pub fn un_changement_ne_s_ecrit_pas(&self) -> bool {
        self.scribe.un_changement_ne_s_ecrit_pas()
    }

    pub fn synchroniser(&self) -> Result<(), String> {
        self.scribe.synchroniser()
    }

    /// Les textes que le disque refuse ne valent pas qu'on les attende : rien n'en reste, ni en file, ni à l'abri.
    pub fn oublier_les_textes(&self) {
        self.scribe.envoyer(Ordre::OublierLesTextes);
    }

    /// **Alléger le fichier** (fiche 331), sans l'attendre. L'histoire relue s'oublie : la
    /// prochaine lecture attend le scribe, puis relit le fichier neuf.
    pub fn alleger(&mut self) -> std::sync::mpsc::Receiver<Result<super::scribe::Allege, String>> {
        self.liberer();
        self.histoire = None;
        self.scribe.alleger()
    }

    /// **L'histoire du fichier, tout ce que le scribe a écrit compris** (fiche 183) : celle déjà
    /// relue, prolongée de ce qui s'est écrit depuis — ou relue entière la première fois, et
    /// quand la prolonger échoue ou bute sur une fin qui ne suit pas la chaîne (ce qu'une
    /// écriture qui ne fait qu'ajouter ne laisse jamais).
    pub fn histoire(&mut self) -> Option<Arc<Ouvert>> {
        self.liberer();
        self.scribe.textes_ecrits().ok()?;
        let fichier = std::fs::File::open(&self.chemin).ok()?;
        let mut r = std::io::BufReader::new(fichier);
        let prolongee = self.histoire.take().and_then(|mut o| {
            histoire::prolonger(&mut r, Arc::make_mut(&mut o)).ok()?;
            (o.fin_ignoree == 0).then_some(o)
        });
        let o = match prolongee {
            Some(o) => o,
            None => Arc::new(histoire::ouvrir(&mut r).ok()?),
        };
        self.histoire = Some(Arc::clone(&o));
        Some(o)
    }

    /// Le même, sans l'attendre : la réponse viendra par là.
    pub fn synchroniser_plus_tard(&self) -> std::sync::mpsc::Receiver<Result<(), String>> {
        self.scribe.synchroniser_plus_tard()
    }

    /// **Les épreuves seules** : retient le scribe jusqu'à ce que le rendu parte.
    #[cfg(test)]
    pub fn retenir(&self) -> std::sync::mpsc::Sender<()> {
        self.scribe.retenir()
    }

    /// **Confie ce fichier au scribe**, sans rien poser : l'épreuve le fait attendre où elle veut.
    #[cfg(test)]
    pub fn confier_un_fichier(&self, cle: &str, fichier: &Path) {
        self.scribe.envoyer(Ordre::Sceller {
            cle: cle.to_string(),
            octets: super::scribe::Octets::Chemin(fichier.to_path_buf()),
        });
    }

    /// **Les épreuves seules** : fait tomber le scribe à cet endroit, tant de fois (🐞 286).
    #[cfg(test)]
    pub fn faire_tomber(&self, ici: super::scribe::chute::Lieu, fois: usize) {
        self.scribe.faire_tomber(ici, fois);
    }

    /// **Les épreuves seules** : demande à continuer ailleurs, sans l'attendre.
    #[cfg(test)]
    pub fn demenager_plus_tard(
        &self,
        vers: PathBuf,
    ) -> std::sync::mpsc::Receiver<Result<Option<PathBuf>, String>> {
        let (reponse, attente) = std::sync::mpsc::channel();
        self.scribe.envoyer(Ordre::Deplacer {
            vers,
            oublier: false,
            ecraser: true,
            reponse,
        });
        attente
    }

    /// **Les épreuves seules** : ne laisse que cette place sur le disque (🐞 120, 278).
    #[cfg(test)]
    pub fn laisser_la_place(&self, octets: Option<usize>) {
        self.scribe.laisser_la_place(octets);
    }

    /// **Combien d'écritures attendent un disque qui refuse** (🐞 278) : rien n'est enregistré tant qu'il y en a.
    pub fn en_attente(&self) -> usize {
        self.scribe.en_attente()
    }

    /// Et si elles survivraient à Glucose, gardées sur un autre disque.
    pub fn a_l_abri(&self) -> bool {
        self.scribe.a_l_abri()
    }

    /// **Les épreuves seules** : une poussée n'accepte que ce poids (🐞 278).
    #[cfg(test)]
    pub fn pousser_au_plus(&self, octets: Option<u64>) {
        self.scribe.pousser_au_plus(octets);
    }

    /// L'erreur d'écriture survenue depuis la dernière fois, que l'utilisateur doit lire.
    pub fn prendre_l_erreur(&self) -> Option<String> {
        self.scribe.prendre_l_erreur()
    }

    /// Où la fin ignorée du fichier a été mise de côté à l'ouverture (FIN-1).
    pub fn mise_de_cote(&self) -> Option<&Path> {
        self.scribe.mise_de_cote()
    }

    /// Où le fichier abîmé a été rangé avant la réparation de ses en-têtes (fiche 330).
    pub fn repare(&self) -> Option<&Path> {
        self.scribe.repare()
    }

    /// Oublie ce document : attend le scribe, puis efface le brouillon s'il en est un — et
    /// le texte qu'on y tapait.
    pub fn abandonner(self) {
        let (chemin, brouillon) = (self.chemin.clone(), self.brouillon);
        self.scribe.envoyer(match brouillon {
            true => Ordre::Abandonner,
            false => Ordre::Saisie(None),
        });
        drop(self);
        if brouillon {
            let _ = std::fs::remove_file(chemin);
        }
    }
}

/// Un identifiant par lancement : l'instant et le processus, mêlés. Il ne distingue
/// aujourd'hui qu'une main de l'autre dans une même histoire ; le co-working en demandera un
/// par installation (fiche 36, phase 5).
fn auteur_de_ce_lancement() -> u64 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let mut x = nanos ^ (u64::from(std::process::id()) << 32) ^ 0x9E37_79B9_7F4A_7C15;
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^ (x >> 33)
}

/// **Un nom de brouillon neuf**, dans ce dossier : l'instant, le programme, et le rang du
/// brouillon dans ce programme — deux documents nés dans la même milliseconde ne partagent
/// jamais un fichier, ni donc une histoire (le singe l'a vu, fiche 230 § 4).
pub fn nouveau_brouillon(dossier: &Path, instant: i64) -> PathBuf {
    static RANG: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let rang = RANG.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    dossier.join(format!(
        "{instant}-{}-{rang}.{}",
        std::process::id(),
        glucose_core::persist::FILE_EXTENSION
    ))
}

#[cfg(test)]
#[test]
fn brouillon_deux_documents_de_la_meme_milliseconde_ont_deux_fichiers() {
    let d = Path::new("brouillons");
    assert_ne!(nouveau_brouillon(d, 7), nouveau_brouillon(d, 7));
}
