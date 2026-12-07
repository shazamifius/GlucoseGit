//! Mutations réversibles portant sur les annotations et leurs miroirs.

use super::journal::{Edit, Slot};
use super::Store;
use crate::error::{CoreError, CoreResult};
use crate::types::{couleur_de_dossier, Annotation, ArrowPredicate, Point2D, StickyOperator};

/// Un réglage d'une flèche (FLECHE-3) : ce que la barre d'options d'une flèche propose.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Reglage {
    /// Courbe (`arrowType: "curved"`) ou droite (`"straight"`).
    Courbe(bool),
    /// Dans les deux sens : une pastille au départ aussi.
    DoubleSens(bool),
    /// L'épaisseur du trait, en pixels d'écran (`strokeWidth`).
    Epaisseur(f64),
    /// La relation qu'elle porte, ou aucune.
    Relation(Option<ArrowPredicate>),
}
use std::collections::HashSet;

impl Store {
    pub fn sync_annotation_size(&mut self, board_id: &str, ann_id: &str, width: f64, height: f64) {
        let Some(b) = self.project.boards.iter_mut().find(|b| b.id == board_id) else {
            return;
        };
        let Some(ann) = b.annotations.iter_mut().find(|a| a.id() == ann_id) else {
            return;
        };
        match ann {
            Annotation::Text {
                width: w,
                height: h,
                ..
            }
            | Annotation::Sticky {
                width: w,
                height: h,
                ..
            } => {
                *w = Some(width);
                *h = Some(height);
            }
            Annotation::Membrane {
                width: w,
                height: h,
                ..
            } => {
                *w = width;
                *h = height;
            }
            Annotation::Arrow { .. } => {}
        }
    }

    /// **Site migre vers le journal.**
    /// Le fichier vers lequel une **tuile** mène, s'il y en a une sous cet identifiant.
    ///
    /// Une carte de texte garde elle aussi le chemin dont elle vient — c'est vrai, et c'est
    /// utile — mais elle **s'édite** : seule une tuile, qui ne contient qu'un nom de
    /// fichier, a mieux à offrir qu'un double-clic sur ce nom. La distinction vit ici, dans
    /// le modèle qui sait ce qu'est un lanceur, plutôt que dans le geste qui l'interrogeait
    /// en deux temps (règle S, fiche 12 § 3).
    pub fn launcher_target(&self, ann_id: &str) -> Option<&str> {
        self.active_board()?
            .annotations
            .iter()
            .find_map(|a| match a {
                Annotation::Sticky {
                    id,
                    source_file: Some(path),
                    ..
                } if id == ann_id => Some(path.as_str()),
                _ => None,
            })
    }

    /// Insère un coude dans une flèche, sur le tronçon d'index `segment` (ARROW-3).
    ///
    /// Un index hors bornes est ramené à la fin plutôt que refusé : la seule façon qu'il
    /// soit hors bornes est qu'un coude ait été retiré entre le dessin de la poignée et
    /// l'appui dessus, et perdre le geste serait pire que le poser au bout.
    pub fn insert_arrow_bend(
        &mut self,
        board_id: &str,
        arrow_id: &str,
        segment: usize,
        at: (f64, f64),
    ) {
        self.update_annotation(board_id, arrow_id, |ann| {
            if let Annotation::Arrow { waypoints, .. } = ann {
                let index = segment.min(waypoints.len());
                waypoints.insert(index, Point2D { x: at.0, y: at.1 });
            }
        });
    }

    /// **Fige l'itinéraire d'une flèche en coudes** (FLECHE-5).
    ///
    /// Une flèche contourne ce qu'elle traverserait, par des étapes que le rendu calcule —
    /// entre ses coudes, si la main l'a pliée (COUDE-2). La main qui saisit une étape pour la
    /// déplacer ou la retirer fait de tout le tracé des coudes : la flèche garde la forme qu'on
    /// voyait, et devient la sienne. `etapes` sont les points intérieurs de ce tracé ; ses
    /// coudes y sont déjà. Un tracé qui n'est que ses coudes ne change rien, et le journal
    /// n'écrit pas un geste qui ne change rien.
    pub fn figer_arrow_route(&mut self, board_id: &str, arrow_id: &str, etapes: &[(f64, f64)]) {
        // Rien à figer : une flèche droite, ou un geste qui a déjà figé.
        if etapes.is_empty() {
            return;
        }
        self.update_annotation(board_id, arrow_id, |ann| {
            if let Annotation::Arrow { waypoints, .. } = ann {
                *waypoints = etapes.iter().map(|p| Point2D { x: p.0, y: p.1 }).collect();
            }
        });
    }

