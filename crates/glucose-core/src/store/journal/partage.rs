//! **Le geste partagé** (fiche 116 § 8) — ce qu'un geste devient quand il part aux autres
//! participants d'un canevas, et comment il s'applique chez eux.
//!
//! # Par le nom, le rang n'étant qu'un indice
//!
//! Dans le journal, une édition désigne une case de liste par son rang (`Slot::index`, JRN-2) :
//! juste tant que tout se rejoue dans le même ordre. Le co-working rompt cet ordre — un geste
//! s'applique tout de suite chez celui qui le fait, puis se rejoue derrière ceux que la salle a
//! numérotés avant lui (le « rebase »), ou au retour d'une session hors ligne. Son rang vise alors
//! le mauvais nœud.
//!
//! Or chaque `Slot` porte **l'élément entier** avant et après, et chaque élément son identifiant :
//! le geste connaît déjà le nom de ce qu'il touche. Partager ne demande donc ni nouveau journal ni
//! nouveau format de disque, mais **une seconde façon d'appliquer** : trouver l'élément par son
//! nom (le rang d'origine d'abord, presque toujours juste — puis la liste), insérer au rang
//! d'origine s'il tient. Deux exceptions :
//!
//! * **le déplacement** (`Edit::Translation`) ne garde que des rangs, pour déplacer des centaines
//!   de milliers de nœuds en quelques millisecondes (JRN-4) : il est nommé au moment où il part ;
//! * **l'onglet regardé** (`Edit::ActiveBoard`) est un geste du journal, mais chacun regarde le
//!   sien : il ne part pas.
//!
//! # PARTAGE-1 — le dernier gagne, et le conflit se dit
//!
//! L'avant que le geste garde (pour `Ctrl+Z`) est comparé à ce qui est là, **champ par champ**
//! (FUSION-132, `par_propriete.rs`) : le geste ne pose que les champs qu'il a changés. Un champ
//! qu'un autre a changé aussi, autrement, est un **conflit**, rendu à l'appelant, et le geste
//! l'emporte : le dernier numéro de la salle gagne (Figma, par propriété). Un élément qu'un autre a
//! retiré est **absent** : sa modification ne le ressuscite pas.

use super::par_propriete::{entier, Lecture, ParPropriete};
use super::{portes_ouvertes, Bouts, Edit, Slot, Transaction, Whole};
use crate::types::{
    Annotation, Board, BoardImage, CanvasFolder, Domain, Preset, Project, Storyboard,
    StoryboardPanel,
};

/// **Ce qui a un nom** dans une liste du modèle : son identifiant.
pub trait Nomme {
    fn nom(&self) -> &str;
    /// **Un squelette** (🐞 145) : le nom seul d'un retrait qui part sans son contenu — ce qui
    /// est d'ici (`reste_ici`). Le retirer ne prend rien à personne.
    fn est_un_squelette(&self) -> bool {
        false
    }
}

macro_rules! nomme_par_son_id {
    ($($t:ty),*) => {
        $(impl Nomme for $t {
            fn nom(&self) -> &str {
                &self.id
            }
        })*
    };
}
nomme_par_son_id!(
    BoardImage,
    CanvasFolder,
    StoryboardPanel,
    Storyboard,
    Domain,
    Preset
);

impl Nomme for Board {
    fn nom(&self) -> &str {
        &self.id
    }
    fn est_un_squelette(&self) -> bool {
        *self == super::reste_ici::squelette_de_tableau(self)
    }
}

impl Nomme for Annotation {
    fn nom(&self) -> &str {
        self.id()
    }
}

/// **Ce qu'un geste a rencontré** en s'appliquant chez un autre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rencontre {
    /// Quelqu'un avait changé ces champs de cet élément entre-temps, autrement : le geste les a
    /// emportés (l'ordre de la salle). Les autres champs, il ne les a pas touchés (FUSION-132).
    Conflit(String, Vec<&'static str>),
    /// Cet élément n'est plus là : un autre l'a retiré, la modification ne le fait pas revenir.
    Absent(String),
}

