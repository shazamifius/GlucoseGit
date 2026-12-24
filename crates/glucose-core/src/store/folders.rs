//! Dossiers de canevas et boards enfants.
//!
//! INVARIANT FOLD-1 — un dossier possède un board enfant, et les éléments capturés à sa
//! création y sont stockés en coordonnées RELATIVES au coin haut-gauche du dossier. C'est ce
//! qui permet de déplacer un dossier sans toucher à son contenu.

use super::journal::{Edit, Slot, Whole};
use super::Store;
use crate::error::{CoreError, CoreResult};
use crate::types::{Annotation, Board, BoardImage, CanvasFolder};
use std::collections::HashSet;

/// Contenu extrait du board parent au moment où un dossier est créé par-dessus lui.
#[derive(Default)]
struct CapturedContent {
    images: Vec<BoardImage>,
    annotations: Vec<Annotation>,
}

impl Store {
    /// Crée un dossier et y aspire ce qui tombe sous son emprise.
    ///
    /// **Site migré vers le journal.** Le geste est composite — du contenu quitte le board
    /// parent, un dossier y apparaît, un sous-board naît — et forme une seule entrée. Les
    /// éditions sont consignées dans l'ordre où elles sont faites ; l'inversion les rejoue
    /// à l'envers, ce qui remet le contenu à sa place avant que le dossier ne reparte.
    pub fn create_folder(&mut self, parent_board_id: &str, mut folder: CanvasFolder) {
        if folder.id.is_empty() {
            folder.id = self.generate_id("folder");
        }
        let child_board_id = self.nommer_depuis(parent_board_id);
        folder.child_board_id = child_board_id.clone();

        let mut edits = Vec::new();
        let captured = self.capture_content_under(parent_board_id, &folder, &mut edits);

        if let Some(par) = self
            .project
            .boards
            .iter_mut()
            .find(|b| b.id == parent_board_id)
        {
            let index = par.folders.len();
            par.folders.push(folder.clone());
            edits.push(Edit::Folder {
                board: parent_board_id.to_string(),
                slot: Slot::inserted(index, folder.clone()),
            });
        }

        let mut child_board = Board::new(&child_board_id, &folder.name);
        child_board.images = captured.images;
        child_board.annotations = captured.annotations;
        let at = self.project.boards.len();
        self.project.boards.push(child_board.clone());
        edits.push(Edit::Board {
            slot: Slot::inserted(at, child_board),
        });

        self.record_as_one_gesture(edits);
    }

    /// Retire du board parent tout ce qui tombe dans l'emprise du dossier et le rend en
    /// coordonnées relatives (FOLD-1).
    fn capture_content_under(
        &mut self,
        parent_board_id: &str,
        folder: &CanvasFolder,
        edits: &mut Vec<Edit>,
    ) -> CapturedContent {
        let (fx0, fy0) = (folder.x, folder.y);
        let (fx1, fy1) = (folder.x + folder.width, folder.y + folder.height);
        let inside = |cx: f64, cy: f64| cx >= fx0 && cx <= fx1 && cy >= fy0 && cy <= fy1;

        let mut out = CapturedContent::default();
        let Some(par) = self
            .project
            .boards
            .iter_mut()
            .find(|b| b.id == parent_board_id)
        else {
            return out;
        };

        let img_ids: HashSet<String> = par
            .images
            .iter()
            .filter(|i| inside(i.x, i.y))
            .map(|i| i.id.clone())
            .collect();
        let mut ann_ids: HashSet<String> = par
            .annotations
            .iter()
            .filter(|a| !matches!(a, Annotation::Arrow { .. }) && inside(a.x(), a.y()))
            .map(|a| a.id().to_string())
            .collect();
        let pris = |id: &str| img_ids.contains(id) || ann_ids.contains(id);
        let fleches = fleches_qui_suivent_leurs_bouts(par, &pris, &inside);
        let pris_ou_entree = |id: &str| pris(id) || fleches.get(id) == Some(&true);
        rebrancher_celles_qui_restent(
            par,
            &fleches,
            &pris_ou_entree,
            (parent_board_id, &folder.id),
            edits,
        );
        ann_ids.extend(fleches.into_iter().filter(|(_, e)| *e).map(|(id, _)| id));

        // Parcours arrière : les index consignés restent valides à la réinsertion, comme
        // pour `remove_images`. Le contenu capturé est ensuite remis à l'endroit, puisque
        // `out` doit rester dans l'ordre d'origine.
        for i in (0..par.images.len()).rev() {
            if !img_ids.contains(&par.images[i].id) {
                continue;
            }
            let original = par.images.remove(i);
            edits.push(Edit::Image {
                board: parent_board_id.to_string(),
                slot: Slot::removed(i, original.clone()),
            });
            let mut moved = original;
            moved.x -= fx0;
            moved.y -= fy0;
            out.images.push(moved);
        }
        for i in (0..par.annotations.len()).rev() {
            if !ann_ids.contains(par.annotations[i].id()) {
                continue;
            }
            let original = par.annotations.remove(i);
            edits.push(Edit::Annotation {
                board: parent_board_id.to_string(),
                slot: Slot::removed(i, original.clone()),
            });
            let mut moved = original;
            moved.translate(-fx0, -fy0);
            out.annotations.push(moved);
        }
        out.images.reverse();
        out.annotations.reverse();
        out
    }

