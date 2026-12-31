//! Navigation : board actif, viewport, pan/zoom, dossiers.
//!
//! INVARIANT UNDO-1 — aucune de ces opérations ne pousse d'entrée d'undo (règle 3.5 des
//! standards) : la navigation n'est pas une mutation du document.

use super::Store;
use crate::error::{CoreError, CoreResult};
use crate::types::{Annotation, Board, FolderTreeNode, Viewport};
use std::collections::{HashMap, HashSet};

/// Reconstruit la pile des portes menant au board actif : les dossiers traversés, et la membrane
/// dont il est un rideau — un rideau s'ouvre de sa membrane comme un dossier de son tableau
/// (RIDEAU-2, fiche 277) : le fil d'Ariane, l'onglet allumé, `Ctrl+F` et le « où » d'un agent le
/// suivent sans le savoir.
///
/// **On remonte jusqu'à un onglet, par une autre porte si l'une ramène là d'où l'on vient** (🐞 505) : un document d'avant peut porter
/// un dossier rangé dans son propre miroir, qui s'ouvre lui-même. Suivie, cette porte-là tournait 256 fois : le fil d'Ariane les
/// montrait toutes, et aucun onglet ne s'allumait. Plusieurs portes : la dernière du document, comme toujours.
pub fn build_folder_stack(boards: &[Board], active_board_id: &str) -> Vec<(String, String)> {
    let mut portes: HashMap<&str, Vec<(&str, &str)>> = HashMap::new();
    for b in boards {
        let dossiers = (b.folders.iter()).map(|f| (f.child_board_id.as_str(), f.id.as_str()));
        for (ouvre, porte) in dossiers.chain(super::rideaux::portes_des_rideaux(b)) {
            portes.entry(ouvre).or_default().push((&b.id, porte));
        }
    }
    // Chaque essai : un tableau, et la porte par laquelle on en redescend vers l'essai d'où il vient.
    let mut essais: Vec<(&str, Option<(usize, &str)>)> = vec![(active_board_id, None)];
    let (mut a_voir, mut vus) = (vec![0], HashSet::new());
    while let Some(k) = a_voir.pop() {
        let ici = essais[k].0;
        if !vus.insert(ici) {
            continue;
        }
        let Some(dessus) = portes.get(ici) else {
            return redescendre(&essais, k);
        };
        for &(parent, porte) in dessus {
            a_voir.push(essais.len());
            essais.push((parent, Some((k, porte))));
        }
    }
    Vec::new()
}

/// Le chemin de cet onglet au tableau de départ : chaque tableau, et la porte qu'on y prend.
fn redescendre(essais: &[(&str, Option<(usize, &str)>)], mut k: usize) -> Vec<(String, String)> {
    let mut chemin = Vec::new();
    while let (parent, Some((suivant, porte))) = essais[k] {
        chemin.push((parent.to_string(), porte.to_string()));
        k = suivant;
    }
    chemin
}

impl Store {
    /// La vue du tableau actif, ou celle par defaut s'il n'y en a pas.
    ///
    /// # Pourquoi cette methode existe
    ///
    /// `store.active_board().map(|b| b.viewport).unwrap_or_default()` se repetait dans le
    /// rendu, la peinture, les gestes et la chronique. Ce n'est pas qu'une longueur : chaque
    /// occurrence est un acces direct a un champ du modele, donc un point ou le desktop se
    /// couple a la forme interne du document -- ce que la regle S interdit, et ce que le
    /// cliquet 1 compte.
    ///
    /// Une vue par defaut plutot qu'une `Option` : un document sans tableau actif n'existe
    /// pas a l'usage, et tous les appelants faisaient deja `unwrap_or_default`.
    pub fn viewport(&self) -> crate::types::Viewport {
        self.active_board().map(|b| b.viewport).unwrap_or_default()
    }

    /// **Le tableau qu'on regarde** : celui du document, ou la fenêtre des liens tant qu'elle est
    /// ouverte (LIEN-3), ou un tableau du passé (🐞 404) — elle se dessine, se vise et se zoome comme lui. Ce qui écrit le document
    /// nomme un tableau du projet, et ne l'atteint jamais.
    pub fn active_board(&self) -> Option<&Board> {
        if let Some(passager) = self.passager() {
            return Some(passager);
        }
        self.project
            .boards
            .iter()
            .find(|b| b.id == self.project.active_board_id)
    }