/// **Une édition telle qu'elle part.**
#[derive(Debug, Clone, PartialEq)]
pub enum EditionPartagee {
    /// Toute édition qui porte déjà ses noms.
    Telle(Edit),
    /// Un déplacement, ses rangs devenus des noms.
    Deplacement(Deplacement),
}

/// **Un déplacement nommé** : le vecteur, et ce qu'il emporte, par le nom.
#[derive(Debug, Clone, PartialEq)]
pub struct Deplacement {
    pub board: String,
    pub delta: (f64, f64),
    pub images: Vec<String>,
    pub annotations: Vec<String>,
    /// Les flèches dont un seul bout suit, et lequel.
    pub bouts: Vec<(String, Bouts)>,
    pub folders: Vec<String>,
}

/// **Un geste tel qu'il part aux autres**, et tel qu'ils l'appliquent.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GestePartage {
    pub editions: Vec<EditionPartagee>,
}

impl Transaction {
    /// **Le geste à partager**, nommé dans l'état du projet qui le suit — celui où ses rangs sont
    /// justes. L'onglet regardé reste à soi.
    pub fn a_partager(&self, projet: &Project) -> GestePartage {
        let editions = self
            .edits
            .iter()
            .filter(|e| !matches!(e, Edit::ActiveBoard { .. }))
            .map(|e| nommer(e, projet))
            .collect();
        GestePartage { editions }
    }
}

fn nommer(edit: &Edit, projet: &Project) -> EditionPartagee {
    let Edit::Translation {
        board,
        delta,
        images,
        annotations,
        folders,
        bouts,
    } = edit
    else {
        return EditionPartagee::Telle(edit.clone());
    };
    let tableau = projet.boards.iter().find(|b| b.id == *board);
    let images = noms_de(tableau.map(|t| t.images.as_slice()), images);
    let annotations = noms_de(tableau.map(|t| t.annotations.as_slice()), annotations);
    let folders = noms_de(tableau.map(|t| t.folders.as_slice()), folders);
    let bouts = bouts
        .iter()
        .filter_map(|&(i, q)| {
            let a = tableau?.annotations.get(i as usize)?;
            Some((a.nom().to_string(), q))
        })
        .collect();
    EditionPartagee::Deplacement(Deplacement {
        board: board.clone(),
        delta: *delta,
        images,
        annotations,
        bouts,
        folders,
    })
}

fn noms_de<T: Nomme>(liste: Option<&[T]>, rangs: &[u32]) -> Vec<String> {
    rangs
        .iter()
        .filter_map(|&i| liste?.get(i as usize).map(|e| e.nom().to_string()))
        .collect()
}

/// **Ce qu'un geste partagé a fait chez celui qui le reçoit.**
#[must_use = "ce qui a été refusé est dans `rencontres`"]
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Application {
    /// **La transaction réalisée**, avec les rangs de l'instant : le journal la reçoit comme les
    /// autres (JRN-2 reste vrai, l'histoire du disque se rejoue dans l'ordre), et la défaire rend
    /// exactement l'état d'avant — la valeur d'un autre comprise, en cas de conflit.
    pub realisee: Transaction,
    pub rencontres: Vec<Rencontre>,
}

impl GestePartage {
    /// **Applique le geste par le nom** de ce qu'il touche.
    pub fn appliquer(&self, projet: &mut Project) -> Application {
        self.appliquer_lu(projet, Lecture::ParChamp)
    }