    pub fn create_folder_with_content(
        &mut self,
        parent_board_id: &str,
        mut folder: CanvasFolder,
        seed_annotations: Vec<Annotation>,
    ) -> String {
        let folder_id = if folder.id.is_empty() {
            self.generate_id("folder")
        } else {
            folder.id.clone()
        };
        let child_board_id = self.nommer_depuis(parent_board_id);
        folder.id = folder_id.clone();
        folder.child_board_id = child_board_id.clone();

        let mut child_board = Board::new(&child_board_id, &folder.name);
        child_board.annotations = seed_annotations;
        let at = self.project.boards.len();
        self.project.boards.push(child_board.clone());
        let mut edits = vec![Edit::Board {
            slot: Slot::inserted(at, child_board),
        }];

        if let Some(par) = self
            .project
            .boards
            .iter_mut()
            .find(|b| b.id == parent_board_id)
        {
            let index = par.folders.len();
            par.folders.push(folder.clone());
            edits.push(Edit::Folder {
                board: parent_board_id.to_string(),
                slot: Slot::inserted(index, folder),
            });
        }

        self.record_as_one_gesture(edits);
        folder_id
    }

    pub fn update_folder<F: FnOnce(&mut CanvasFolder)>(
        &mut self,
        parent_board_id: &str,
        id: &str,
        f: F,
    ) {
        let Some(b) = self
            .project
            .boards
            .iter_mut()
            .find(|b| b.id == parent_board_id)
        else {
            return;
        };
        let Some(i) = b.folders.iter().position(|fld| fld.id == id) else {
            return;
        };
        let before = b.folders[i].clone();
        f(&mut b.folders[i]);
        let after = b.folders[i].clone();
        self.record_edit(Edit::Folder {
            board: parent_board_id.to_string(),
            slot: Slot::changed(i, before, after),
        });
    }

