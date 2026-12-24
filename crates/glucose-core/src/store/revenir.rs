//! **REVENIR-1, dans le document** (fiche 146 § 4 ; fiche 147 § 6) : un document partagé revient
//! dans sa salle après un arrêt net ou un « Quitter », sans rien perdre d'un côté ni de l'autre.
//!
//! Trois temps. **Le document d'ici devient la salle** — hors partage, donc rien ne repart : les
//! éditions qui le mènent là sont celles de la fusion prise comme un diff (l'ancêtre est ici, et
//! « ici » est la salle). **On participe** au numéro où la salle en est. **Ce qui n'a changé qu'ici
//! devient mon geste**, qui part comme les autres et se défait par `Ctrl+Z`. Le document montré est
//! alors exactement *la salle, plus mes gestes en attente* (CLIENT-1).

pub(super) mod appartient;
mod garde;
mod rideaux;

use super::images::ECART_D_UNE_COPIE;
use super::journal::fusion_projet::{
    fondre_le_document, rebatir_avec_les_repris, sans_ancetre, Rebati,
};
use super::journal::par_propriete::{self, Lecture};
use super::journal::partage::{EditionPartagee, GestePartage, Nomme};
use super::journal::{Edit, Slot};
use super::noms_de_tableaux::{est_sous, ouvre};
use super::Store;
use crate::types::{Annotation, BoardImage, Project};
use std::collections::HashSet;

/// **Ce que la salle garde**, reçu depuis son début.
pub struct CeQueLaSalleGarde<'a> {
    pub base: &'a Project,
    /// Ses gestes après la base, avec leur numéro, dans son ordre.
    pub gestes: &'a [(u64, GestePartage)],
    /// Le numéro où elle en est.
    pub n: u64,
}

/// **Ce que ce document contient à coup sûr de cette salle.**
#[derive(Debug, Clone, Copy)]
pub struct Contenu<'a> {
    /// Le dernier numéro, au moins : trop bas ne gêne pas.
    pub n: u64,
    /// La lecture sous laquelle le fichier a vécu (fiche 367) : l'ancêtre se rebâtit comme il l'a lu.
    pub lecture: Lecture,
    /// Mes marques depuis ce numéro. Un rideau que j'ai ouvert dit la mienne dans son nom : partie sans que la salle me
    /// réponde, son ouverture est pourtant de ce document.
    pub marques: &'a [String],
}

impl<'a> Contenu<'a> {
    /// Jusqu'à ce numéro, lu par champ, et rien de plus.
    pub fn jusqu_a(n: u64) -> Self {
        let (lecture, marques) = (Lecture::ParChamp, &[][..]);
        Self {
            n,
            lecture,
            marques,
        }
    }

    fn rebatir(&self, salle: &CeQueLaSalleGarde) -> Rebati {
        // La première fois seulement : quand un autre repose ce rideau, ce n'est pas mon ouverture.
        let mut nes = HashSet::new();
        let miennes: HashSet<u64> = (salle.gestes.iter())
            .filter(|(_, g)| ouvre(g).is_some_and(|r| nes.insert(r) && est_sous(r, self.marques)))
            .map(|(n, _)| *n)
            .collect();
        let compris = |n| n <= self.n || miennes.contains(&n);
        rebatir_avec_les_repris(salle.base, salle.gestes, &compris, self.lecture)
    }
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
}