    /// Appliqué selon cette lecture : une version d'avant le lisait nœud entier (fiche 367).
    pub fn appliquer_lu(&self, projet: &mut Project, lecture: Lecture) -> Application {
        let portes = portes_ouvertes::en_jeu(self, projet);
        let ouverts = portes_ouvertes::ouverts(projet);
        let mut a = self.sans_balai(projet, lecture);
        (a.realisee.edits).extend(portes_ouvertes::emporter(projet, &portes, &ouverts));
        (a.realisee.edits).extend(portes_ouvertes::rendre(projet, portes));
        emporter_les_fleches_orphelines(projet, &mut a.realisee);
        a
    }

    /// Le geste appliqué tel quel, sans ramasser les flèches orphelines : pour défaire (rebasage),
    /// où l'état d'entre-deux n'est pas un état à nettoyer.
    pub fn appliquer_sans_balai(&self, projet: &mut Project) -> Application {
        self.sans_balai(projet, Lecture::ParChamp)
    }

    fn sans_balai(&self, projet: &mut Project, lecture: Lecture) -> Application {
        let mut a = Application::default();
        for edition in &self.editions {
            let realisee = match edition {
                EditionPartagee::Telle(e) => {
                    // Un pair d'une autre version peut porter un état hors du monde : ramené avant de se
                    // fondre, sa place ne dépend pas de ce que chacun a changé entre-temps.
                    let mut e = e.clone();
                    e.ramener(&mut projet.ramenes);
                    appliquer_par_nom(&e, projet, &mut a.rencontres, lecture)
                }
                EditionPartagee::Deplacement(d) => {
                    let realise = projet
                        .boards
                        .iter_mut()
                        .find(|b| b.id == d.board)
                        .map(|t| d.realiser(t));
                    // Une seule façon de déplacer : la loi du journal, aux rangs de l'instant.
                    realise.filter(|e| e.apply(projet))
                }
            };
            a.realisee.edits.extend(realisee);
        }
        a
    }