    /// Supprime ces dossiers de ce tableau, et ce qu'on n'atteint plus sans eux (BOARDS-1) :
    /// le contenu d'un dossier part, sauf si un miroir le tient encore ; celui des dossiers
    /// qu'il contenait part avec lui.
    pub fn remove_folders(&mut self, parent_board_id: &str, ids: &[&str]) {
        let id_set: HashSet<&str> = ids.iter().copied().collect();
        let onglets = super::boards::racines(&self.project.boards);
        let mut edits = Vec::new();
        // Les flèches qui partent avec eux, toute la chaîne : sans cela, elles viseraient un
        // dossier absent (graine 13329).
        let partent = super::annotations::ce_qui_part(&self.project.boards, ids);

        if let Some(par) = self
            .project
            .boards
            .iter_mut()
            .find(|b| b.id == parent_board_id)
        {
            for i in (0..par.folders.len()).rev() {
                if !id_set.contains(par.folders[i].id.as_str()) {
                    continue;
                }
                let removed = par.folders.remove(i);
                edits.push(Edit::Folder {
                    board: parent_board_id.to_string(),
                    slot: Slot::removed(i, removed),
                });
            }
        }

        for b in &mut self.project.boards {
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

        // Un sous-board supprimé emporte tout son contenu : l'entrée est lourde, et c'est
        // exactement la taille de ce que le geste détruit (JRN-1).
        edits.extend(self.retirer_l_inatteignable(&onglets));
        // Les flèches du tableau parent qui visaient ce qui était dans le dossier, aussi.
        edits.extend(super::journal::partage::ramasser_les_fleches_orphelines(
            &mut self.project,
        ));

        let actif = &self.project.active_board_id;
        if !self.project.boards.iter().any(|b| &b.id == actif) {
            let before = self.project.active_board_id.clone();
            self.project.active_board_id = parent_board_id.to_string();
            edits.push(Edit::ActiveBoard {
                whole: Whole::new(before, parent_board_id.to_string()),
            });
        }

        self.record_as_one_gesture(edits);
    }

    /// Crée un miroir de dossier, ou dit pourquoi il n'a pas pu (R-35).
    pub fn try_mirror_folder(
        &mut self,
        parent_board_id: &str,
        folder_id: &str,
        x: f64,
        y: f64,
    ) -> CoreResult<String> {
        let source = self
            .project
            .boards
            .iter()
            .find(|b| b.id == parent_board_id)
            .ok_or_else(|| CoreError::BoardNotFound(parent_board_id.to_string()))?
            .folders
            .iter()
            .find(|f| f.id == folder_id)
            .ok_or_else(|| CoreError::FolderNotFound(folder_id.to_string()))?
            .clone();

        let mid = self.generate_id("mirror-folder");
        let mut mirrored = source;
        mirrored.id = mid.clone();
        mirrored.x = x;
        mirrored.y = y;
        mirrored.mirror_of = Some(folder_id.to_string());

        if let Some(b) = self
            .project
            .boards
            .iter_mut()
            .find(|b| b.id == parent_board_id)
        {
            let index = b.folders.len();
            b.folders.push(mirrored.clone());
            self.record_edit(Edit::Folder {
                board: parent_board_id.to_string(),
                slot: Slot::inserted(index, mirrored),
            });
        }
        Ok(mid)
    }

    /// Enveloppe silencieuse de [`Store::try_mirror_folder`].
    #[deprecated(note = "R-35 : l'échec est silencieux. Utiliser `try_mirror_folder`.")]
    pub fn mirror_folder(
        &mut self,
        parent_board_id: &str,
        folder_id: &str,
        x: f64,
        y: f64,
    ) -> Option<String> {
        self.try_mirror_folder(parent_board_id, folder_id, x, y)
            .ok()
    }
}

impl Store {
    /// Combien d'éléments le tableau enfant d'un dossier contient.
    ///
    /// Le badge d'un dossier affichait `"0"`, **écrit en dur dans le rendu** : un bouton qui
    /// ment au sens le plus littéral. Le compte n'était pas difficile, il n'était réclamé
    /// nulle part — et le commentaire qui l'excusait affirmait qu'une frame ne pouvait pas le
    /// connaître, alors que la passe de dessin tient le `Store` entier.
    ///
    /// Le compte est celui de Glucose Tauri : les images, les notes — textes et pense-bêtes —
    /// et les sous-dossiers. Une flèche relie, elle ne se range pas : elle ne compte pas.
    pub fn folder_child_count(&self, child_board_id: &str) -> usize {
        let Some(board) = self.project.boards.iter().find(|b| b.id == child_board_id) else {
            return 0;
        };
        let notes = board
            .annotations
            .iter()
            .filter(|a| matches!(a, Annotation::Text { .. } | Annotation::Sticky { .. }))
            .count();
        board.images.len() + notes + board.folders.len()
    }

    /// **Le dossier choisi sur le tableau actif, et son nom** (RENOMMER-1, fiche 120) : ce que
    /// « Renommer le dossier » propose — quand un seul dossier est choisi : à deux, lequel ?
    pub fn dossier_choisi_et_son_nom(&self) -> Option<(&str, &str)> {
        let [f] = self.dossiers_choisis()[..] else {
            return None;
        };
        Some((f.id.as_str(), f.name.as_str()))
    }

