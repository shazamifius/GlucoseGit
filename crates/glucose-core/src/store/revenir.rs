//! **REVENIR-1, dans le document** (fiche 146 § 4 ; fiche 147 § 6) : un document partagé revient
//! dans sa salle après un arrêt net ou un « Quitter », sans rien perdre d'un côté ni de l'autre.
//!
//! Trois temps. **Le document d'ici devient la salle** — hors partage, donc rien ne repart : les
//! éditions qui le mènent là sont celles de la fusion prise comme un diff (l'ancêtre est ici, et
//! « ici » est la salle). **On participe** au numéro où la salle en est. **Ce qui n'a changé qu'ici
//! devient mon geste**, qui part comme les autres et se défait par `Ctrl+Z`. Le document montré est
//! alors exactement *la salle, plus mes gestes en attente* (CLIENT-1).

mod ailleurs;
pub(super) mod appartient;
pub(super) mod ecarts;
mod garde;
mod relecture;
mod rideaux;
mod un_par_un;
mod venu;

use super::images::ECART_D_UNE_COPIE;
use super::journal::fusion_projet::{fondre_le_document, sans_ancetre, FusionDuDocument};
use super::journal::par_propriete::{self, Lecture};
use super::journal::partage::{EditionPartagee, GestePartage, Nomme};
use super::journal::{Edit, Main, Slot};
use super::participation::mes_mots::{mots, sont_neufs};
use super::participation::recouverts::A_COTE;
use super::Store;
use crate::types::{Annotation, Board, BoardImage, Project};
pub use ailleurs::DAvant;
pub use ecarts::Touches;
pub use relecture::{Connu, Relecture};
use std::collections::{HashMap, HashSet};
use std::ops::Range;
pub use un_par_un::Manquee;

/// **Ce que la salle garde**, reçu depuis son début.
pub struct CeQueLaSalleGarde<'a> {
    pub base: &'a Project,
    /// Ses gestes après la base, avec leur numéro, dans son ordre.
    pub gestes: &'a [(u64, GestePartage)],
    /// Le numéro où elle en est.
    pub n: u64,
    /// Les lettres que l'histoire de ce document n'a pas, dans l'ordre : elles s'y écrivent une par une (fiche 582).
    pub manquees: &'a [Manquee],
    /// Les lettres d'après le passé commun que ce document contient à coup sûr : son fichier les porte. Dans l'ordre.
    pub deja: &'a [u64],
    /// Mes lettres de la dernière fois, et la main qui a fait chacune : ce qu'elles ont retiré, les manquées ont pu y écrire (🐞 399).
    pub miennes: &'a [(u64, Main)],
}

