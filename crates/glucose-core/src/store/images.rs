//! Mutations réversibles portant sur les images, et gestes portant sur la sélection entière
//! (déplacement, duplication, suppression).

use super::journal::{Bouts, Edit, Slot};
use super::membranes::Accueil;
use super::Store;
use crate::geometry::Rect;
use crate::monde::pas::Place;
use crate::types::{Annotation, Board, BoardImage};
use std::collections::HashSet;

mod gestes;
mod normaliser;

/// Sélection figée au début d'un geste : évite de reconstruire les `HashSet` à chaque
/// événement `CursorMoved` dans les fonctions qui les consomment plusieurs fois (R-22).
///
/// # Elle **emprunte** les identifiants, elle ne les recopie pas
///
/// Elle les clonait. Sur une sélection de sept cent cinquante mille nœuds, cela faisait
/// autant d'allocations à chaque geste — 594 ms de déplacement dont l'essentiel n'était que
/// la construction de cet objet, avant même d'avoir bougé quoi que ce soit.
///
/// Les identifiants vivent déjà dans le `Store` et lui survivent le temps du geste : les
/// emprunter suffit. C'est ce que la durée de vie `'a` dit, et le compilateur le tient.
struct SelectionSets<'a> {
    images: HashSet<&'a str>,
    annotations: HashSet<&'a str>,
    folders: HashSet<&'a str>,
}

/// Les ensembles de la sélection, construits à partir des **champs** et non du `Store`.
///
/// Emprunter `self` en entier interdirait de toucher au tableau juste après : le compilateur
/// ne sait pas qu'une méthode ne lit que trois champs. En passant les champs, les emprunts
/// deviennent visiblement disjoints, et la sélection peut vivre pendant qu'on déplace.
fn selection_sets_de<'a>(
    images: &'a [String],
    annotations: &'a [String],
    folders: &'a [String],
) -> SelectionSets<'a> {
    SelectionSets {
        images: images.iter().map(String::as_str).collect(),
        annotations: annotations.iter().map(String::as_str).collect(),
        folders: folders.iter().map(String::as_str).collect(),
    }
}

/// **L'écart d'une copie** : un nœud dupliqué (Ctrl+D) se pose d'autant en bas à droite ; la version
/// d'ici d'un conflit, d'autant à droite du nœud que la salle a emporté (REVENIR-2).
pub(crate) const ECART_D_UNE_COPIE: f64 = 20.0;

impl Store {
    /// **Combien de nœuds a le tableau ouvert** : ses images, ses textes et ses dossiers (CHARGE-1).
    pub fn nombre_de_noeuds(&self) -> usize {
        self.active_board().map_or(0, |b| {
            b.images.len() + b.annotations.len() + b.folders.len()
        })
    }

    /// Combien de photos le tableau actif porte.
    ///
    /// C'est ce que la barre affiche dans son badge ; elle le lisait sur le champ, et la
    /// règle S veut qu'elle passe par ici.
    pub fn nombre_d_images(&self) -> usize {
        self.active_board().map_or(0, |b| b.images.len())
    }

    /// Pose une image sur un board.
    ///
    /// **Site migré vers le journal** : l'entrée d'annulation porte l'image insérée et sa
    /// place, soit quelques centaines d'octets — et non plus une copie du document entier.
    pub fn add_image(&mut self, board_id: &str, img: BoardImage) {
        let (chez, focus) = (self.chez_encore_la(board_id), self.focus.clone());
        let accueil = Accueil::de(chez.as_deref(), focus.as_deref());
        self.faire_naitre_l_image(board_id, img, accueil);
    }

    /// La pose elle-même : `accueil` dit comment elle trouve sa membrane.
    pub(super) fn faire_naitre_l_image(
        &mut self,
        board_id: &str,
        mut img: BoardImage,
        accueil: Accueil<'_>,
    ) {
        img.tomber_juste();
        let id = img.id.clone();
        let Some(b) = self.project.boards.iter_mut().find(|b| b.id == board_id) else {
            return;
        };
        let index = b.images.len();
        b.images.push(img);
        // Posée dans une membrane, elle lui appartient dès sa naissance (MEMB-1).
        accueil.image(b, index);
        let img = b.images[index].clone();

        self.record_edit(Edit::Image {
            board: board_id.to_string(),
            slot: Slot::inserted(index, img),
        });
        self.select_image(id, false);
    }

