//! Journal d'éditions — l'undo coûte la taille de la modification, jamais celle du document.
//!
//! # Pourquoi ce module existe
//!
//! Le mécanisme d'origine (`push_undo`, aujourd'hui disparu) empilait un clone complet du
//! [`Project`] avant chaque mutation, depuis 34 points d'appel. Mesuré au banc `bench_store`,
//! allocateur compteur à l'appui :
//!
//! | nœuds | une mutation | pile pleine (200 niveaux) |
//! |------:|-------------:|--------------------------:|
//! | 1 000 | 0,28 ms | 95 Mo |
//! | 100 000 | 38,16 ms | 9,5 Go |
//! | 1 000 000 | 333,49 ms | 95 Go |
//!
//! Déplacer une carte d'un pixel dans un document de 100 000 nœuds coûtait donc près de
//! quatre fois le budget d'une frame entière.
//!
//! # La loi de coût (JRN-1)
//!
//! Pour un geste touchant `k` éléments dans un document de `n` nœuds :
//!
//! ```text
//!     T(n, k) = α + β·k        avec        ∂T/∂n = 0
//! ```
//!
//! Le coût d'une modification est la taille de la modification. Il ne dépend **pas** de la
//! taille du document. C'est la loi L3 de l'architecture cible, rendue exécutable : le banc
//! mesure le rapport `T(10⁶) / T(10³)`, qui valait 1191 et doit tendre vers 1.
//!
//! # Le principe : un emplacement, deux états
//!
//! Insérer, supprimer et modifier ne sont pas trois opérations mais une seule, vue sous trois
//! angles. Un [`Slot`] désigne une case d'une liste et porte ce qu'elle contenait **avant** et
//! ce qu'elle contient **après** :
//!
//! | Geste | `before` | `after` |
//! |---|---|---|
//! | insertion | `None` | `Some(v)` |
//! | suppression | `Some(v)` | `None` |
//! | modification | `Some(a)` | `Some(b)` |
//!
//! Défaire, c'est échanger les deux. Il n'y a donc **ni drapeau, ni variante d'opération, ni
//! branche de code par geste** : la sémantique émerge de la présence des valeurs, et `undo` et
//! `redo` sont la même fonction appelée dans l'autre sens.
//!
//! # Invariants
//!
//! - **JRN-1** — le coût d'une entrée est proportionnel aux éléments touchés, jamais à `n`.
//! - **JRN-2** — les index d'un [`Slot`] sont valides au moment où l'entrée est défaite. La
//!   pile étant strictement LIFO, l'état de la liste au moment du `undo` est exactement celui
//!   qui suivait l'édition enregistrée. Toute édition hors pile (chargement d'un projet,
//!   compaction) **vide le journal** plutôt que de tenter de le réécrire.
//! - **JRN-3** — une transaction est atomique : elle se défait entièrement ou pas du tout, et
//!   ses éditions se défont dans l'ordre inverse de leur enregistrement.
//! - **JRN-6** (fiche 199) — une case se vérifie **par son identifiant** ([`Case`]) avant
//!   d'être retirée ou remplacée : un rang qui ne tient plus l'élément nommé (un fichier abîmé,
//!   une édition hors du journal) fait échouer la transaction, au lieu de retirer le mauvais
//!   nœud sans rien dire.
//! - **JRN-5** — toute transaction **appliquée** au document — validée, défaite ou refaite —
//!   passe par la file de sortie ([`Journal::prendre_les_ecrits`]), dans l'ordre où elle a été
//!   appliquée. C'est tout ce que l'histoire du disque écrit (`persist::histoire`) : rejouer
//!   cette file depuis l'état de départ redonne le document, et rien d'autre ne le modifie.
//! - **MAIN-1** (fiche 108) — chaque transaction de la file porte **la main qui l'a faite**
//!   ([`Main`]) : l'humain, ou un agent sous le nom que son client se donne. L'histoire signe
//!   ainsi chaque geste, et une IA qui la relit sait qui a fait quoi (demande du 12/11/2026 :
//!   tout le système d'IA repose sur la Time Machine). Défaire le geste d'un agent est un geste
//!   de l'humain.
//! - **CLIENT-1** (fiche 117) — sur un canevas partagé, la pile d'annulation n'est plus celle-ci :
//!   les gestes des autres s'intercalent, et ses rangs ne vaudraient plus rien (JRN-2). Chacun défait
//!   **ses** gestes, par le nom (`store::participation`) ; le journal n'y tient que la file de sortie,
//!   où chaque geste de ce Glucose est marqué pour partir ([`Ecrit::part`]).