impl CeQueLaSalleGarde<'_> {
    /// **Qui a changé cet élément le dernier**, après le n° `depuis` : le numéro de sa lettre — pour
    /// nommer, au retour, celui qui a remplacé un champ croisé (fiche 369), comme en direct.
    pub fn dernier_a_toucher(&self, nom: &str, depuis: u64) -> Option<u64> {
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
        (self.gestes.iter().rev())
            .take_while(|(n, _)| *n > depuis)
            .find(|(_, g)| touche(g))
            .map(|(n, _)| *n)
    }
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
        retenu: Option<Contenu>,
        marque: &str,
        ecrivain: bool,
    ) -> Option<Revenu> {
        if self.journal.is_open() {
            return None;
        }
        let mut salle_d_ici = rebatir_avec_les_repris(
            salle.base,
            salle.gestes,
            &|n| n <= salle.n,
            Lecture::ParChamp,
        );
        let passe = retenu.map(|r| r.rebatir(&salle));
        let mut ancetre = match &passe {
            Some(p) => p.projet.clone(),
            None => sans_ancetre(&self.project, &salle_d_ici.projet),
        };
        let accord = self.accorder_mes_rideaux(&mut rideaux::Documents {
            la_bas: &mut salle_d_ici,
            ancetre: &mut ancetre,
            passe: passe.as_ref(),
            marques: retenu.map_or(&[], |r| r.marques),
        });
        let (mut la_bas, morts) = (salle_d_ici.projet, salle_d_ici.morts);
        // Un rideau d'avant les noms en prend un, loin de la salle ; ceux qu'elle connaît, une fois rentré.
        let connus = self.noms_connus_de(&[&la_bas, &ancetre]);
        self.nommer_selon_le_lieu(&connus);
        let partis = self.mes_tableaux_tels_qu_ici(&mut [&mut la_bas, &mut ancetre]);
        let fusion = fondre_le_document(&ancetre, &self.project, &la_bas);
        let ecrits = (fusion.croises.iter()).filter(|c| perd_des_mots(&c.1));
        let noms = (fusion.conflits.iter()).chain(ecrits.map(|c| &c.0));
        let versions = versions_d_ici(&self.project, &noms.cloned().collect::<Vec<_>>());
        let a_cote = versions.iter().map(|v| v.1.nom().to_string()).collect();
        let vue = self.project.active_board_id.clone();
        let portes = super::participation::portes::portes_de(&self.project);
        let pris_entiers = self.devenir_la_salle(&la_bas);
        self.resync_next_id();
        let entre = self.rentrer(marque, ecrivain, salle.n);
        if let Some(p) = self.partage.as_mut() {
            p.revient = true;
            p.morts = morts;
            p.rideaux_repris.extend(accord.repris);
            accord.lettres.into_iter().for_each(|l| p.dire(l));
        }
        let mut voulu = fusion.projet;
        let a_cote_poses = self.poser_a_cote(versions, &mut voulu);
        let mut edits = fusion.a_envoyer;
        edits.extend(a_cote_poses);
        let gardes = self.poser_mon_travail(edits, voulu);
        // Le tableau regardé, né loin de la salle, s'est retiré puis reposé : on le regarde encore.
        if self.project.active_board_id != vue {
            self.set_active_board_id(vue);
        }
        self.reposer_mes_portes(portes);
        let rapatries = self.rapatrier_mes_rideaux(&partis);
        self.partager_les_gestes();
        if let Some(p) = self.partage.as_mut() {
            p.revient = false;
        }
        self.retirer_les_repris();
        entre.then_some(Revenu {
            conflits: fusion.conflits,
            croises: fusion.croises,
            a_cote,
            rapatries,
            gardes,
            pris_entiers,
        })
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
    /// fiches de mes rideaux (🐞 145). Rend ce que la salle en connaissait : tableaux et fiches.
    fn mes_tableaux_tels_qu_ici(
        &self,
        documents: &mut [&mut crate::types::Project],
    ) -> HashSet<String> {
        use super::journal::reste_ici::tableaux_d_ici;
        let ici = tableaux_d_ici(&self.project, self.proprietaire.as_deref());
        let mut partis = HashSet::new();
        let nes_loin = self.rideaux_nes_loin(&ici, documents);
        for id in ici.difference(&nes_loin) {
            let Some(local) = self.project.boards.iter().find(|b| b.id == *id) else {
                continue;
            };
            for (k, doc) in documents.iter_mut().enumerate() {
                match doc.boards.iter_mut().find(|b| b.id == *id) {
                    Some(b) => {
                        if k == 0 {
                            partis.insert(id.clone());
                        }
                        b.clone_from(local);
                    }
                    None => doc.boards.push(local.clone()),
                }
            }
        }
        let moi = self.proprietaire.as_deref();
        super::rapatrier::mes_fiches_telles_qu_ici(&self.project, moi, documents, &mut partis);
        partis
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
                    b.images.push(img.clone());
                    Edit::Image {
                        board,
                        slot: Slot::inserted(b.images.len() - 1, img),
                    }
                }
                Version::Note(mut note) => {
                    note.set_id(self.generate_id("ann"));
                    note.translate(note.bounds().width + ECART_D_UNE_COPIE, 0.0);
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