    /// Modifie une image en place.
    ///
    /// Une image de ce tableau, par son identifiant.
    pub fn image(&self, board_id: &str, id: &str) -> Option<&BoardImage> {
        self.project
            .boards
            .iter()
            .find(|b| b.id == board_id)?
            .images
            .iter()
            .find(|i| i.id == id)
    }

    /// **Cette image, et le tableau qui la porte.**
    pub fn tableau_de_l_image(&self, id: &str) -> Option<(&str, &BoardImage)> {
        let boards = self.project.boards.iter();
        boards
            .flat_map(|b| b.images.iter().map(|i| (b.id.as_str(), i)))
            .find(|(_, i)| i.id == id)
    }

    /// Les identifiants des images de ce tableau, dans l'ordre où elles sont posées.
    pub fn ids_des_images(&self, board_id: &str) -> Vec<String> {
        self.project
            .boards
            .iter()
            .find(|b| b.id == board_id)
            .map(|b| b.images.iter().map(|i| i.id.clone()).collect())
            .unwrap_or_default()
    }

    /// **Site migré vers le journal.** C'est le chemin le plus chaud du store : déplacer,
    /// redimensionner, verrouiller, réassigner un domaine passent tous par ici. L'entrée
    /// d'annulation porte l'image avant et après, indépendamment de la taille du document.
    pub fn update_image<F: FnOnce(&mut BoardImage)>(&mut self, board_id: &str, id: &str, f: F) {
        let Some(b) = self.project.boards.iter_mut().find(|b| b.id == board_id) else {
            return;
        };
        let Some(index) = b.images.iter().position(|i| i.id == id) else {
            return;
        };
        let before = b.images[index].clone();
        f(&mut b.images[index]);
        b.images[index].tenir_dans_le_monde();
        let after = b.images[index].clone();

        self.record_edit(Edit::Image {
            board: board_id.to_string(),
            slot: Slot::changed(index, before, after),
        });
    }

    /// Ferme l'ensemble des identifiants à supprimer par la cascade des miroirs :
    /// supprimer une image supprime toutes celles qui la reflètent, transitivement.
    fn close_image_mirror_cascade(&self, to_remove: &mut HashSet<String>) {
        let mut grew = true;
        while grew {
            grew = false;
            for b in &self.project.boards {
                for img in &b.images {
                    if let Some(ref m) = img.mirror_of {
                        if to_remove.contains(m) && !to_remove.contains(&img.id) {
                            to_remove.insert(img.id.clone());
                            grew = true;
                        }
                    }
                }
            }
        }
    }

    /// Supprime des images, leurs miroirs en cascade, et les flèches devenues orphelines.
    ///
    /// **Site migré vers le journal.** Le geste peut toucher plusieurs boards à la fois : il
    /// est donc enveloppé dans une transaction, pour qu'un seul Ctrl+Z le défasse en entier.
    ///
    /// Les retraits se font **de la fin vers le début** de chaque liste. C'est ce qui rend
    /// les index enregistrés valides à la réinsertion : combiné à l'inversion d'ordre de
    /// [`crate::store::journal::Transaction`], l'undo réinsère par index croissant, chacun retrouvant sa place
    /// exacte. Retirer dans l'autre sens décalerait les index suivants.
    pub fn remove_images(&mut self, _board_id: &str, ids: &[&str]) {
        let mut to_remove: HashSet<String> = ids.iter().map(|s| s.to_string()).collect();
        self.close_image_mirror_cascade(&mut to_remove);
        // Les flèches qui partent avec elles, toute la chaîne (fiche 230 § 4).
        let refs: Vec<&str> = to_remove.iter().map(String::as_str).collect();
        let partent = super::annotations::ce_qui_part(&self.project.boards, &refs);

        // Le journal n'est pas empruntable pendant qu'on tient `&mut self.project`.
        let mut edits = Vec::new();
        for b in &mut self.project.boards {
            for i in (0..b.images.len()).rev() {
                if to_remove.contains(&b.images[i].id) {
                    let img = b.images.remove(i);
                    edits.push(Edit::Image {
                        board: b.id.clone(),
                        slot: Slot::removed(i, img),
                    });
                }
            }
            for i in (0..b.annotations.len()).rev() {
                let a = &b.annotations[i];
                if matches!(a, Annotation::Arrow { .. }) && partent.contains(a.id()) {
                    let ann = b.annotations.remove(i);
                    edits.push(Edit::Annotation {
                        board: b.id.clone(),
                        slot: Slot::removed(i, ann),
                    });
                }
            }
        }

        self.record_as_one_gesture(edits);
        self.selected_image_ids.clear();
    }