    /// **Le tableau du document qui porte cet identifiant.**
    pub fn board(&self, id: &str) -> Option<&Board> {
        self.project.boards.iter().find(|b| b.id == id)
    }

    /// **Le tableau du document où est ce nœud** : un texte, une flèche, une membrane.
    pub fn tableau_du_noeud(&self, id: &str) -> Option<&Board> {
        let porte = |b: &&Board| b.annotations.iter().any(|a| a.id() == id);
        self.project.boards.iter().find(porte)
    }

    /// **L'identifiant du tableau du document qu'on regarde.**
    pub fn active_board_id(&self) -> &str {
        &self.project.active_board_id
    }

    /// Le tableau qu'on regarde, pour en changer la vue — la fenêtre des liens comprise.
    pub fn active_board_mut(&mut self) -> Option<&mut Board> {
        if self.passager().is_some() {
            return self.passager_mut();
        }
        let id = self.project.active_board_id.clone();
        self.project.boards.iter_mut().find(|b| b.id == id)
    }

    /// Change de board actif, ou dit pourquoi il ne l'a pas fait (R-35).
    pub fn try_set_active_board_id(&mut self, board_id: impl Into<String>) -> CoreResult<()> {
        let bid = board_id.into();
        if !self.project.boards.iter().any(|b| b.id == bid) {
            return Err(CoreError::BoardNotFound(bid));
        }
        // Un autre tableau : la fenêtre des liens montrait ceux du précédent (LIEN-3).
        self.fenetre_des_liens = None;
        self.prete = None;
        self.project.active_board_id = bid.clone();
        self.folder_stack = build_folder_stack(&self.project.boards, &bid);
        self.clear_selection();
        Ok(())
    }

    /// Enveloppe silencieuse de [`Store::try_set_active_board_id`].
    ///
    /// NON marquée `#[deprecated]` — contrairement aux autres enveloppes R-35 — parce que
    /// `glucose-desktop` l'appelle et que le dépôt exige `clippy -D warnings` à zéro
    /// avertissement. À migrer vers `try_set_active_board_id` en même temps que ses appelants.
    pub fn set_active_board_id(&mut self, board_id: impl Into<String>) {
        drop(self.try_set_active_board_id(board_id));
    }

    /// Pose la caméra d'un board. Le viewport est ramené dans le domaine du modèle
    /// ([`Viewport::normalized`]) : c'est ici, et dans [`Store::zoom`], que la borne d'échelle
    /// de la fiche 09 § 1 devient une propriété du store plutôt qu'une précaution d'appelant.
    pub fn set_viewport(&mut self, board_id: &str, vp: Viewport) {
        if let Some(passager) = self.passager_mut().filter(|t| t.id == board_id) {
            passager.viewport = vp.normalized();
            return;
        }
        if let Some(b) = self.project.boards.iter_mut().find(|b| b.id == board_id) {
            b.viewport = vp.normalized();
        }
    }

    /// Retient le cadrage courant sous cette clé — un signet de vue.
    ///
    /// # Pourquoi cela ne fait pas avancer la version du document
    ///
    /// Un signet est **persisté** avec le tableau, mais il n'est pas du contenu : c'est un
    /// état de vue, au même titre que le cadrage lui-même, que [`Self::set_viewport`] écrit
    /// sans rien marquer non plus (UNDO-1). Faire avancer la version ici rendrait `Ctrl+Z`
    /// capable de défaire un signet — un geste que personne n'attend — et marquerait comme
    /// modifié un document dont pas un nœud n'a bougé.
    pub fn set_bookmark(&mut self, board_id: &str, cle: &str, vp: Viewport) {
        if let Some(b) = self.project.boards.iter_mut().find(|b| b.id == board_id) {
            b.bookmarks.insert(cle.to_string(), vp.normalized());
        }
    }

    /// Le cadrage retenu sous cette clé, s'il y en a un.
    pub fn bookmark(&self, board_id: &str, cle: &str) -> Option<Viewport> {
        self.project
            .boards
            .iter()
            .find(|b| b.id == board_id)?
            .bookmarks
            .get(cle)
            .copied()
    }