    /// **RENOMMER-1 — nomme ce dossier** de ce tableau (demande du 18/11 : *« il n'y a pas de
    /// système pour nommer un dossier »*) : un seul geste, que `Ctrl+Z` défait et que le
    /// co-working porte. Un nom vide, ou le même, ne nomme rien. Rend `true` s'il a changé.
    ///
    /// **RENOMMER-2 — un nom, un seul** (fiche 133) : le tableau que le dossier ouvre portait son
    /// propre nom, « Dossier » à sa naissance, que rien ne changeait — `Ctrl+F` et les agents
    /// lisaient encore « Dossier » d'un dossier nommé « archive ». Il prend le nom du dossier,
    /// dans le même geste.
    pub fn renommer_le_dossier(&mut self, board: &str, id: &str, nom: &str) -> bool {
        let nom = nom.trim();
        let actuel = self
            .project
            .boards
            .iter()
            .find(|b| b.id == board)
            .and_then(|b| b.folders.iter().find(|f| f.id == id));
        let Some(dossier) = actuel.filter(|f| !nom.is_empty() && f.name != nom) else {
            return false;
        };
        let ouvre = dossier.child_board_id.clone();
        self.en_un_geste(|s| {
            s.update_folder(board, id, |f| f.name = nom.to_string());
            if s.project
                .boards
                .iter()
                .any(|b| b.id == ouvre && b.name != nom)
            {
                s.rename_board(&ouvre, nom);
            }
        });
        true
    }

    /// **Ce qui suit forme un seul geste** : le sien s'il n'y en a pas d'ouvert, sinon celui qui
    /// l'est (un geste d'agent) — une transaction ne s'ouvre pas dans une autre.
    pub(crate) fn en_un_geste(&mut self, f: impl FnOnce(&mut Self)) {
        let Ok(()) = self.en_un_geste_ou_rien(|s| {
            f(s);
            Ok::<(), std::convert::Infallible>(())
        });
    }

    /// **Un seul geste, ou rien** : comme `en_un_geste`, mais un refus défait ce qui était déjà
    /// fait — dans sa propre transaction ; dans un geste d'agent, `geste_d_agent` l'annule entier.
    pub(crate) fn en_un_geste_ou_rien<R, E>(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<R, E>,
    ) -> Result<R, E> {
        let ouvert = self.in_live_edit();
        if !ouvert {
            self.begin_live_edit();
        }
        let r = f(self);
        match (ouvert, r.is_ok()) {
            (true, _) => {}
            (false, true) => self.end_live_edit(),
            (false, false) => {
                self.cancel_live_edit();
            }
        }
        r
    }

    /// **MCP-DOSSIER-2 — un agent renomme un dossier ou un onglet** (demande du 23/11 : *« lorsque
    /// tu auras réparé le MCP, on pourra renommer archive »* ; une IA, le 22/11 : *« aucun outil
    /// ne permet de renommer un dossier ou un onglet »*). `id` est un dossier de ce tableau, ou un
    /// tableau : le tableau d'un dossier se renomme avec lui (RENOMMER-2). Rend la sorte renommée.
    pub fn renommer_pour_un_agent(
        &mut self,
        board: &str,
        id: &str,
        nom: &str,
    ) -> Result<&'static str, super::agents::Refus> {
        use super::agents::Refus;
        let nom = nom.trim();
        if nom.is_empty() {
            return Err(Refus::NomVide);
        }
        let ici = self
            .project
            .boards
            .iter()
            .find(|b| b.id == board)
            .is_some_and(|b| b.folders.iter().any(|f| f.id == id));
        if ici {
            self.renommer_le_dossier(board, id, nom);
            return Ok("dossier");
        }
        let Some(tableau) = self.project.boards.iter().find(|b| b.id == id) else {
            return Err(Refus::NoeudInconnu(id.to_string()));
        };
        let meme_nom = tableau.name == nom;
        // Le dossier qui ouvre ce tableau, s'il y en a un : il se renomme avec lui (RENOMMER-2).
        let dossier = self.project.boards.iter().find_map(|parent| {
            let f = parent.folders.iter().find(|f| f.child_board_id == id)?;
            Some((parent.id.clone(), f.id.clone()))
        });
        match dossier {
            Some((parent, dossier)) => {
                self.renommer_le_dossier(&parent, &dossier, nom);
                Ok("dossier")
            }
            None => {
                if !meme_nom {
                    self.rename_board(id, nom);
                }
                Ok("tableau")
            }
        }
    }
}