    /// Déplace la sélection, et traîne avec elle les flèches qui y sont attachées.
    ///
    /// **Site migré vers le journal.** Le parcours des annotations est unifié : une annotation
    /// est soit sélectionnée — elle se translate en entier —, soit une flèche attachée à la
    /// sélection — seules ses extrémités concernées suivent. Les deux cas s'excluent, ce que
    /// l'ancien `drag_connected_arrows` exprimait déjà par un `continue` ; les fusionner évite
    /// un second parcours de la liste.
    ///
    /// Un élément n'est cloné **qu'une fois su qu'il est touché** : le coût d'allocation suit
    /// la taille du geste, pas celle du board (JRN-1), même si la recherche des flèches
    /// attachées reste un balayage tant qu'il n'existe pas d'index inverse nœud → flèches.
    /// Déplace la sélection d'un vecteur, en **une** entrée de journal (JRN-4).
    ///
    /// # Ce que cette fonction coûtait
    ///
    /// Elle produisait une entrée par élément, chacune portant une copie complète de l'avant
    /// et de l'après — texte compris — plus l'identifiant du tableau recopié à chaque fois.
    /// Sur sept cent cinquante mille nœuds : un million et demi de clones, **2 243 ms**, et
    /// deux fois le document gardé en mémoire pour retenir deux nombres.
    ///
    /// Une translation a une forme fermée et son inverse aussi. Il n'y a donc rien à
    /// mémoriser que le vecteur et les rangs qu'il a touchés : la boucle ne fait plus
    /// qu'ajouter deux nombres et pousser un entier.
    pub fn move_selected(&mut self, board_id: &str, dx: f64, dy: f64) {
        if dx == 0.0 && dy == 0.0 {
            return;
        }
        let Some(translation) = self.translation_de_la_selection(board_id, (dx, dy)) else {
            return;
        };
        // Déplacer, c'est appliquer la translation même que le journal écrit : un seul code
        // pour bouger et pour rejouer, donc un fichier relu qui redonne l'écran au bit près.
        if translation.apply(&mut self.project) {
            self.record_as_one_gesture(vec![translation]);
        }
    }

    /// **Ce qu'un déplacement de la sélection emporte** : la translation que le journal
    /// écrirait, sans rien déplacer — les images non verrouillées, les annotations, le dossier,
    /// et les bouts des flèches qui s'y accrochent (JRN-4). Une seule définition, que le
    /// déplacement et le glisser lisent (GLISSER-1).
    ///
    /// Une membrane emporte son contenu (MEMB-1) : ce qui bouge est la sélection, et ce que ses
    /// membranes possèdent. Une annotation est soit emportée — elle se translate en entier —,
    /// soit une flèche accrochée à ce qui l'est — seules ses extrémités concernées suivent.
    pub(super) fn translation_de_la_selection(
        &self,
        board_id: &str,
        delta: (f64, f64),
    ) -> Option<Edit> {
        let emport = self.ce_qu_emporte_la_selection(board_id);
        self.translation_de(board_id, &emport, &self.selected_folder_ids, delta)
    }