    pub fn pan(&mut self, dx: f64, dy: f64) {
        if let Some(b) = self.active_board_mut() {
            b.viewport.x += dx;
            b.viewport.y += dy;
        }
    }

    /// Zoom ancré sous `(cursor_x, cursor_y)` sur le board actif — la formule est celle de
    /// [`Viewport::zoom_at`], et `range` la borne de l'appelant (le geste molette a la
    /// sienne, fiche 07 § 7.1) ; celle du modèle s'applique toujours.
    pub fn zoom(&mut self, factor: f64, cursor_x: f64, cursor_y: f64, range: (f64, f64)) {
        if let Some(b) = self.active_board_mut() {
            b.viewport.zoom_at(factor, cursor_x, cursor_y, range);
        }
    }

    /// Entre dans un dossier du board actif, ou dit pourquoi il n'a pas pu (R-35).
    pub fn try_enter_folder(&mut self, folder_id: &str) -> CoreResult<()> {
        let current_board_id = self.project.active_board_id.clone();
        let target = self
            .active_board()
            .and_then(|b| b.folders.iter().find(|f| f.id == folder_id))
            .map(|f| f.child_board_id.clone())
            .ok_or_else(|| CoreError::FolderNotFound(folder_id.to_string()))?;

        self.folder_stack
            .push((current_board_id, folder_id.to_string()));
        self.project.active_board_id = target;
        self.clear_selection();
        Ok(())
    }

    /// Enveloppe silencieuse de [`Store::try_enter_folder`].
    #[deprecated(note = "R-35 : l'échec est silencieux. Utiliser `try_enter_folder`.")]
    pub fn enter_folder(&mut self, folder_id: &str) {
        drop(self.try_enter_folder(folder_id));
    }

    pub fn exit_folder(&mut self) {
        if let Some((parent_board_id, _)) = self.folder_stack.pop() {
            self.project.active_board_id = parent_board_id;
            self.clear_selection();
        }
    }

    /// Le chemin courant, de la racine au dossier ouvert : `["Projet", "Recherches", "Notes"]`.
    ///
    /// C'est ce que le fil d'Ariane affiche. Le premier segment est le projet lui-même — on est
    /// toujours quelque part —, les suivants sont les dossiers traversés, dans l'ordre. Un
    /// dossier dont le nom a disparu du tableau parent devient `"?"` plutôt que de faire
    /// disparaître le segment : un chemin à trou serait pire qu'un chemin incertain.
    pub fn folder_path(&self) -> Vec<String> {
        let boards = &self.project.boards;
        let pile = &self.folder_stack;
        let enfants = (pile.iter().skip(1).map(|(p, _)| p.as_str()))
            .chain(std::iter::once(self.project.active_board_id.as_str()));
        std::iter::once(self.project.name.clone())
            .chain(pile.iter().zip(enfants).map(|((parent, porte), enfant)| {
                super::rideaux::nom_de_la_porte(boards, parent, porte, enfant)
            }))
            .collect()
    }

    /// Remonte jusqu'à la profondeur `depth` : 0 est la racine, 1 le premier dossier.
    ///
    /// Rend `true` si le tableau actif a changé. Remonter à une profondeur égale ou supérieure
    /// à la profondeur courante ne fait rien — cliquer sur le segment où l'on est déjà n'est
    /// pas une erreur, c'est un geste sans effet.
    pub fn exit_to_depth(&mut self, depth: usize) -> bool {
        let mut bouge = false;
        while self.folder_stack.len() > depth {
            let avant = self.project.active_board_id.clone();
            self.exit_folder();
            bouge |= self.project.active_board_id != avant;
        }
        bouge
    }

    pub fn exit_to_root(&mut self) {
        if let Some((root_board_id, _)) = self.folder_stack.first().cloned() {
            self.folder_stack.clear();
            self.project.active_board_id = root_board_id;
            self.clear_selection();
        }
    }