use crate::types::Project;
use std::collections::HashSet;

/// Profondeur maximale de la pile d'annulation, en **nombre de gestes** (fiche 09 § 2.1).
///
/// Ce chiffre borne l'histoire, pas les octets : un geste pèse ce qu'il touche (JRN-1), donc
/// une pile pleine pèse la somme des gestes et **jamais la taille du document**. C'est la
/// garantie que le mécanisme par clichés ne pouvait pas tenir — 200 clichés d'un document de
/// 10⁶ nœuds réclamaient 95 Go — et c'est elle que vérifie
/// `test_une_pile_pleine_ne_pese_pas_la_taille_du_document`.
///
/// Y ajouter un second plafond, en octets celui-là, serait une constante arbitraire de plus,
/// et ferait mentir la première : la profondeur annoncée à l'utilisateur cesserait d'être
/// 200. Pour remonter au-delà, la fiche prévoit les jalons durables sur disque.
pub const UNDO_DEPTH: usize = 200;

/// Une valeur remplacée d'un bloc : un champ scalaire, ou une liste entière.
///
/// Même forme que [`Slot`] — un avant, un après, et défaire c'est échanger les deux — mais
/// sans index, parce qu'il n'y a qu'une seule case. Renommer un board ne doit pas coûter le
/// clone du board ; c'est ce que cette forme évite.
#[derive(Debug, Clone, PartialEq)]
pub struct Whole<T> {
    pub before: T,
    pub after: T,
}

impl<T> Whole<T> {
    pub fn new(before: T, after: T) -> Self {
        Self { before, after }
    }

    fn flip(&mut self) {
        std::mem::swap(&mut self.before, &mut self.after);
    }

    fn is_noop(&self) -> bool
    where
        T: PartialEq,
    {
        self.before == self.after
    }
}

mod difference;
pub(in crate::store) use difference::difference;
pub mod edit;
mod slot;
pub use slot::{Case, Slot};
mod effets;
mod en_mots;
pub use effets::{Effet, Touche};
mod fondre;
pub mod fusion;
pub mod fusion_projet;
mod mains;
pub mod par_propriete;
pub mod partage;
mod partir;
mod pas;
pub use pas::{Etiquette, Placeur};
mod nommer;
pub mod noms_morts;
pub(in crate::store) mod portes_ouvertes;
mod provenance;
pub mod reste_ici;
pub(in crate::store) mod rideaux_par_id;
mod signataires;
mod suivre;
pub use provenance::{suivre_l_ecriture, Origine, Provenance, Provenances, HUMAIN};
pub(crate) use signataires::Signer;
pub use suivre::Suivi;

pub use edit::{Bouts, Edit};
pub use mains::{
    adresse_verifiee, nom_d_un_programme_d_ici, signer_d_internet, suivre_les_mains,
    vient_d_internet, Ecrit, Main,
};

/// Un geste de l'utilisateur, atomique du point de vue de l'annulation (JRN-3).
///
/// Un glisser de cinq secondes, une frappe de paragraphe ou une suppression multiple sont
/// **une** transaction : un seul Ctrl+Z les défait. C'est la contrepartie exacte de
/// `begin_live_edit` / `end_live_edit`, mais payée au poids du geste et non du document.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Transaction {
    pub edits: Vec<Edit>,
}

/// Une image qu'un geste écrit : son tableau, ce qu'elle y était avant, ce qu'elle devient.
pub type ImageChangee<'a> = (
    &'a str,
    Option<&'a crate::types::BoardImage>,
    &'a crate::types::BoardImage,
);

impl Transaction {
    pub fn is_empty(&self) -> bool {
        self.edits.is_empty()
    }

    pub fn push(&mut self, edit: Edit) {
        self.edits.push(edit);
    }