    /// Déplace un coude de flèche. Un index inconnu ne fait rien.
    pub fn move_arrow_bend(&mut self, board_id: &str, arrow_id: &str, bend: usize, to: (f64, f64)) {
        self.update_annotation(board_id, arrow_id, |ann| {
            if let Annotation::Arrow { waypoints, .. } = ann {
                if let Some(point) = waypoints.get_mut(bend) {
                    *point = Point2D { x: to.0, y: to.1 };
                }
            }
        });
    }

    /// **Redresse les flèches nommées** : tous leurs coudes partent, et chacune reprend le
    /// chemin que Glucose lui trace (FLECHE-5). Le geste qui retire d'un coup ce que des
    /// double-clics retiraient un à un — sa capture du 17/11 : *« aucun système permettant de
    /// supprimer des points orange d'une flèche »*.
    pub fn redresser_les_fleches(&mut self, board_id: &str, fleches: &[String]) {
        for id in fleches {
            self.update_annotation(board_id, id, |ann| {
                if let Annotation::Arrow { waypoints, .. } = ann {
                    waypoints.clear();
                }
            });
        }
    }

    /// Retire un coude de flèche. Un index inconnu ne fait rien.
    pub fn remove_arrow_bend(&mut self, board_id: &str, arrow_id: &str, bend: usize) {
        self.update_annotation(board_id, arrow_id, |ann| {
            if let Annotation::Arrow { waypoints, .. } = ann {
                if bend < waypoints.len() {
                    waypoints.remove(bend);
                }
            }
        });
    }

    /// Pose — ou retire — le prédicat sémantique de chaque flèche nommée.
    pub fn set_arrow_predicate(
        &mut self,
        board_id: &str,
        ids: &[String],
        predicate: Option<ArrowPredicate>,
    ) -> usize {
        self.regler_les_fleches(board_id, ids, Reglage::Relation(predicate))
    }

    /// **Règle chaque flèche nommée** — sa forme, son sens, son épaisseur, sa relation
    /// (FLECHE-3). Le seul chemin par lequel ces réglages s'écrivent : la barre d'options et
    /// les chiffres du clavier y passent tous deux.
    ///
    /// Rend le nombre de flèches touchées : ce qui n'est pas une flèche est **ignoré** et
    /// non refusé, pour qu'un geste posé sur une sélection mêlée serve quand même à ce
    /// qu'il peut servir. L'appelant sait alors quoi dire.
    pub fn regler_les_fleches(
        &mut self,
        board_id: &str,
        ids: &[String],
        reglage: Reglage,
    ) -> usize {
        let mut touchees = 0;
        for id in ids {
            let mut est_une_fleche = false;
            self.update_annotation(board_id, id, |ann| {
                let Annotation::Arrow {
                    arrow_type,
                    arrow_bidirectional,
                    stroke_width,
                    predicate,
                    ..
                } = ann
                else {
                    return;
                };
                est_une_fleche = true;
                match reglage {
                    // Les deux valeurs de Glucose Tauri : un document écrit ici s'y relit.
                    Reglage::Courbe(courbe) => {
                        *arrow_type = Some(if courbe { "curved" } else { "straight" }.to_string());
                    }
                    Reglage::DoubleSens(oui) => *arrow_bidirectional = oui,
                    Reglage::Epaisseur(e) => *stroke_width = Some(e),
                    Reglage::Relation(p) => *predicate = p,
                }
            });
            touchees += usize::from(est_une_fleche);
        }
        touchees
    }