    pub fn expand_folder(
        &mut self,
        _parent_board_id: &str,
        folder_id: &str,
        level: FolderTreeNode,
    ) {
        let child_board_id = self
            .project
            .boards
            .iter()
            .find_map(|b| b.folders.iter().find(|f| f.id == folder_id))
            .map(|f| f.child_board_id.clone());

        if let Some(child_id) = child_board_id {
            if let Some(b) = self.project.boards.iter_mut().find(|b| b.id == child_id) {
                b.annotations.extend(level.annotations);
                b.images.extend(level.images);
            }
        }
    }

    pub fn set_temporal_filter(&mut self, filter: Option<crate::timeline::TemporalFilter>) {
        self.temporal_filter = filter;
    }

    /// **Regarde ce domaine, ou plus aucun** (DOMAINE-1) : une lentille, pas un geste.
    pub fn set_domaine_regarde(&mut self, domaine: Option<crate::types::Id>) {
        self.domaine_regarde = domaine;
    }

    /// **Les lentilles posées** : la période que la frise garde, le domaine regardé (LENTILLE-1).
    pub fn lentilles(&self) -> crate::lentille::Lentilles<'_> {
        crate::lentille::Lentilles {
            periode: self.temporal_filter,
            domaine: (self.domaine_regarde.as_deref()).map(|id| self.domaine_et_membranes(id)),
            allumes: self.allumes(),
        }
    }

    fn domaine_et_membranes<'a>(&'a self, id: &'a str) -> crate::lentille::Domaine<'a> {
        let mut gardee = self.donnes.borrow_mut();
        let donne = gardee.pour(&self.project.boards, self.version, id);
        crate::lentille::Domaine { id, donne }
    }

    /// **La présence de ce nœud à l'écran** (ESTOMPE-1, LENTILLE-1) : entière, ou estompée si une
    /// lentille l'écarte. Une seule loi, que chaque voie du rendu appelle.
    pub fn presence(&self, noeud: crate::lentille::Regard<'_>) -> f32 {
        self.lentilles().presence(noeud)
    }

    /// **La présence d'une image à l'écran** : ce que les lentilles lui laissent, fois son opacité
    /// (fiche 216, [`crate::types::BoardImage::presence_sous`]). Ses pixels seulement : ses
    /// ornements, sa date et les flèches qui la touchent suivent les lentilles seules.
    pub fn presence_d_une_image(&self, img: &crate::types::BoardImage) -> f32 {
        img.presence_sous(self.presence(img.regard()))
    }

    /// **La présence d'une flèche à l'écran** (ESTOMPE-2) : ce qui lui appartient en propre, ou
    /// ce qu'elle relie (`Lentilles::presence_d_une_relation`).
    pub fn presence_d_une_relation(
        &self,
        propre: crate::lentille::Regard<'_>,
        bouts: [Option<crate::lentille::Regard<'_>>; 2],
    ) -> f32 {
        self.lentilles().presence_d_une_relation(propre, bouts)
    }

    /// La boîte englobante de tout ce qu'un tableau contient — images, annotations et dossiers
    /// — en unités monde. `None` si le tableau est vide ou n'existe pas.
    ///
    /// # Pourquoi cette méthode appartient au `Store`
    ///
    /// Trois endroits en avaient besoin et se la calculaient chacun : le cadrage d'un banc, la
    /// mise à l'échelle de la minimap, et la touche `F` — qui, faute de l'avoir, se contentait
    /// de remettre la caméra à l'origine sans rien cadrer (fiche 03 § 1.6). Savoir où est le
    /// contenu est une question qu'on pose au document, pas une géométrie qu'on refait.
    ///
    /// Chaque nœud compte par sa boîte telle que le modèle la définit — une image par son
    /// rectangle centré, une carte par sa taille de naissance si le document n'en fixe pas,
    /// une flèche par l'enveloppe de son tracé. Ce qui est dessiné est dedans, rien de plus.
    ///
    /// # Invariant BORNES-1 — la réponse est gardée tant que le document ne bouge pas
    ///
    /// La minimap la demande **à chaque image** pour cadrer une vignette de 180 × 120 pixels,
    /// et la réponse ne dépend que du document. Mesuré à un million de nœuds : 16,9 ms sur les
    /// 18,3 d'une image de navigation, pendant que le culling et les quatre passes de scène
    /// réunis tenaient dans 0,01 ms. Autrement dit, tout le coût de se déplacer dans Glucose
    /// était ici, et nulle part ailleurs.
    ///
    /// Le repère est `(version, tableau)` : toute mutation fait avancer `version` (R-39), donc
    /// aucune réponse périmée ne peut être rendue. Le parcours reste O(n) — il a simplement
    /// cessé d'être par image pour redevenir par mutation.
    ///
    /// Pourquoi pas un maintien incrémental : une union de rectangles s'étend en O(1) mais ne
    /// se rétracte pas, faute d'inverse. Après avoir tout supprimé sauf un nœud, la minimap
    /// resterait cadrée sur un document disparu. Maintenir les quatre extrema sous suppression
    /// demanderait un multiset ordonné — un O(log n) par mutation pour économiser un O(n) par
    /// mutation, ce qui n'est pas un gain. Le calcul paresseux est exact et n'invente rien.
    pub fn content_bounds(&self, board_id: &str) -> Option<crate::geometry::Rect> {
        self.bornes_sous(board_id, None)
    }

    /// **Les bornes de ce que l'œil voit**, de la membrane où l'on est entré (🐞 229) : une minimisée y
    /// montre son contenu à sa taille vraie. [`Self::content_bounds`], elle, borne le document tel qu'on
    /// le voit du dehors : ce qu'on cadre et ce qu'on exporte.
    pub fn bornes_vues(&self, board_id: &str) -> Option<crate::geometry::Rect> {
        self.bornes_sous(board_id, self.focus.as_deref())
    }

    fn bornes_sous(&self, board_id: &str, focus: Option<&str>) -> Option<crate::geometry::Rect> {
        let mut cache = self.bornes.borrow_mut();
        if cache.version != self.version {
            cache.version = self.version;
            cache.valeurs.clear();
        }
        let connue =
            |(id, f, _): &&(String, Option<String>, _)| id == board_id && f.as_deref() == focus;
        if let Some((.., v)) = cache.valeurs.iter().find(connue) {
            return *v;
        }
        cache.parcours += 1;
        let valeur = self.calculer_les_bornes(board_id, focus);
        let focus = focus.map(str::to_string);
        cache.valeurs.push((board_id.to_string(), focus, valeur));
        valeur
    }

    /// Le nombre de parcours réels du document faits par [`Self::content_bounds`].
    ///
    /// Sans ce compteur, la garde de BORNES-1 ne se prouverait qu'en chronométrant — donc pas
    /// de façon déterministe. Avec lui, « se déplacer ne reparcourt pas le document » est une
    /// égalité.
    pub fn parcours_des_bornes(&self) -> usize {
        self.bornes.borrow().parcours
    }

    /// **L'emprise de ce qui est choisi** sur ce tableau — images, annotations, dossier —, ou
    /// `None` si rien ne l'est. C'est ce que la touche `F` cadre (fiche 53 § 8), comme le
    /// « cadrer la sélection » de Maya ou d'Unity.
    ///
    /// Chaque nœud compte par la même boîte que dans [`Self::content_bounds`] : cadrer une
    /// sélection qui contient tout revient exactement à cadrer tout.
    pub fn selection_bounds(&self, board_id: &str) -> Option<crate::geometry::Rect> {
        self.selection_bounds_dessinee(board_id, None)
    }

    /// **L'emprise de ce qui est choisi, là où l'œil le voit** : chaque nœud par sa boîte dessinée
    /// (`membrane_reduite::boite_dessinee`) sous la carte `reduites` — celle que l'écran montre,
    /// focus compris. La touche `F` la cadre : un nœud choisi dans une minimisée se cadre dans sa
    /// boîte, plus à sa place vraie où l'on ne trouvait que du vide (🐞 91, fiche 299).
    pub fn selection_bounds_dessinee(
        &self,
        board_id: &str,
        reduites: Option<&crate::membrane_reduite::CarteDesReductions>,
    ) -> Option<crate::geometry::Rect> {
        let board = self.project.boards.iter().find(|b| b.id == board_id)?;
        let choisi = |ids: &[String], id: &str| ids.iter().any(|s| s == id);
        let vue = |id: &str, r| crate::membrane_reduite::boite_dessinee(reduites, id, r);
        board
            .images
            .iter()
            .filter(|i| choisi(&self.selected_image_ids, &i.id))
            .map(|i| vue(&i.id, i.rect()))
            .chain(
                board
                    .folders
                    .iter()
                    .filter(|f| self.selected_folder_ids.contains(&f.id))
                    .map(|f| vue(&f.id, f.rect())),
            )
            .chain(
                board
                    .annotations
                    .iter()
                    .filter(|a| choisi(&self.selected_annotation_ids, a.id()))
                    // Une flèche se cadre là où elle se dessine (ANCRE-1).
                    .map(|a| {
                        let encre =
                            crate::arrow::encre_vue(a, |n: &str| crate::arrow::node_rect(board, n));
                        vue(a.id(), encre)
                    }),
            )
            .reduce(|acc, r| acc.union(r))
    }

    fn calculer_les_bornes(
        &self,
        board_id: &str,
        focus: Option<&str>,
    ) -> Option<crate::geometry::Rect> {
        let board = self.project.boards.iter().find(|b| b.id == board_id)?;
        // Une flèche compte là où elle se dessine, jamais à la copie de ses bouts (ANCRE-1) : une
        // copie partie au loin faisait cadrer, et exporter, un grand vide.
        let boites = crate::arrow::boites_du_tableau(board);
        let encre = |a: &Annotation| crate::arrow::encre_vue(a, |n: &str| boites.get(n).copied());
        // **Ce qu'une minimisée porte se voit dans sa boîte** (fiche 278, BORNES-3) : sa place vraie
        // n'est pas où l'œil le trouve. Cadrer tout, la minicarte et l'export lisaient ce contenu
        // à 1 600 alors qu'il se dessine dans une boîte de 400. La membrane, elle, compte par la
        // sienne — et celle où l'on est entré, par son cadre vu de l'intérieur.
        let carte = crate::membrane_reduite::carte_des_reductions(board, focus);
        let encre = |a: &Annotation| match (a, a.rect()) {
            (Annotation::Membrane { .. }, Some(r)) => {
                let cadre = crate::membrane_reduite::boite_dessinee(carte.as_ref(), a.id(), r);
                encre(a).union(cadre)
            }
            _ => encre(a),
        };
        let vu = |rang: usize| {
            carte
                .as_ref()
                .is_none_or(|c| c.par_rang.get(rang).copied().flatten().is_none())
        };
        let n_images = board.images.len();
        board
            .images
            .iter()
            .enumerate()
            .filter(|(k, _)| vu(*k))
            .map(|(_, img)| img.rect())
            .chain(board.folders.iter().map(|f| f.rect()))
            // Le titre d'une membrane compris (TITRE-1) : cadrer tout, et l'exporter, montre son nom.
            .chain(
                board
                    .annotations
                    .iter()
                    .enumerate()
                    .filter(|(k, _)| vu(n_images + *k))
                    .map(|(_, a)| encre(a)),
            )
            // BORNES-2 (fiche 70) : les zones d'un gabarit et les cases d'un storyboard sont du
            // contenu — un tableau qui ne porte qu'un storyboard se cadre, et s'exporte entier.
            .chain(board.zones.iter().map(|z| z.rect()))
            .chain(
                board
                    .panels
                    .iter()
                    .map(|c| c.emprise(board.bande_de_la_case(c))),
            )
            .reduce(|acc, r| acc.union(r))
    }
}

/// Les réponses de [`Store::content_bounds`] pour la version courante du document, **une par
/// tableau interrogé** et par focus : deux rendus (la scène, la bande des rideaux) interrogent deux tableaux
/// à chaque image, et une réponse unique se serait écrasée à chaque fois.
///
/// Voir l'invariant BORNES-1 sur [`Store::content_bounds`].
#[derive(Debug, Clone, Default)]
pub(super) struct BornesDuContenu {
    /// La version du document pour laquelle `valeurs` vaut ; elle se vide quand elle change.
    version: u64,
    valeurs: Vec<(String, Option<String>, Option<crate::geometry::Rect>)>,
    /// Compte les parcours réels : ce qui rend la garde testable au lieu de supposée.
    parcours: usize,
}

#[cfg(test)]
mod bornes_minimisee_tests;
#[cfg(test)]
mod singe_tests;
#[cfg(test)]
mod sur_soi_tests;