    /// Les images que ce geste **pose** dans le document — celles dont il écrit l'« après » :
    /// une image ajoutée ou changée, et les images d'un tableau rétabli. C'est ce qu'il faut
    /// savoir pour mettre leurs octets dans le fichier (HISTOIRE-1).
    pub fn images_posees(&self) -> Vec<&crate::types::BoardImage> {
        self.images_posees_et_ou()
            .into_iter()
            .map(|(_, i)| i)
            .collect()
    }

    /// Les mêmes, chacune avec le tableau où elle se pose : une photo d'un miroir du disque ne se
    /// scelle pas (DISQUE-1, [`crate::miroir_disque::tableaux_du_disque`]).
    pub fn images_posees_et_ou(&self) -> Vec<(&str, &crate::types::BoardImage)> {
        (self.images_changees().into_iter())
            .map(|(board, _, img)| (board, img))
            .collect()
    }

    /// Les mêmes encore, chacune avec ce qu'elle était sur ce tableau avant le geste — rien, si le
    /// geste l'y pose : une image qui arrive ne se confond pas avec une image qu'on déplace.
    pub fn images_changees(&self) -> Vec<ImageChangee<'_>> {
        images_changees(&self.edits)
    }

    /// Somme des poids — la taille du geste, au sens de JRN-1.
    pub fn weight(&self) -> usize {
        self.edits.iter().map(Edit::weight).sum()
    }

    /// Inverse la transaction sur place : chaque édition est retournée, et leur ordre aussi.
    ///
    /// L'inversion de l'ordre n'est pas cosmétique. Supprimer les éléments 2 puis 5 doit se
    /// défaire en réinsérant 5 puis 2 : dans l'autre sens, la réinsertion de 2 décalerait la
    /// case 5 avant qu'on y touche.
    fn invert(&mut self) {
        self.edits.reverse();
        for edit in &mut self.edits {
            edit.flip();
        }
    }

    /// La transaction qui défait celle-ci : chaque édition retournée, dans l'ordre inverse.
    pub fn inverse(mut self) -> Self {
        self.invert();
        self
    }

    /// Applique la transaction au projet, **entière ou pas du tout** (JRN-3) : à la première
    /// édition impossible, celles déjà écrites se défont, de la dernière à la première, et rien
    /// n'a changé. Rend `false` alors. Défaire ce qu'on vient d'écrire ne peut pas manquer sa
    /// case : la liste est exactement celle que l'édition a laissée (JRN-2).
    ///
    /// Ouverte au reste du noyau pour **rejouer** l'histoire écrite sur le disque
    /// (`persist::histoire`), qui n'est rien d'autre que la suite des transactions appliquées
    /// au document, dans l'ordre.
    #[must_use = "un refus se lit : ce qui n'a pas pu s'appliquer serait perdu sans un mot"]
    pub(crate) fn apply(&self, project: &mut Project) -> bool {
        let Some(manquee) = self.edits.iter().position(|edit| !edit.apply(project)) else {
            return true;
        };
        for edit in self.edits[..manquee].iter().rev() {
            let mut retour = edit.clone();
            retour.flip();
            let defaite = retour.apply(project);
            debug_assert!(defaite, "défaire ce qu'on vient d'écrire a manqué sa case");
        }
        false
    }
}

/// Les images que ces éditions posent ou changent ([`Transaction::images_changees`]).
pub(crate) fn images_changees(edits: &[Edit]) -> Vec<ImageChangee<'_>> {
    let mut out = Vec::new();
    for e in edits {
        match e {
            Edit::Image { board, slot } => {
                let avant = slot.before.as_deref();
                out.extend(slot.after.as_deref().map(|i| (board.as_str(), avant, i)));
            }
            Edit::Board { slot } => {
                let avant: std::collections::HashMap<&str, _> = (slot.before.iter())
                    .flat_map(|b| b.images.iter().map(|i| (i.id.as_str(), i)))
                    .collect();
                if let Some(b) = slot.after.as_deref() {
                    out.extend(
                        (b.images.iter())
                            .map(|i| (b.id.as_str(), avant.get(i.id.as_str()).copied(), i)),
                    );
                }
            }
            _ => {}
        }
    }
    out
}