    /// **La translation de ce qu'emporte `emport`** (et de ces dossiers) : celle de la sélection,
    /// et celle d'un voisin que pousse un texte qu'on écrit (fiche 145) — une membrane poussée
    /// emporte son contenu et les bouts de ses flèches, comme une membrane qu'on tire.
    pub(super) fn translation_de(
        &self,
        board_id: &str,
        emport: &super::membranes::Emport,
        dossiers: &super::choix::Choix,
        delta: (f64, f64),
    ) -> Option<Edit> {
        let sel = SelectionSets {
            images: emport.images.iter().map(String::as_str).collect(),
            annotations: emport.annotations.iter().map(String::as_str).collect(),
            folders: dossiers.iter().map(String::as_str).collect(),
        };
        let b = self.project.boards.iter().find(|b| b.id == board_id)?;
        let rangs = |oui: &dyn Fn(usize) -> bool, n: usize| -> Vec<u32> {
            (0..n).filter(|&i| oui(i)).map(|i| i as u32).collect()
        };
        let images = rangs(
            &|i| sel.images.contains(b.images[i].id.as_str()) && !b.images[i].locked,
            b.images.len(),
        );
        let mut annotations = Vec::new();
        let mut bouts = Vec::new();
        for (i, ann) in b.annotations.iter().enumerate() {
            if sel.annotations.contains(ann.id()) {
                annotations.push(i as u32);
                continue;
            }
            let quels = bouts_qui_suivent(ann, &sel);
            if quels.suit() {
                bouts.push((i as u32, quels));
            }
        }
        let folders = rangs(
            &|i| sel.folders.contains(b.folders[i].id.as_str()),
            b.folders.len(),
        );
        // Ce qui bouge s'arrête au bord du monde (fiche 405 § 6.4) : le vecteur, pas les places.
        let emporte = boite_emportee(b, (&images, &annotations, &folders));
        let delta = emporte.map_or(delta, |e| crate::monde::borner_le_deplacement(e, delta));
        Some(Edit::Translation {
            board: board_id.to_string(),
            delta,
            images,
            annotations,
            folders,
            bouts,
        })
    }

    /// **La translation de ces images**, et d'elles seules — ni les flèches qui les touchent ne
    /// suivent : leur bout se recalcule à l'image (STORYBOARD-1). Les verrouillées restent.
    pub(super) fn translation_des_images(&self, board_id: &str, ids: &[String]) -> Option<Edit> {
        let b = self.project.boards.iter().find(|b| b.id == board_id)?;
        let images = (0..b.images.len())
            .filter(|&i| ids.contains(&b.images[i].id) && !b.images[i].locked)
            .map(|i| i as u32)
            .collect();
        Some(Edit::Translation {
            board: board_id.to_string(),
            delta: (0.0, 0.0),
            images,
            annotations: Vec::new(),
            folders: Vec::new(),
            bouts: Vec::new(),
        })
    }

    pub fn duplicate_selected(&mut self, board_id: &str) {
        if self.selected_image_ids.is_empty() && self.selected_annotation_ids.is_empty() {
            return;
        }
        let (mut new_imgs, mut new_anns) = self.clone_selection(board_id);
        const OFFSET: f64 = ECART_D_UNE_COPIE;

        for img in &mut new_imgs {
            img.id = self.generate_id("img");
            img.x += OFFSET;
            img.y += OFFSET;
            img.reserve = img.reserve.d_une_copie();
        }
        for ann in &mut new_anns {
            let prefix = if matches!(ann, Annotation::Arrow { .. }) {
                "arrow"
            } else {
                "ann"
            };
            let fresh = self.generate_id(prefix);
            set_annotation_id(ann, fresh);
            ann.translate(OFFSET, OFFSET);
            *ann.reserve_mut() = ann.reserve().d_une_copie();
        }

        self.selected_image_ids = new_imgs.iter().map(|i| i.id.clone()).collect();
        self.selected_annotation_ids = new_anns.iter().map(|a| a.id().to_string()).collect();

        let mut edits = Vec::new();
        if let Some(b) = self.project.boards.iter_mut().find(|b| b.id == board_id) {
            for img in new_imgs {
                let index = b.images.len();
                b.images.push(img.clone());
                edits.push(Edit::Image {
                    board: board_id.to_string(),
                    slot: Slot::inserted(index, img),
                });
            }
            for ann in new_anns {
                let index = b.annotations.len();
                b.annotations.push(ann.clone());
                edits.push(Edit::Annotation {
                    board: board_id.to_string(),
                    slot: Slot::inserted(index, ann),
                });
            }
        }
        self.record_as_one_gesture(edits);
    }