    /// **OPERATEUR-1 — un post-it devient un opérateur, ou redevient un papier** (fiche 98) :
    /// ET, OU, MAIS, PARCE QUE (`Alt+1` à `Alt+4` de Glucose Tauri), ou aucun (`Alt+0`).
    ///
    /// Le dessin existait (une pilule, fiche 06 § 5.3), le geste non. Un opérateur **a la taille
    /// de son mot** : sa boîte retombe à la naissance d'une pilule (`Annotation::size`), et un
    /// papier retrouvé, à celle d'un papier neuf — la taille d'avant reste à `Ctrl+Z`. Le texte
    /// n'est jamais touché : il reparaît quand le post-it redevient un papier. Ce qui n'est pas
    /// un post-it, ou porte déjà cet opérateur, est ignoré ; rend combien en ont changé.
    pub fn poser_l_operateur(
        &mut self,
        board_id: &str,
        ids: &[String],
        voulu: Option<StickyOperator>,
    ) -> usize {
        let mut changes = 0;
        for id in ids {
            let deja = |a: &Annotation| match a {
                Annotation::Sticky { operator, .. } => *operator == voulu,
                _ => true,
            };
            if self.project.annotation(board_id, id).is_none_or(deja) {
                continue;
            }
            self.update_annotation(board_id, id, |ann| {
                if let Annotation::Sticky {
                    operator,
                    width,
                    height,
                    ..
                } = ann
                {
                    (*operator, *width, *height) = (voulu, None, None);
                }
            });
            changes += 1;
        }
        changes
    }

    /// **COULEUR-1 — colorer chaque nœud nommé** (fiche 98), ou lui rendre sa couleur par
    /// défaut (`None`). Ce que « sa couleur » veut dire dépend de la sorte, et seul le noyau le
    /// sait : le papier d'un post-it (Glucose Tauri changeait son fond, `bgColor`), la teinte
    /// d'une membrane, la lueur d'un texte (qui l'emporte sur celle que l'IA lui donne). Ce qui ne
    /// se colore pas ([`Annotation::se_colore`]) est ignoré ; rend combien ont changé.
    pub fn colorer(&mut self, board_id: &str, ids: &[String], couleur: Option<&str>) -> usize {
        let voulue = couleur.map(str::to_string);
        let mut changes = 0;
        for id in ids {
            let deja = |a: &Annotation| match a {
                _ if !a.se_colore() => true,
                Annotation::Sticky { bg_color: c, .. }
                | Annotation::Membrane { color: c, .. }
                | Annotation::Text { color: c, .. } => *c == voulue,
                Annotation::Arrow { .. } => true,
            };
            if self.project.annotation(board_id, id).is_none_or(deja) {
                continue;
            }
            self.update_annotation(board_id, id, |ann| match ann {
                Annotation::Sticky { bg_color: c, .. }
                | Annotation::Membrane { color: c, .. }
                | Annotation::Text { color: c, .. } => c.clone_from(&voulue),
                Annotation::Arrow { .. } => {}
            });
            changes += 1;
        }
        changes
    }

    /// **Colore tout ce qui est choisi et se colore** (COULEUR-1), le dossier choisi compris : sa
    /// couleur par défaut est celle de sa naissance. Rend combien ont changé ; l'appelant en fait
    /// un geste.
    pub fn colorer_la_selection(&mut self, couleur: Option<&str>) -> usize {
        let board = self.project.active_board_id.clone();
        let ids: Vec<String> = self
            .selected_colorables()
            .iter()
            .map(|a| a.id().to_string())
            .collect();
        let changes = self.colorer(&board, &ids, couleur);
        let voulue = couleur.unwrap_or(crate::types::COULEUR_DE_NAISSANCE);
        // La teinte change, l'opacité que le dossier porte reste (OPACITE-1).
        changes + self.recolorer_les_dossiers_choisis(|f| couleur_de_dossier(voulue, f.opacite()))
    }

    /// **OPACITE-1 — l'opacité du corps de chaque dossier choisi**, sur 255 (sa note du 23/11,
    /// fiche 133) ; leur teinte ne change pas. Rend combien ont changé ; l'appelant en fait un
    /// geste.
    pub fn opacifier_la_selection(&mut self, opacite: u8) -> usize {
        self.recolorer_les_dossiers_choisis(|f| couleur_de_dossier(f.teinte(), opacite))
    }

    /// Donne à chaque dossier choisi la couleur que `voulue` lui calcule, s'il ne l'a pas déjà.
    fn recolorer_les_dossiers_choisis(
        &mut self,
        voulue: impl Fn(&crate::types::CanvasFolder) -> String,
    ) -> usize {
        let board = self.project.active_board_id.clone();
        let a_changer: Vec<(String, String)> = self
            .dossiers_choisis()
            .into_iter()
            .map(|f| (f, voulue(f)))
            .filter(|(f, c)| f.color != *c)
            .map(|(f, c)| (f.id.clone(), c))
            .collect();
        let changes = a_changer.len();
        for (id, couleur) in a_changer {
            self.update_folder(&board, &id, |f| f.color = couleur);
        }
        changes
    }