    /// **Les photos que ce geste pose** — celles dont il écrit l'« après » : leurs octets partent
    /// avec lui (B1, fiche 117), comme ils vont au disque (`Transaction::images_posees`).
    pub fn images_posees(&self) -> Vec<&BoardImage> {
        let mut out = Vec::new();
        for e in &self.editions {
            match e {
                EditionPartagee::Telle(Edit::Image { slot, .. }) => {
                    out.extend(slot.after.as_deref());
                }
                EditionPartagee::Telle(Edit::Board { slot }) => {
                    if let Some(b) = slot.after.as_deref() {
                        out.extend(b.images.iter());
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// **L'inverse** : défaire ce geste, par le nom — chez celui qui l'a fait, avant de rejouer
    /// ceux que la salle a numérotés avant lui.
    pub fn inverse(&self) -> GestePartage {
        let editions = self
            .editions
            .iter()
            .rev()
            .map(|e| match e {
                EditionPartagee::Telle(e) => {
                    let mut e = e.clone();
                    e.flip();
                    EditionPartagee::Telle(e)
                }
                // L'inverse d'un déplacement est le déplacement opposé (JRN-4).
                EditionPartagee::Deplacement(d) => EditionPartagee::Deplacement(Deplacement {
                    delta: (-d.delta.0, -d.delta.1),
                    ..d.clone()
                }),
            })
            .collect();
        GestePartage { editions }
    }
}

/// Le rang d'un élément de ce nom : celui d'origine s'il le porte encore — presque toujours —,
/// sinon celui où il est.
fn trouver<T: Nomme>(liste: &[T], nom: &str, indice: usize) -> Option<usize> {
    if liste.get(indice).is_some_and(|e| e.nom() == nom) {
        return Some(indice);
    }
    liste.iter().position(|e| e.nom() == nom)
}

/// Une case réalisée, et ce qu'elle a rencontré.
type Realisee<T> = (Option<Slot<T>>, Option<Rencontre>);

impl<T: Nomme + ParPropriete> Slot<T> {
    /// **Applique cette case par le nom** (PARTAGE-1) ; rend la case réalisée, à son vrai rang.
    fn appliquer_par_nom(&self, liste: &mut Vec<T>, lecture: Lecture) -> Realisee<T> {
        match (&self.before, &self.after) {
            (None, Some(v)) => match trouver(liste, v.nom(), self.index) {
                // Déjà là : un autre l'a posé sous le même nom ; le dernier gagne.
                Some(i) => {
                    let pose = T::poser_sur(&liste[i], v);
                    let ancien = std::mem::replace(&mut liste[i], pose.clone());
                    let conflit = ancien != pose;
                    let r =
                        conflit.then(|| Rencontre::Conflit(v.nom().to_string(), vec!["le tout"]));
                    (conflit.then(|| Slot::changed(i, ancien, pose)), r)
                }
                None => {
                    let i = self.index.min(liste.len());
                    liste.insert(i, (**v).clone());
                    (Some(Slot::inserted(i, (**v).clone())), None)
                }
            },
            (Some(avant), apres) => {
                let Some(i) = trouver(liste, avant.nom(), self.index) else {
                    // Un squelette retire pour qui en aurait une copie : ne pas l'avoir n'est pas une rencontre.
                    let dit = !(apres.is_none() && avant.est_un_squelette());
                    return (
                        None,
                        dit.then(|| Rencontre::Absent(avant.nom().to_string())),
                    );
                };
                let (realisee, pris) = match apres {
                    Some(v) => {
                        let (fondu, pris) = match lecture {
                            Lecture::ParChamp => T::fondre(&liste[i], avant, v),
                            Lecture::NoeudEntier => entier(&liste[i], avant, v),
                        };
                        let ancien = std::mem::replace(&mut liste[i], fondu.clone());
                        (Slot::changed(i, ancien, fondu), pris)
                    }
                    // Retiré : ce qu'un autre y avait changé part avec lui.
                    None => {
                        let pris =
                            (liste[i] != **avant && !avant.est_un_squelette()).then_some("le tout");
                        (
                            Slot::removed(i, liste.remove(i)),
                            pris.into_iter().collect(),
                        )
                    }
                };
                let nom = avant.nom().to_string();
                let r = (!pris.is_empty()).then_some(Rencontre::Conflit(nom, pris));
                (Some(realisee), r)
            }
            (None, None) => (None, None),
        }
    }
}

/// Un bloc remplacé : l'avant comparé à ce qui est là ; le bloc réalisé part de ce qui était là.
fn remplacer<T: Clone + PartialEq>(
    cible: &mut T,
    whole: &Whole<T>,
    nom: &str,
    rencontres: &mut Vec<Rencontre>,
) -> Whole<T> {
    if *cible != whole.before {
        rencontres.push(Rencontre::Conflit(nom.to_string(), vec!["le tout"]));
    }
    Whole::new(
        std::mem::replace(cible, whole.after.clone()),
        whole.after.clone(),
    )
}

/// Garde ce qu'une case a rencontré ; rend la case réalisée.
fn garder<T>(
    rencontres: &mut Vec<Rencontre>,
    (realisee, rencontre): Realisee<T>,
) -> Option<Slot<T>> {
    rencontres.extend(rencontre);
    realisee
}

/// **Une édition appliquée par le nom** ; rend l'édition réalisée, s'il en est une.
fn appliquer_par_nom(
    edit: &Edit,
    projet: &mut Project,
    rencontres: &mut Vec<Rencontre>,
    lecture: Lecture,
) -> Option<Edit> {
    match edit {
        Edit::Board { slot } => garder(
            rencontres,
            slot.appliquer_par_nom(&mut projet.boards, lecture),
        )
        .map(|slot| Edit::Board { slot }),
        Edit::Domain { slot } => garder(
            rencontres,
            slot.appliquer_par_nom(&mut projet.domains, lecture),
        )
        .map(|slot| Edit::Domain { slot }),
        Edit::Preset { slot } => garder(
            rencontres,
            slot.appliquer_par_nom(&mut projet.presets, lecture),
        )
        .map(|slot| Edit::Preset { slot }),
        Edit::ProjectName { whole } => Some(Edit::ProjectName {
            whole: remplacer(&mut projet.name, whole, "le nom du document", rencontres),
        }),
        Edit::BoardOrder { whole } => {
            let ids = |p: &Project| p.boards.iter().map(|b| b.id.clone()).collect::<Vec<_>>();
            let avant = ids(projet);
            ordonner(&mut projet.boards, &whole.after);
            Some(Edit::BoardOrder {
                whole: Whole::new(avant, ids(projet)),
            })
        }
        // L'onglet regardé ne part pas ; un déplacement part nommé.
        Edit::ActiveBoard { .. } | Edit::Translation { .. } => None,
        _ => {
            let id = edit.board_id().unwrap_or_default().to_string();
            let Some(tableau) = projet.boards.iter_mut().find(|b| b.id == id) else {
                rencontres.push(Rencontre::Absent(id));
                return None;
            };
            appliquer_au_tableau(edit, tableau, rencontres, lecture)
        }
    }
}

/// **Un retrait emporte ses flèches, aussi celles nées depuis** : la liste qu'un geste porte est
/// celle de l'instant où son auteur l'a fait ; rejoué chez un autre qui a posé une flèche vers ce
/// qui part, il la laisserait viser un absent (bulle 32, défaut 3). Après lui, chaque flèche
/// orpheline du tableau touché part, toute la chaîne ; la transaction réalisée le dit. Une flèche
/// posée vers un bout déjà retiré par un autre part de même.
pub(crate) fn emporter_les_fleches_orphelines(projet: &mut Project, realisee: &mut Transaction) {
    let change = realisee.edits.iter().any(|e| match e {
        Edit::Image { slot, .. } => slot.after.is_none(),
        Edit::Folder { slot, .. } => slot.after.is_none(),
        Edit::Board { slot } => slot.after.is_none(),
        Edit::Annotation { slot, .. } => slot.after.is_none() || pose_une_fleche(slot),
        _ => false,
    });
    if change {
        realisee
            .edits
            .extend(ramasser_les_fleches_orphelines(projet));
    }
}

/// **Retire toute flèche dont un bout n'est plus nulle part** (toute la chaîne) ; rend ce qu'elle
/// a retiré, en éditions.
pub(crate) fn ramasser_les_fleches_orphelines(projet: &mut Project) -> Vec<Edit> {
    let mut edits = Vec::new();
    loop {
        // Les noms qui existent, tous tableaux confondus : un bout rangé dans un dossier est sur
        // un autre tableau, il n'est pas absent.
        let la: std::collections::HashSet<&str> = projet
            .boards
            .iter()
            .flat_map(|t| {
                let noms = t.images.iter().map(|i| i.id.as_str());
                let noms = noms.chain(t.annotations.iter().map(Annotation::id));
                noms.chain(t.folders.iter().map(|f| f.id.as_str()))
            })
            .collect();
        let orphelines: Vec<(String, String)> = projet
            .boards
            .iter()
            .flat_map(|t| {
                let la = &la;
                t.annotations
                    .iter()
                    .filter(move |a| orpheline(a, la))
                    .map(|a| (t.id.clone(), a.id().to_string()))
            })
            .collect();
        if orphelines.is_empty() {
            return edits;
        }
        for (tableau, nom) in orphelines {
            let Some(t) = projet.boards.iter_mut().find(|b| b.id == tableau) else {
                continue;
            };
            if let Some(i) = t.annotations.iter().position(|a| a.id() == nom) {
                let fleche = t.annotations.remove(i);
                edits.push(Edit::Annotation {
                    board: tableau,
                    slot: Slot::removed(i, fleche),
                });
            }
        }
    }
}

/// Cette case pose-t-elle une flèche ?
fn pose_une_fleche(slot: &Slot<Annotation>) -> bool {
    slot.before.is_none() && matches!(slot.after.as_deref(), Some(Annotation::Arrow { .. }))
}

/// Une flèche dont un bout n'est plus nulle part dans le document.
fn orpheline(a: &Annotation, la: &std::collections::HashSet<&str>) -> bool {
    let Annotation::Arrow {
        source_id,
        target_id,
        ..
    } = a
    else {
        return false;
    };
    [source_id, target_id]
        .into_iter()
        .flatten()
        .any(|id| !la.contains(id.as_str()))
}

fn appliquer_au_tableau(
    edit: &Edit,
    t: &mut Board,
    rencontres: &mut Vec<Rencontre>,
    lecture: Lecture,
) -> Option<Edit> {
    let board = t.id.clone();
    match edit {
        Edit::Image { slot, .. } => {
            garder(rencontres, slot.appliquer_par_nom(&mut t.images, lecture))
                .map(|slot| Edit::Image { board, slot })
        }
        Edit::Annotation { slot, .. } => garder(
            rencontres,
            slot.appliquer_par_nom(&mut t.annotations, lecture),
        )
        .map(|slot| Edit::Annotation { board, slot }),
        Edit::Folder { slot, .. } => {
            garder(rencontres, slot.appliquer_par_nom(&mut t.folders, lecture))
                .map(|slot| Edit::Folder { board, slot })
        }
        Edit::Panel { slot, .. } => {
            garder(rencontres, slot.appliquer_par_nom(&mut t.panels, lecture))
                .map(|slot| Edit::Panel { board, slot })
        }
        Edit::Storyboard { slot, .. } => garder(
            rencontres,
            slot.appliquer_par_nom(&mut t.storyboards, lecture),
        )
        .map(|slot| Edit::Storyboard { board, slot }),
        Edit::Zones { whole, .. } => {
            let whole = remplacer(&mut t.zones, whole, &board, rencontres);
            Some(Edit::Zones { board, whole })
        }
        Edit::BoardName { whole, .. } => {
            let whole = remplacer(&mut t.name, whole, &board, rencontres);
            Some(Edit::BoardName { board, whole })
        }
        _ => None,
    }
}

/// L'ordre des tableaux : ceux que l'ordre nomme d'abord, dans son ordre ; ceux qu'un autre a
/// ajoutés entre-temps ensuite, dans le leur.
fn ordonner(tableaux: &mut [Board], ordre: &[String]) {
    let rang = |b: &Board| {
        ordre
            .iter()
            .position(|id| *id == b.id)
            .unwrap_or(usize::MAX)
    };
    tableaux.sort_by_key(rang);
}

impl Deplacement {
    /// Le déplacement réalisé : chaque élément retrouvé par son nom, à son rang de l'instant ; un
    /// absent est passé.
    fn realiser(&self, t: &Board) -> Edit {
        let rangs = |noms: &[String], ids: &mut dyn Iterator<Item = &str>| -> Vec<u32> {
            ids.enumerate()
                .filter(|(_, id)| noms.iter().any(|n| n == id))
                .map(|(i, _)| i as u32)
                .collect()
        };
        let images = rangs(&self.images, &mut t.images.iter().map(|i| i.id.as_str()));
        let annotations = rangs(
            &self.annotations,
            &mut t.annotations.iter().map(Annotation::id),
        );
        let folders = rangs(&self.folders, &mut t.folders.iter().map(|f| f.id.as_str()));
        let bouts: Vec<(u32, Bouts)> = t
            .annotations
            .iter()
            .enumerate()
            .filter_map(|(i, a)| {
                let (_, q) = self.bouts.iter().find(|(n, _)| n == a.id())?;
                Some((i as u32, *q))
            })
            .collect();
        Edit::Translation {
            board: t.id.clone(),
            delta: self.delta,
            images,
            annotations,
            folders,
            bouts,
        }
    }
}

#[cfg(test)]
#[path = "partage_tests.rs"]
mod tests;