    /// Copies brutes des éléments sélectionnés, avant réattribution d'identifiants.
    fn clone_selection(&self, board_id: &str) -> (Vec<BoardImage>, Vec<Annotation>) {
        let mut imgs = Vec::new();
        let mut anns = Vec::new();
        if let Some(b) = self.project.boards.iter().find(|b| b.id == board_id) {
            for id in &self.selected_image_ids {
                if let Some(img) = b.images.iter().find(|i| &i.id == id) {
                    imgs.push(img.clone());
                }
            }
            for id in &self.selected_annotation_ids {
                if let Some(ann) = b.annotations.iter().find(|a| a.id() == id) {
                    anns.push(ann.clone());
                }
            }
        }
        (imgs, anns)
    }

    /// Bascule le verrou des images sélectionnées, et rend l'état appliqué.
    ///
    /// Une bascule **de groupe** : tant qu'il reste une image déverrouillée, tout se
    /// verrouille ; ce n'est qu'une fois tout verrouillé qu'un second geste libère. Basculer
    /// chaque image séparément scinderait une sélection mixte en deux moitiés qui s'inversent
    /// à chaque appui, et le raccourci cesserait de vouloir dire quelque chose.
    ///
    /// Rend `None` si aucune image n'est sélectionnée — un dossier ou une carte ne porte pas
    /// de verrou, la référence n'en donne qu'aux images.
    pub fn toggle_lock_selection(&mut self, board_id: &str) -> Option<bool> {
        let sel = selection_sets_de(
            &self.selected_image_ids,
            &self.selected_annotation_ids,
            &self.selected_folder_ids,
        );
        if sel.images.is_empty() {
            return None;
        }
        let b = self.project.boards.iter_mut().find(|b| b.id == board_id)?;
        let bid = b.id.clone();

        let mut visees: Vec<usize> = Vec::new();
        let mut toutes_verrouillees = true;
        for (i, img) in b.images.iter().enumerate() {
            if sel.images.contains(img.id.as_str()) {
                toutes_verrouillees &= img.locked;
                visees.push(i);
            }
        }
        if visees.is_empty() {
            return None;
        }
        let locked = !toutes_verrouillees;

        let mut edits = Vec::new();
        for i in visees {
            let img = &mut b.images[i];
            if img.locked == locked {
                continue;
            }
            let before = img.clone();
            img.locked = locked;
            edits.push(Edit::Image {
                board: bid.clone(),
                slot: Slot::changed(i, before, img.clone()),
            });
        }
        if !edits.is_empty() {
            self.record_as_one_gesture(edits);
        }
        Some(locked)
    }

    ///
    /// **Un seul geste** (fiche 51 § 2) : les images, les annotations et le dossier partaient
    /// chacun dans le leur, et un `Ctrl+Z` après la suppression d'une sélection mêlée n'en
    /// rendait qu'une partie — le reste attendait un second `Ctrl+Z` que rien n'annonçait.
    pub fn delete_selected(&mut self, board_id: &str) {
        let ouvert = self.journal.is_open();
        if !ouvert {
            self.retenir_les_arretees();
            self.journal.begin();
        }
        self.supprimer_la_selection(board_id);
        if !ouvert {
            self.rendre_les_places();
            self.retirer_les_perimes();
        }
        if !ouvert && self.journal.end() {
            self.geste_ecrit();
        }
    }