    pub fn add_annotation(&mut self, board_id: &str, ann: Annotation) {
        let id = ann.id().to_string();
        let Some(b) = self.project.boards.iter_mut().find(|b| b.id == board_id) else {
            return;
        };
        let index = b.annotations.len();
        b.annotations.push(ann);
        // Posée dans une membrane, elle lui appartient dès sa naissance (MEMB-1).
        if let Some(m) = super::membranes::membrane_d_accueil(b, &id) {
            b.annotations[index].set_membrane_id(Some(m));
        }
        let ann = b.annotations[index].clone();

        self.record_edit(Edit::Annotation {
            board: board_id.to_string(),
            slot: Slot::inserted(index, ann),
        });
        self.select_annotation(id, false);
    }

    /// Modifie une annotation, et fait suivre les fleches qui y sont attachees (R-12).
    ///
    /// **Site migre vers le journal.** L'annotation modifiee et chaque fleche deplacee
    /// forment un seul geste : un Ctrl+Z remet le tout. Une fleche n'est clonee que si elle
    /// est effectivement attachee, donc le cout suit le nombre de voisins et non la taille
    /// du board.
    pub fn update_annotation<F: FnOnce(&mut Annotation)>(
        &mut self,
        board_id: &str,
        id: &str,
        f: F,
    ) {
        let mut edits = Vec::new();
        let Some(b) = self.project.boards.iter_mut().find(|b| b.id == board_id) else {
            return;
        };
        let bid = b.id.clone();
        let Some(i) = b.annotations.iter().position(|a| a.id() == id) else {
            return;
        };

        let before = b.annotations[i].clone();
        f(&mut b.annotations[i]);
        let after = b.annotations[i].clone();
        let (nx, ny) = (after.x(), after.y());
        edits.push(Edit::Annotation {
            board: bid.clone(),
            slot: Slot::changed(i, before, after),
        });

        // Suivi des fleches connectees (R-12).
        for (j, a) in b.annotations.iter_mut().enumerate() {
            let attached = match a {
                Annotation::Arrow {
                    source_id,
                    target_id,
                    ..
                } => source_id.as_deref() == Some(id) || target_id.as_deref() == Some(id),
                _ => false,
            };
            if !attached {
                continue;
            }
            let before = a.clone();
            if let Annotation::Arrow {
                source_id,
                target_id,
                x,
                y,
                x2,
                y2,
                ..
            } = a
            {
                if source_id.as_deref() == Some(id) {
                    *x = nx;
                    *y = ny;
                }
                if target_id.as_deref() == Some(id) {
                    *x2 = nx;
                    *y2 = ny;
                }
            }
            edits.push(Edit::Annotation {
                board: bid.clone(),
                slot: Slot::changed(j, before, a.clone()),
            });
        }

        self.record_as_one_gesture(edits);
    }

    /// Supprime des annotations, et avec elles les fleches devenues orphelines
    /// ([`ce_qui_part`]).
    ///
    /// **Site migre vers le journal.** Un seul parcours arriere : une annotation part si elle
    /// est de celles qui partent. Parcourir a l'envers rend les index valides a la
    /// reinsertion (voir `remove_images`).
    pub fn remove_annotations(&mut self, _board_id: &str, ids: &[&str]) {
        let partent = ce_qui_part(&self.project.boards, ids);
        let id_set: HashSet<&str> = partent.iter().map(String::as_str).collect();
        let doomed = |a: &Annotation| id_set.contains(a.id());

        // Une membrane emporte ses rideaux (BOARDS-1, fiche 277) : les onglets se lisent avant
        // qu'elle parte — après, son rideau n'aurait plus de parent et passerait pour un onglet.
        let une_membrane = (self.project.boards.iter())
            .flat_map(|b| &b.annotations)
            .any(|a| matches!(a, Annotation::Membrane { .. }) && id_set.contains(a.id()));
        let onglets = une_membrane.then(|| super::boards::racines(&self.project.boards));
        let mut edits = Vec::new();
        for b in &mut self.project.boards {
            // Le cadre part, son contenu reste : à la membrane qui le contenait (MEMB-1).
            edits.extend(super::membranes::liberer_les_membres(b, &id_set));
            for i in (0..b.annotations.len()).rev() {
                if doomed(&b.annotations[i]) {
                    let ann = b.annotations.remove(i);
                    edits.push(Edit::Annotation {
                        board: b.id.clone(),
                        slot: Slot::removed(i, ann),
                    });
                }
            }
        }
        if let Some(onglets) = onglets {
            edits.extend(self.retirer_l_inatteignable(&onglets));
        }

        self.record_as_one_gesture(edits);
        self.selected_annotation_ids.clear();
    }