/// La pile d'annulation : deux piles de gestes, et un geste en cours.
///
/// Rien ici ne grandit avec le document : une pile pleine pèse la somme des gestes qu'elle
/// contient, pas la taille du canvas.
#[derive(Debug, Clone, Default)]
pub struct Journal {
    done: Vec<Transaction>,
    undone: Vec<Transaction>,
    open: Option<Transaction>,
    /// Ce qui a été appliqué au document depuis la dernière lecture de la file (JRN-5), et par
    /// quelle main (MAIN-1).
    ecrits: Vec<Ecrit>,
    /// Combien de ces gestes la table des poussées a déjà suivis.
    suivis: usize,
    /// **La main qui agit en ce moment** (MAIN-1) : l'humain, sauf pendant l'appel d'un agent.
    pub main: Main,
    /// **Les nœuds qu'un agent a posés et que l'humain n'a pas touchés depuis** (MAIN-1, fiche
    /// 108) : ce que l'IA de Glucose a le droit de juger. Une flèche que l'humain tire n'est jamais
    /// jugée (demande du 12/11/2026 : *« il ne faut pas que l'IA juge les flèches, mais qu'elle
    /// comprenne leur importance »*). Suivi geste après geste ([`suivre_les_mains`]), relu dans
    /// l'histoire à l'ouverture.
    pub des_agents: HashSet<String>,
    /// **Qui a écrit chaque nœud, et quand** (MCP-AUTEUR, fiche 181) : relu dans l'histoire à
    /// l'ouverture, suivi à chaque geste écrit au disque — là où il reçoit son instant.
    pub provenances: Provenances,
    /// Profondeur maximale, en nombre de gestes (`LIMITS.UNDO_DEPTH`).
    pub max_depth: usize,
    /// Combien de gestes se sont ouverts : le numéro du geste en cours. Celui qui suit ce
    /// qu'un geste écrit (GESTE-1) sait ainsi qu'un autre l'a remplacé, même s'il ne l'a pas
    /// vu se fermer.
    ouverts: u64,
    /// **Les gestes sortis de la pile par le bas** — la borne [`UNDO_DEPTH`] ou `clear` : avec la
    /// profondeur, ils font le [`rang`](Self::rang) du sommet, qui ne se répète pas quand la
    /// pile est pleine (fiche 334).
    oublies: u64,
    /// **Un canevas partagé** (CLIENT-1) : les gestes partent, la pile reste vide.
    partage: bool,
    /// Les étiquettes de la pile (FONDRE-145, `pas.rs`).
    etiquettes: pas::Etiquettes,
}