    fn supprimer_la_selection(&mut self, board_id: &str) {
        let imgs = self.selected_image_ids.clone();
        let anns = self.selected_annotation_ids.clone();
        let dossiers = self.selected_folder_ids.clone();

        if !imgs.is_empty() {
            let refs: Vec<&str> = imgs.iter().map(|s| s.as_str()).collect();
            self.remove_images(board_id, &refs);
        }
        if !anns.is_empty() {
            let refs: Vec<&str> = anns.iter().map(|s| s.as_str()).collect();
            self.remove_annotations(board_id, &refs);
        }
        if !dossiers.is_empty() {
            let refs: Vec<&str> = dossiers.iter().map(|s| s.as_str()).collect();
            self.remove_folders(board_id, &refs);
        }
    }
}

fn set_annotation_id(ann: &mut Annotation, new_id: String) {
    match ann {
        Annotation::Text { id, .. }
        | Annotation::Sticky { id, .. }
        | Annotation::Membrane { id, .. }
        | Annotation::Arrow { id, .. } => *id = new_id,
    }
}

/// R-12 — une flèche non sélectionnée suit l'extrémité dont le nœud, lui, bouge.
/// Vrai si cette extrémité est attachée à un nœud que le geste déplace.
fn end_follows(id: &Option<String>, sel: &SelectionSets<'_>) -> bool {
    id.as_deref()
        .is_some_and(|s| sel.annotations.contains(s) || sel.images.contains(s))
}

/// Vrai si cette annotation est une flèche dont au moins une extrémité suit la sélection.
/// Quelles extrémités d'une flèche suivent la sélection.
///
/// La question « est-ce que ça suit » et la question « qu'est-ce qui suit » étaient posées
/// séparément, à deux endroits, sur les mêmes données. Les réunir supprime une divergence
/// possible : ce qui décide du déplacement est exactement ce qui est inscrit au journal.
fn bouts_qui_suivent(ann: &Annotation, sel: &SelectionSets<'_>) -> Bouts {
    match ann {
        Annotation::Arrow {
            source_id,
            target_id,
            ..
        } => Bouts {
            origine: end_follows(source_id, sel),
            cible: end_follows(target_id, sel),
        },
        _ => Bouts {
            origine: false,
            cible: false,
        },
    }
}

impl Store {
    /// **Les images qu'un rangement doit toucher** : la sélection, ou tout le tableau si
    /// elle est vide (ORDONNER-1).
    ///
    /// # Pourquoi cette règle vit ici et non dans le panneau
    ///
    /// « Une sélection vide veut dire tout le tableau » est une règle **métier**, pas une
    /// commodité d'affichage : c'est elle qui décide de ce qu'un geste modifie. La laisser
    /// dans le desktop obligeait celui-ci à lire `board.images` et `selected_image_ids` pour
    /// la reconstituer, et deux endroits qui reconstituent la même règle finissent par ne
    /// plus la dire pareil.
    ///
    /// Le panneau rangeait d'ailleurs **tout** le tableau quoi qu'on ait sélectionné :
    /// choisir douze images pour les aligner et voir les quatre cents autres se réarranger
    /// avec elles n'est pas une maladresse, c'est une fonction qui détruit un travail qu'on
    /// ne lui avait pas confié.
    pub fn images_a_organiser(&self) -> Vec<BoardImage> {
        let Some(board) = self.active_board() else {
            return Vec::new();
        };
        if self.selected_image_ids.is_empty() {
            return board.images.clone();
        }
        board
            .images
            .iter()
            .filter(|i| self.selected_image_ids.contains(&i.id))
            .cloned()
            .collect()
    }
}
#[cfg(test)]
mod singe_tests;

/// **La boîte de ce qu'emporte une translation** (ces rangs de photos, d'annotations, de dossiers) :
/// celle que le bord du monde arrête (fiche 405 § 6.4) — au clavier comme au glisser (🐞 193).
pub(super) fn boite_emportee(
    b: &Board,
    (images, annotations, folders): (&[u32], &[u32], &[u32]),
) -> Option<Rect> {
    (images.iter().map(|&i| b.images[i as usize].bounds()))
        .chain(
            annotations
                .iter()
                .map(|&i| b.annotations[i as usize].bounds()),
        )
        .chain(folders.iter().map(|&i| b.folders[i as usize].rect()))
        .reduce(|a, r| a.union(r))
}