/// **Ce qui s'est rencontré au retour.**
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Revenu {
    /// Chaque élément retiré d'un côté et changé de l'autre (ou sans passé commun) : la salle l'a
    /// emporté.
    pub conflits: Vec<String>,
    /// Chaque élément dont un même champ a changé des deux côtés, et ces champs : la salle les a
    /// gardés, le reste d'ici est resté (fiche 369) — dit comme un croisement en direct.
    pub croises: Vec<(String, Vec<&'static str>)>,
    /// Le nom de chaque élément dont la version d'ici est posée à côté : les photos et les notes
    /// des conflits, et des croisés qui perdent leur texte ; une flèche, un nom, une couleur, non :
    /// la Time Machine seule les garde.
    pub a_cote: Vec<String>,
    /// Combien de mes rideaux personnels la salle connaissait encore (leur fiche ou leur tableau,
    /// partis avant PARTAGE-3) : retirés de chez les autres, gardés ici sous un nom neuf (🐞 137,
    /// 🐞 145).
    pub rapatries: usize,
    /// Combien d'éléments d'ici le document avait refusés, et qui se sont posés quand même. Zéro, sauf défaut de Glucose.
    pub gardes: usize,
    /// Combien de tableaux ont dû prendre d'un bloc l'état de la salle : le plus souvent, un ordre changé loin d'elle.
    pub pris_entiers: usize,
    /// Où sont, dans ce que ce retour écrit, les gestes faits en mon absence.
    pub de_l_absence: Range<usize>,
    /// Le nom de chaque élément qui différait de la salle sans qu'aucun geste d'ici y ait touché : elle l'a emporté (🐞 417).
    pub ecarts: Vec<String>,
}

/// **Qui a changé cet élément le dernier** parmi ces gestes de la salle, après le n° `depuis` : le numéro de sa lettre — pour
/// nommer, au retour, celui qui a remplacé un champ croisé (fiche 369), comme en direct.
pub fn dernier_a_toucher(gestes: &[(u64, GestePartage)], nom: &str, depuis: u64) -> Option<u64> {
    let touche = |g: &GestePartage| {
        g.editions.iter().any(|e| match e {
            EditionPartagee::Telle(Edit::Image { slot, .. }) => nomme(slot, nom),
            EditionPartagee::Telle(Edit::Annotation { slot, .. }) => nomme(slot, nom),
            EditionPartagee::Telle(_) => false,
            EditionPartagee::Deplacement(d) => {
                d.images.iter().chain(&d.annotations).any(|n| n == nom)
            }
        })
    };
    (gestes.iter().rev())
        .take_while(|(n, _)| *n > depuis)
        .find(|(_, g)| touche(g))
        .map(|(n, _)| *n)
}

fn nomme<T: Nomme>(slot: &Slot<T>, nom: &str) -> bool {
    (slot.before.iter().chain(&slot.after)).any(|x| x.nom() == nom)
}

impl Store {
    /// **Revient dans la salle** : `retenu` est ce que ce document contient d'elle —
    /// `None` si cette salle n'est pas celle qu'il a connue (un autre serveur, remplie par un autre,
    /// 🐞 44) : aucun passé commun, rien ne se retire d'aucun côté.
    /// Rend ce qui s'est rencontré ([`Revenu`]) — `None` si l'on n'a pas pu participer : le
    /// document garde alors la fusion, à soi seul. Jamais pendant un geste ouvert : rien ne se fait.
    #[must_use = "un refus se lit : ce qui n'a pas pu s'appliquer serait perdu sans un mot"]
    pub fn revenir_dans_la_salle(
        &mut self,
        salle: CeQueLaSalleGarde,
        retenu: Option<(u64, Lecture)>,
        marque: &str,
        ecrivain: bool,
    ) -> Option<Revenu> {
        let connu = retenu.map(|r| self.ce_que_je_connais(r, salle.deja));
        let relue = Relecture::depuis(salle.base, connu);
        self.revenir_avec(salle, relue, marque, ecrivain)
    }

    /// **Le même retour, la salle déjà relue** (🐞 407) : ce qui reste suit le document, et ce qui a manqué. Les lettres venues depuis
    /// la relecture s'y ajoutent, et le document est pris tel qu'il est maintenant.
    #[must_use = "un refus se lit : ce qui n'a pas pu s'appliquer serait perdu sans un mot"]
    pub fn revenir_avec(
        &mut self,
        salle: CeQueLaSalleGarde,
        relue: Relecture,
        marque: &str,
        ecrivain: bool,
    ) -> Option<Revenu> {
        if self.journal.is_open() {
            return None;
        }
        self.revient = true;
        let mut relue = self.finir_la_relecture(relue, &salle);
        let touches = relue.ce_que_j_ai_touche(ecrivain);
        let (mut ancetre, mut la_bas) = self.l_ancetre_et_la_salle(&mut relue);
        let repris = self.accorder_mes_rideaux(&la_bas, &mut ancetre);
        // Un rideau d'avant les noms en prend un, loin de la salle ; ceux qu'elle connaît, une fois rentré.
        let connus = self.noms_connus_de(&[&la_bas, &ancetre]);
        self.nommer_selon_le_lieu(&connus);
        self.mes_tableaux_tels_qu_ici(&mut [&mut la_bas, &mut ancetre]);
        let ecarts = touches.map_or_else(Vec::new, |t| {
            ecarts::oublier_les_ecarts(&mut ancetre, &self.project, &t)
        });
        // Après les écarts : ce qu'aucun geste n'a touché se compte là, venu ou non de la salle.
        let venues = salle.gestes.iter().filter(|g| !relue.contient(g.0));
        venu::apprendre_ce_qui_est_venu(&mut ancetre, &self.project, venues.map(|g| &g.1));
        ancetre.garder_les_decimales_de(&self.project);
        let mut fusion = self.fondre_avec_les_rideaux(&ancetre, &la_bas);
        let mut rendus = Vec::new();
        if ecrivain {
            rendus = self.ce_qui_s_ouvre_au_retour(&salle, &relue, &mut fusion);
        }
        let versions = self.ce_qui_se_pose_a_cote(&fusion, &ancetre, &la_bas);
        let a_cote = versions.iter().map(|v| v.1.nom().to_string()).collect();
        let vue = self.project.active_board_id.clone();
        let portes = super::participation::portes::portes_de(&self.project);
        let de_l_absence = self.ecrire_l_absence(&salle, &relue);
        let pris_entiers = self.devenir_la_salle(&la_bas);
        if !de_l_absence.is_empty() {
            self.ranger_les_onglets_comme(&la_bas);
        }
        self.resync_next_id();
        let entre = self.rentrer(marque, ecrivain, salle.n);
        if let Some(p) = self.partage.as_mut() {
            (p.morts, p.rendus) = (relue.la_bas.morts, rendus);
            p.rideaux_repris.extend(repris);
        }
        let mut voulu = fusion.projet;
        let a_cote_poses = self.poser_a_cote(versions, &mut voulu);
        let mut edits = fusion.a_envoyer;
        edits.extend(a_cote_poses);
        let gardes = self.garder_mon_travail(edits, voulu, ecrivain);
        // Le tableau regardé, né loin de la salle, s'est retiré puis reposé : on le regarde encore.
        if self.project.active_board_id != vue {
            self.set_active_board_id(vue);
        }
        self.reposer_mes_portes(portes);
        self.separer_ceux_qui_restent_ouverts();
        let rapatries = self.rapatrier_mes_rideaux();
        self.repartir_d_une_pile_vide();
        self.rideaux_retires.clear();
        self.revient = false;
        entre.then_some(Revenu {
            conflits: fusion.conflits,
            croises: fusion.croises,
            a_cote,
            rapatries,
            gardes,
            pris_entiers,
            de_l_absence,
            ecarts,
        })
    }

    /// **Notre passé commun, et ce que la salle est devenue** : les deux aux décimales d'ici.
    fn l_ancetre_et_la_salle(&mut self, relue: &mut Relecture) -> (Project, Project) {
        let mut ancetre = match relue.passe_commun() {
            Some((commun, autrement)) => {
                if let Some(lu) = autrement {
                    self.relire_comme_aujourd_hui(lu, commun.clone());
                }
                commun
            }
            None => sans_ancetre(&self.project, &relue.la_bas.projet),
        };
        let mut la_bas = std::mem::replace(&mut relue.la_bas.projet, Project::new(""));
        // Ce qui ne diffère que d'une décimale n'a changé ni ici, ni là-bas (🐞 355).
        la_bas.garder_les_decimales_de(&self.project);
        ancetre.garder_les_decimales_de(&self.project);
        (ancetre, la_bas)
    }

    /// Mes versions que la fusion n'a pas gardées, et dont les mots seraient perdus.
    fn ce_qui_se_pose_a_cote(
        &self,
        fusion: &FusionDuDocument,
        ancetre: &Project,
        la_bas: &Project,
    ) -> Vec<VersionDIci> {
        let ecrits = (fusion.croises.iter())
            .filter(|c| perd_des_mots(&c.1) && !self.est_une_note_videe(&c.0));
        let partis = sans_mots_neufs(ancetre, &self.project, la_bas);
        let noms = (fusion.conflits.iter())
            .filter(|c| !partis.contains(c.as_str()))
            .chain(ecrits.map(|c| &c.0));
        versions_d_ici(&self.project, &noms.cloned().collect::<Vec<_>>())
    }

    /// Est-ce une note que j'ai vidée ? Posée à côté, sa version serait un bloc vide (🐞 449). De tout le reste, une photo ou une sorte
    /// à venir, rien ne dit que sa version est vide : elle se garde.
    fn est_une_note_videe(&self, id: &str) -> bool {
        let mut notes = self.project.boards.iter().filter_map(|b| b.annotation(id));
        notes.any(|a| !sont_neufs(&mots(a), &None))
    }

    /// **Un document qu'une version d'avant a tenu devient ce qu'elle aurait dû y lire** (🐞 385), et mes gestes restent par-dessus. Un
    /// mot qu'elle avait perdu y revient donc avant la fusion : il passerait sinon pour écrit dans la salle depuis, et l'emporterait
    /// sur celui que je viens d'écrire à sa place.
    fn relire_comme_aujourd_hui(&mut self, mut lu: Project, mut commun: Project) {
        lu.garder_les_decimales_de(&self.project);
        commun.garder_les_decimales_de(&self.project);
        if lu != commun {
            // Les miens l'emportent : c'est la place de la salle, dans une fusion.
            let relu = fondre_le_document(&lu, &commun, &self.project).projet;
            self.changer_d_un_bloc(|p| *p = relu);
        }
    }

    /// Les tableaux que ces documents ont, et ceux de mes rideaux dont ils n'ont que la fiche : renommés avant le retour, elle
    /// passerait pour n'être jamais partie, et resterait chez les autres.
    fn noms_connus_de(&self, documents: &[&Project]) -> HashSet<String> {
        use super::rideau_ouvert::fiches;
        let la = |id: &str| documents.iter().any(|d| fiches(d).any(|c| c.id == id));
        let de_fiches = fiches(&self.project).filter(|c| la(&c.id));
        let tableaux = documents.iter().flat_map(|d| &d.boards);
        (tableaux.map(|b| b.id.clone()))
            .chain(de_fiches.filter_map(|c| c.board_id.clone()))
            .collect()
    }

    /// **Mes tableaux d'ici, tels qu'ils sont ici, dans les documents de la salle** (PARTAGE-3) :
    /// ce que la salle en garde (une copie partie avant la règle, qu'une version d'avant a pu
    /// toucher) n'est pas une version à fondre — la fusion n'y voit rien à faire ; de même les
    /// fiches de mes rideaux (🐞 145).
    fn mes_tableaux_tels_qu_ici(&self, documents: &mut [&mut crate::types::Project]) {
        use super::journal::reste_ici::tableaux_d_ici;
        let ici = tableaux_d_ici(&self.project, self.proprietaire.as_deref());
        let nes_loin = self.rideaux_nes_loin(&ici, documents);
        let miens = |b: &&Board| ici.contains(&b.id) && !nes_loin.contains(&b.id);
        // Dans l'ordre du document : repris au hasard, ils décalaient un onglet né loin de la salle, une fois sur cinq (🐞 409).
        for local in self.project.boards.iter().filter(miens) {
            for doc in documents.iter_mut() {
                match doc.boards.iter_mut().find(|b| b.id == local.id) {
                    Some(b) => b.clone_from(local),
                    None => doc.boards.push(local.clone()),
                }
            }
        }
        let moi = self.proprietaire.as_deref();
        super::rapatrier::mes_fiches_telles_qu_ici(&self.project, moi, documents);
    }

    /// **Les tableaux d'ici nés avec leur membrane, loin de la salle** : le geste du retour les pose avec elle, et `Ctrl+Z`
    /// les retire ensemble. Laissé seul, un tableau que rien n'ouvre n'est plus celui d'un rideau : il partirait.
    fn rideaux_nes_loin(
        &self,
        ici: &HashSet<String>,
        documents: &[&mut Project],
    ) -> HashSet<String> {
        let connue = |a: &Annotation| {
            (documents.iter().flat_map(|d| &d.boards)).any(|b| b.annotation(a.id()).is_some())
        };
        let nes: Vec<String> = (self.project.boards.iter())
            .filter(|b| !ici.contains(&b.id))
            .flat_map(|b| &b.annotations)
            .filter(|a| !connue(a))
            .flat_map(|a| match a {
                Annotation::Membrane { curtains, .. } => curtains.as_slice(),
                _ => &[],
            })
            .filter_map(|c| c.board_id.clone())
            .collect();
        let mut nes = super::boards::atteints(&self.project.boards, &nes);
        nes.retain(|id| ici.contains(id));
        for b in documents.iter().flat_map(|d| &d.boards) {
            nes.remove(&b.id);
        }
        nes
    }

    /// **Les versions d'ici, posées à côté** — sous un nom neuf (celui de ma marque : rien ne s'y
    /// mêle), à la fin de leur liste dans le document fusionné, à droite du nœud que la salle a
    /// emporté, de l'écart d'un nœud dupliqué.
    fn poser_a_cote(&mut self, versions: Vec<VersionDIci>, fusionne: &mut Project) -> Vec<Edit> {
        let mut edits = Vec::new();
        for (board, version) in versions {
            let Some(b) = fusionne.boards.iter_mut().find(|b| b.id == board) else {
                continue;
            };
            edits.push(match version {
                Version::Photo(mut img) => {
                    img.id = self.generate_id("img");
                    img.x += img.width + ECART_D_UNE_COPIE;
                    img.reserve = img.reserve.d_une_copie();
                    b.images.push(img.clone());
                    Edit::Image {
                        board,
                        slot: Slot::inserted(b.images.len() - 1, img),
                    }
                }
                Version::Note(mut note) => {
                    // Un rideau n'a qu'une porte : celle d'un autre, posée une seconde fois, ferait écarter toute la lettre.
                    if let Annotation::Membrane { curtains, .. } = &mut note {
                        curtains.clear();
                    }
                    note.set_id(self.generate_id(A_COTE));
                    note.translate(note.bounds().width + ECART_D_UNE_COPIE, 0.0);
                    *note.reserve_mut() = note.reserve().d_une_copie();
                    b.annotations.push(note.clone());
                    Edit::Annotation {
                        board,
                        slot: Slot::inserted(b.annotations.len() - 1, note),
                    }
                }
            });
        }
        edits
    }
}

/// **La version d'ici d'un nœud que la salle a emporté.**
enum Version {
    Photo(BoardImage),
    Note(Annotation),
}

impl Version {
    fn nom(&self) -> &str {
        match self {
            Self::Photo(i) => &i.id,
            Self::Note(a) => a.id(),
        }
    }
}

/// **Un croisé qui perd des mots** : son texte, ou le nœud entier (sa sorte changée des deux
/// côtés). Lui seul pose sa version d'ici à côté — des heures de texte hors ligne valent mieux en
/// double qu'en perte ; une couleur, une taille ou une place perdues se disent, sans double.
fn perd_des_mots(champs: &[&str]) -> bool {
    (champs.iter()).any(|c| matches!(par_propriete::en_mots(c), "le texte" | "le tout"))
}

/// **Ce qu'un autre a retiré de son tableau sans qu'aucun de mes mots s'y perde** (🐞 411) : déplacé, recoloré ou agrandi ici, il
/// part, comme en direct. Seuls des mots font revenir un nœud. Rangé ailleurs, il y est déjà.
fn sans_mots_neufs<'a>(ancetre: &Project, ici: &'a Project, la_bas: &Project) -> HashSet<&'a str> {
    let notes = ancetre.boards.iter().flat_map(|b| &b.annotations);
    let lus: HashMap<&str, Option<String>> = notes.map(|a| (a.id(), mots(a))).collect();
    let mut partis = HashSet::new();
    for b in &ici.boards {
        let reste = la_bas.boards.iter().find(|r| r.id == b.id);
        let reste =
            |id: &str| reste.is_some_and(|r| r.image(id).is_some() || r.annotation(id).is_some());
        let tus = (b.annotations.iter())
            .filter(|a| lus.get(a.id()).is_some_and(|lu| !sont_neufs(&mots(a), lu)))
            .map(Annotation::id);
        let photos = b.images.iter().map(|i| i.id.as_str());
        partis.extend(tus.chain(photos).filter(|id| !reste(id)));
    }
    partis
}

/// Le tableau où elle vit, et elle.
type VersionDIci = (String, Version);

/// **Les versions d'ici des conflits** : les photos et les notes. Pas les flèches : une flèche tient
/// à ses deux bouts, sa copie ne serait pas « à côté » ; ni un nom de tableau ou du document — dits
/// seulement.
fn versions_d_ici(ici: &Project, conflits: &[String]) -> Vec<VersionDIci> {
    let mut versions = Vec::new();
    for b in &ici.boards {
        let photos = b.images.iter().filter(|i| conflits.contains(&i.id));
        versions.extend(photos.map(|i| (b.id.clone(), Version::Photo(i.clone()))));
        let notes = (b.annotations.iter())
            .filter(|a| conflits.iter().any(|c| c == a.id()))
            .filter(|a| !matches!(a, Annotation::Arrow { .. }));
        versions.extend(notes.map(|a| (b.id.clone(), Version::Note(a.clone()))));
    }
    versions
}

#[cfg(test)]
#[path = "revenir_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "revenir_lecture_tests.rs"]
mod tests_lecture;