impl Journal {
    pub fn new(max_depth: usize) -> Self {
        Self {
            done: Vec::new(),
            undone: Vec::new(),
            open: None,
            ecrits: Vec::new(),
            suivis: 0,
            main: Main::Humain,
            des_agents: HashSet::new(),
            provenances: Provenances::new(),
            max_depth,
            ouverts: 0,
            oublies: 0,
            partage: false,
            etiquettes: pas::Etiquettes::default(),
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    pub fn depth(&self) -> usize {
        self.done.len()
    }

    pub fn redo_depth(&self) -> usize {
        self.undone.len()
    }

    /// **Le rang du sommet de la pile**, compté depuis le premier geste : un geste le monte,
    /// `Ctrl+Z` le descend, `Ctrl+Y` le remonte. À la différence de [`depth`](Self::depth), un
    /// geste le monte encore quand la pile est pleine (fiche 334).
    pub fn rang(&self) -> u64 {
        self.oublies + self.done.len() as u64
    }

    /// Poids total du journal, en octets de modèle. Borné par la somme des gestes, jamais par
    /// `n` — c'est la propriété que les snapshots ne pouvaient pas tenir.
    pub fn weight(&self) -> usize {
        self.done
            .iter()
            .chain(&self.undone)
            .map(Transaction::weight)
            .sum()
    }

    /// Les transactions appliquées depuis le dernier appel, dans l'ordre (JRN-5).
    ///
    /// Un geste validé y entre tel quel ; un pas d'annulation y entre **retourné**, tel qu'il a
    /// été appliqué. Un geste abandonné n'y entre jamais : il n'a rien laissé.
    pub fn prendre_les_ecrits(&mut self) -> Vec<Transaction> {
        self.prendre_les_ecrits_signes()
            .into_iter()
            .map(|e| e.transaction)
            .collect()
    }

    /// Le dernier geste appliqué, s'il n'a pas encore été lu (SELECTION-1).
    pub(crate) fn dernier_publie(&self) -> Option<&Transaction> {
        self.ecrits.last().map(|e| &e.transaction)
    }

    /// **La même file, chaque geste avec sa main** (MAIN-1) : ce que l'histoire écrit.
    pub fn prendre_les_ecrits_signes(&mut self) -> Vec<Ecrit> {
        self.suivis = 0;
        std::mem::take(&mut self.ecrits)
    }

    /// La file d'un geste appliqué : la transaction, la main qui l'a fait, et s'il part.
    fn publier(&mut self, transaction: Transaction, main: Main, part: bool, nom: Option<String>) {
        let repris = suivre_les_mains(&mut self.des_agents, &transaction, main.est_un_agent());
        // Seul l'humain de ce Glucose rectifie son IA (RECTIF-1) : un participant corrige la sienne.
        let repris = if main == Main::Humain {
            repris
        } else {
            Vec::new()
        };
        self.ecrits.push(Ecrit {
            transaction,
            main,
            repris,
            part,
            etiquette: None,
            nom,
        });
    }

    /// **Publie un geste appliqué hors de la pile** (CLIENT-1) : reçu d'un autre participant, ou un
    /// pas d'annulation partagé. Il s'écrit sur le disque sous sa main ; il ne part pas.
    pub(crate) fn publier_tel(
        &mut self,
        transaction: Transaction,
        main: Main,
        nom: Option<String>,
    ) {
        if !transaction.is_empty() {
            self.publier(transaction, main, false, nom);
        }
    }

    /// **Entre dans un canevas partagé, ou en sort** (CLIENT-1) : la pile se vide — ses rangs
    /// décrivaient un document que personne d'autre ne touchait.
    pub(crate) fn partager(&mut self, oui: bool) {
        self.partage = oui;
        self.done.clear();
        self.undone.clear();
    }

    /// Vide tout. Appelé quand une édition a contourné le journal (chargement d'un projet,
    /// compaction) : mieux vaut perdre l'historique que le rendre faux (JRN-2).
    ///
    /// La file de sortie, elle, reste : ce qu'elle porte **a été** appliqué, et doit s'écrire.
    pub fn clear(&mut self) {
        self.oublies += self.done.len() as u64;
        self.done.clear();
        self.undone.clear();
        self.open = None;
    }

    /// Ouvre une transaction. Sans appel explicite, chaque édition forme son propre geste.
    ///
    /// **Ouvrir ne réécrit rien.** C'est l'écriture qui abandonne l'histoire alternative — au
    /// `commit`, jamais ici. Un geste qui s'ouvre et se referme sans avoir rien produit (un
    /// clic qui sélectionne sans déplacer, un glisser abandonné par Échap) laisse donc le
    /// document et la pile de rétablissement exactement comme il les a trouvés.
    ///
    /// Ce n'était pas le cas tant qu'ouvrir coûtait un cliché du document : il fallait alors
    /// que l'interface n'ouvre qu'au premier pixel réellement parcouru, seuil compris, et
    /// l'ouverture valait édition. L'ouverture ne coûtant plus rien, le seuil n'a plus
    /// d'objet et la règle se simplifie : *sélectionner n'est pas éditer*.
    pub fn begin(&mut self) {
        if self.open.is_none() {
            self.open = Some(Transaction::default());
            self.ouverts += 1;
        }
    }

    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// **Le geste en cours** : son numéro, et ce qu'il a déjà écrit dans le document, dans
    /// l'ordre (GESTE-1).
    ///
    /// Rien hors du journal ne le connaît encore — la version du document n'avance qu'à sa
    /// fin —, et pourtant le document a déjà changé : ce qu'on dessine doit le savoir.
    pub fn en_cours(&self) -> Option<(u64, &[Edit])> {
        self.open
            .as_ref()
            .map(|tx| (self.ouverts, tx.edits.as_slice()))
    }

    /// **Le geste ouvert dit autrement** ce qu'il a fait : les mêmes deux bouts, par un autre chemin.
    pub(in crate::store) fn remplacer_en_cours(&mut self, autrement: Transaction) {
        if let Some(tx) = &mut self.open {
            *tx = autrement;
        }
    }

    /// Enregistre une édition : dans la transaction ouverte, ou seule dans la sienne. Rend
    /// `true` quand elle **publie** une transaction — seule dans la sienne, et pas un rien.
    ///
    /// **Une édition qui ne change rien n'est pas une édition.** Elle n'entre pas au journal,
    /// donc ne consomme ni niveau d'annulation ni histoire alternative : valider un texte
    /// sans l'avoir modifié, ou un geste revenu à son point de départ, ne laisse rien.
    pub fn record(&mut self, edit: Edit) -> bool {
        if edit.is_noop() {
            return false;
        }
        match &mut self.open {
            Some(tx) => {
                tx.push(edit);
                false
            }
            None => {
                let mut tx = Transaction::default();
                tx.push(edit);
                self.commit(tx);
                true
            }
        }
    }

    /// Ferme le geste ouvert, et rend `true` s'il **publie** une transaction. Une transaction
    /// vide — un clic qui n'a rien bougé — ne laisse aucune trace : rien à annuler, rien de
    /// publié.
    ///
    /// Ce qu'il publie est **fondu** (FONDRE-1) : les éditions successives d'une même case n'en
    /// font qu'une. Un geste qui revient exactement à son point de départ ne publie rien.
    pub fn end(&mut self) -> bool {
        let Some(mut tx) = self.open.take() else {
            return false;
        };
        tx.fondre();
        if tx.is_empty() {
            return false;
        }
        self.commit(tx);
        true
    }

    /// Abandonne la transaction ouverte en défaisant ce qu'elle a déjà écrit.
    /// Rend `false` hors transaction.
    #[must_use = "un refus se lit : ce qui n'a pas pu s'appliquer serait perdu sans un mot"]
    pub fn cancel(&mut self, project: &mut Project) -> bool {
        let Some(mut tx) = self.open.take() else {
            return false;
        };
        if tx.is_empty() {
            return true;
        }
        tx.invert();
        if !tx.apply(project) {
            self.clear();
        }
        true
    }

    fn commit(&mut self, tx: Transaction) {
        if self.partage {
            // Partagé : le geste part, nommé par la participation ; la pile est la sienne.
            self.publier(tx, self.main.clone(), true, None);
            self.etiqueter_le_dernier_ecrit();
            return;
        }
        self.publier(tx.clone(), self.main.clone(), false, None);
        self.etiqueter_le_dernier_ecrit();
        self.empiler(tx);
    }

    /// Défait le dernier geste. Rend `false` s'il n'y a rien à défaire.
    pub fn undo(&mut self, project: &mut Project) -> bool {
        self.step(project, true)
    }

    /// Refait le dernier geste défait. Rend `false` s'il n'y a rien à refaire.
    pub fn redo(&mut self, project: &mut Project) -> bool {
        self.step(project, false)
    }

    /// Défaire et refaire sont le même mouvement, entre deux piles échangées.
    ///
    /// Une transaction se défait en échangeant l'avant et l'après de chacune de ses
    /// éditions ([`Slot::flip`]) : l'opération est **sa propre inverse**, ce qui est la
    /// raison pour laquelle `undo` et `redo` n'ont pas besoin de code distinct.
    fn step(&mut self, project: &mut Project, backward: bool) -> bool {
        // Pendant un geste ouvert, la pile ne décrit plus le document : ce que le geste a
        // déjà écrit n'y figure pas encore. Défaire ou refaire appliquerait des index
        // calculés sur un autre état — JRN-2 rompu, et le journal vidé pour rien. Le clavier
        // attend donc le relâchement.
        if self.open.is_some() {
            return false;
        }
        let (from, to) = if backward {
            (&mut self.done, &mut self.undone)
        } else {
            (&mut self.undone, &mut self.done)
        };
        let Some(mut tx) = from.pop() else {
            return false;
        };
        tx.invert();
        if !tx.apply(project) {
            // JRN-2 rompu : le document n'est plus celui qu'on croyait. On vide plutôt que de
            // laisser une pile qui ment.
            self.clear();
            return false;
        }
        to.push(tx.clone());
        self.oublier_le_sommet();
        self.publier(tx, self.main.clone(), false, None);
        true
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod singe_tests;