    /// Crée un miroir d'une annotation, ou dit pourquoi il n'a pas pu (R-35).
    pub fn try_mirror_annotation(
        &mut self,
        board_id: &str,
        id: &str,
        x: f64,
        y: f64,
    ) -> CoreResult<String> {
        let source = self
            .project
            .boards
            .iter()
            .find(|b| b.id == board_id)
            .ok_or_else(|| CoreError::BoardNotFound(board_id.to_string()))?
            .annotations
            .iter()
            .find(|a| a.id() == id)
            .ok_or_else(|| CoreError::AnnotationNotFound(id.to_string()))?
            .clone();

        let mid = self.generate_id("mirror");
        let mirror = build_mirror(source, &mid, id, x, y);

        if let Some(b) = self.project.boards.iter_mut().find(|b| b.id == board_id) {
            let index = b.annotations.len();
            b.annotations.push(mirror.clone());
            self.record_edit(Edit::Annotation {
                board: board_id.to_string(),
                slot: Slot::inserted(index, mirror),
            });
        }
        Ok(mid)
    }

    /// Enveloppe silencieuse de [`Store::try_mirror_annotation`].
    #[deprecated(note = "R-35 : l'échec est silencieux. Utiliser `try_mirror_annotation`.")]
    pub fn mirror_annotation(
        &mut self,
        board_id: &str,
        id: &str,
        x: f64,
        y: f64,
    ) -> Option<String> {
        self.try_mirror_annotation(board_id, id, x, y).ok()
    }
}

/// Copie d'une annotation déposée en (x, y) et reliée à sa source par `mirror_of`.
///
/// Une flèche n'a pas de `mirror_of` : elle est translatée en bloc pour conserver sa forme.
fn build_mirror(
    source: Annotation,
    mirror_id: &str,
    origin_id: &str,
    x: f64,
    y: f64,
) -> Annotation {
    let mut m = source;
    let mut arrow_delta = None;
    match &mut m {
        Annotation::Text {
            id,
            x: ax,
            y: ay,
            mirror_of,
            ..
        }
        | Annotation::Sticky {
            id,
            x: ax,
            y: ay,
            mirror_of,
            ..
        }
        | Annotation::Membrane {
            id,
            x: ax,
            y: ay,
            mirror_of,
            ..
        } => {
            *id = mirror_id.to_string();
            *ax = x;
            *ay = y;
            *mirror_of = Some(origin_id.to_string());
        }
        Annotation::Arrow {
            id, x: ax, y: ay, ..
        } => {
            *id = mirror_id.to_string();
            arrow_delta = Some((x - *ax, y - *ay));
        }
    }
    if let Some((dx, dy)) = arrow_delta {
        m.translate(dx, dy);
    }
    m
}

/// **Ce qui part avec ces nœuds** : eux, et chaque flèche dont un bout touche ce qui part —
/// jusqu'au bout de la chaîne : une flèche qui vise une flèche qui part, part aussi. Une seule
/// passe laissait la seconde viser un absent (le singe l'a trouvé, fiche 230 § 4).
pub(super) fn ce_qui_part(boards: &[crate::types::Board], ids: &[&str]) -> HashSet<String> {
    let mut partent: HashSet<String> = ids.iter().map(|s| s.to_string()).collect();
    loop {
        let avant = partent.len();
        for a in boards.iter().flat_map(|b| &b.annotations) {
            if let Annotation::Arrow {
                source_id,
                target_id,
                ..
            } = a
            {
                let bouts = [source_id, target_id].into_iter().flatten();
                if bouts.into_iter().any(|b| partent.contains(b.as_str())) {
                    partent.insert(a.id().to_string());
                }
            }
        }
        if partent.len() == avant {
            return partent;
        }
    }
}

#[cfg(test)]
mod singe_tests;
#[cfg(test)]
mod tests;