#[cfg(test)]
#[path = "folders/fleches_tests.rs"]
mod fleches_tests;
#[cfg(test)]
#[path = "folders/renommer_tests.rs"]
mod renommer_tests;

/// **Une flèche suit ses bouts** (graine 6813 du singe, fiche 230 § 4) : elle entre dans le
/// dossier si tous les nœuds qu'elle relie y entrent — comme un lot copié n'emporte que les
/// flèches dont il emporte les deux bouts (`relie_deux_du_lot`) ; une flèche sans nœud au bout
/// suit sa place (FOLD-1). Rend, pour chaque flèche concernée, si elle entre (`true`) ou si elle
/// reste dehors avec un bout à rebrancher sur le dossier (`false`). Sa boîte dans le rectangle
/// et ses bouts dehors, elle partait seule : orpheline dans le dossier, le lien perdu dehors.
fn fleches_qui_suivent_leurs_bouts(
    par: &Board,
    pris: &impl Fn(&str) -> bool,
    inside: &impl Fn(f64, f64) -> bool,
) -> std::collections::HashMap<String, bool> {
    let mut sort = std::collections::HashMap::new();
    // Une flèche peut viser une flèche : celle qui entre fait entrer, ou rebrancher, la suivante.
    // On repasse tant qu'une flèche de plus entre (la chaîne est finie).
    loop {
        let entrees = sort.values().filter(|e| **e).count();
        for a in &par.annotations {
            let Annotation::Arrow {
                source_id,
                target_id,
                ..
            } = a
            else {
                continue;
            };
            let bouts: Vec<&str> = [source_id, target_id]
                .into_iter()
                .flatten()
                .map(String::as_str)
                .collect();
            let dedans = bouts
                .iter()
                .filter(|b| pris(b) || sort.get(**b) == Some(&true))
                .count();
            if bouts.is_empty() {
                if inside(a.x(), a.y()) {
                    sort.insert(a.id().to_string(), true);
                }
            } else if dedans == bouts.len() {
                sort.insert(a.id().to_string(), true);
            } else if dedans > 0 {
                sort.insert(a.id().to_string(), false);
            }
        }
        if sort.values().filter(|e| **e).count() == entrees {
            return sort;
        }
    }
}

/// Les flèches qui restent dehors avec un bout dedans : chacune rebranchée sur le dossier, et
/// consignée avant les retraits — l'annulation la rend à son index d'origine.
fn rebrancher_celles_qui_restent(
    par: &mut Board,
    fleches: &std::collections::HashMap<String, bool>,
    pris: &impl Fn(&str) -> bool,
    (board, dossier): (&str, &str),
    edits: &mut Vec<Edit>,
) {
    for (i, a) in par.annotations.iter_mut().enumerate() {
        if fleches.get(a.id()) != Some(&false) {
            continue;
        }
        let avant = a.clone();
        rebrancher_sur_le_dossier(a, pris, dossier);
        edits.push(Edit::Annotation {
            board: board.to_string(),
            slot: Slot::changed(i, avant, a.clone()),
        });
    }
}

/// Le bout d'une flèche dont le nœud part dans le dossier se rebranche sur le dossier, qui
/// le tient désormais : le lien reste visible sur le tableau.
fn rebrancher_sur_le_dossier(a: &mut Annotation, pris: &impl Fn(&str) -> bool, dossier: &str) {
    let Annotation::Arrow {
        source_id,
        target_id,
        source_block_id,
        target_block_id,
        source_text_sel,
        target_text_sel,
        ..
    } = a
    else {
        return;
    };
    for (id, bloc, passage) in [
        (source_id, source_block_id, source_text_sel),
        (target_id, target_block_id, target_text_sel),
    ] {
        if id.as_deref().is_some_and(pris) {
            *id = Some(dossier.to_string());
            (*bloc, *passage) = (None, None);
        }
    }
}
#[cfg(test)]
#[path = "folders/singe_tests.rs"]
mod singe_tests;
