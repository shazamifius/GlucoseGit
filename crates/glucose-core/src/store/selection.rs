//! Sélection courante (images, annotations, dossier). Aucune entrée d'undo (UNDO-1).

use super::lot::relie_deux_du_lot;
use super::membranes::Emport;
use super::Store;
use crate::types::Annotation;
use std::collections::HashSet;

impl Store {
    pub fn clear_selection(&mut self) {
        self.selected_image_ids.clear();
        self.selected_annotation_ids.clear();
        self.selected_folder_ids.clear();
    }

    pub fn set_selected_image_ids(&mut self, ids: Vec<String>) {
        self.selected_image_ids = ids.into();
    }

    pub fn set_selected_annotation_ids(&mut self, ids: Vec<String>) {
        self.selected_annotation_ids = ids.into();
    }

    pub fn select_image(&mut self, id: String, multi: bool) {
        if !multi {
            self.clear_selection();
        }
        if !self.selected_image_ids.contains(&id) {
            self.selected_image_ids.push(id);
        }
    }

    pub fn select_annotation(&mut self, id: String, multi: bool) {
        if !multi {
            self.clear_selection();
        }
        if !self.selected_annotation_ids.contains(&id) {
            self.selected_annotation_ids.push(id);
        }
    }

    pub fn select_folder(&mut self, id: String, multi: bool) {
        if !multi {
            self.clear_selection();
        }
        if !self.selected_folder_ids.contains(&id) {
            self.selected_folder_ids.push(id);
        }
    }

    /// **Ce nœud sort de la sélection** (🐞 105) ; le reste y demeure.
    pub fn deselect(&mut self, id: &str) {
        self.selected_image_ids.retain(|i| i != id);
        self.selected_annotation_ids.retain(|i| i != id);
        self.selected_folder_ids.retain(|i| i != id);
    }

    /// **Combien de nœuds la sélection compte**, dossier compris. Le menu, la barre d'action
    /// et le clavier lisent ce compte-ci : chacun comptait les images et les annotations, et
    /// un dossier choisi n'avait ni « Supprimer » ni barre — au téléphone, sans touche
    /// `Suppr`, il ne s'effaçait pas (DOSSIER-1, fiche 60).
    pub fn compte_de_la_selection(&self) -> usize {
        self.selected_image_ids.len()
            + self.selected_annotation_ids.len()
            + self.selected_folder_ids.len()
    }
}

impl Store {
    /// Ce que la sélection courante vaut comme **texte**, ou `None` si elle n'en porte aucun.
    ///
    /// Vit dans le noyau et non dans l'interface, parce que c'est une question sur le
    /// document : savoir où une annotation range son texte n'est pas l'affaire de celui qui
    /// dessine (règle S, fiche 12 § 3).
    ///
    /// C'est ce qu'un **autre logiciel** colle quand on copie des nœuds : leurs textes. Une image
    /// rendait le chemin de son fichier, puis la clé qui la nomme dans le document — un nom que
    /// personne d'autre ne sait lire. Les images voyagent désormais dans le lot (fiche 51 § 2).
    pub fn selection_as_text(&self) -> Option<String> {
        let board = self.active_board()?;
        let textes: Vec<String> = self
            .selected_annotation_ids
            .iter()
            .filter_map(|id| board.annotations.iter().find(|a| a.id() == id))
            .filter_map(Annotation::own_text)
            .filter(|t| !t.trim().is_empty())
            .collect();
        if textes.is_empty() {
            return None;
        }
        // Une ligne vide entre deux nœuds : c'est le séparateur de paragraphe du Markdown,
        // donc celui que le collage relira comme deux blocs et non comme une phrase coupée.
        Some(textes.join("\n\n"))
    }
}

/// La sorte d'un nœud, telle qu'elle se compte à l'écran.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sorte {
    Photo,
    Texte,
    PostIt,
    Membrane,
    Fleche,
    Dossier,
}

impl Store {
    /// Les flèches que la sélection retient, dans l'ordre du document.
    ///
    /// Une flèche sélectionnée est la seule à montrer ses poignées de coude (ARROW-3) : la
    /// question appartient donc à la sélection, et l'interface n'a pas à parcourir les
    /// annotations pour la poser (règle S).
    pub fn selected_arrows(&self) -> Vec<&crate::types::Annotation> {
        self.annotations_choisies(|a| matches!(a, crate::types::Annotation::Arrow { .. }))
    }

    /// Les post-it que la sélection retient : ce qu'un opérateur peut devenir (OPERATEUR-1,
    /// fiche 98).
    pub fn selected_stickies(&self) -> Vec<&crate::types::Annotation> {
        self.annotations_choisies(|a| matches!(a, crate::types::Annotation::Sticky { .. }))
    }

    /// **Les nœuds choisis qui portent une couleur** (COULEUR-1, fiche 98) : textes, post-it,
    /// membranes. Une flèche a la sienne par sa relation (PRED-1), un opérateur par son mot
    /// (OPERATEUR-1), une photo la porte en elle.
    pub fn selected_colorables(&self) -> Vec<&crate::types::Annotation> {
        self.annotations_choisies(crate::types::Annotation::se_colore)
    }

    /// **Les couleurs de ce qui est choisi et se colore** (COULEUR-1) : chaque nœud dit la sienne
    /// (`None` : sa couleur par défaut), le dossier choisi aussi. Vide : rien ne se colore.
    pub fn couleurs_choisies(&self) -> Vec<Option<&str>> {
        let mut couleurs: Vec<Option<&str>> = self
            .selected_colorables()
            .iter()
            .map(|a| a.couleur_propre())
            .collect();
        for f in self.dossiers_choisis() {
            // Sa teinte, sans son opacité (OPACITE-1) : ce que la roue montre et que la pipette prend.
            let propre = f.teinte() != crate::types::COULEUR_DE_NAISSANCE;
            couleurs.push(propre.then_some(f.teinte()));
        }
        couleurs
    }

    /// **La couleur que porte ce nœud du tableau actif** — un texte, un post-it, une membrane, un
    /// dossier —, au sens de [`Self::couleurs_choisies`] : ce que la pipette de la roue prend
    /// (ROUE-1, fiche 99). `None` sans couleur choisie — un dossier à sa couleur de naissance n'en
    /// porte pas — ; une photo n'en porte pas dans le document : sa couleur est celle de ses pixels,
    /// que le moteur seul lit.
    pub fn couleur_du_noeud(&self, id: &str) -> Option<&str> {
        let board = self.active_board()?;
        if let Some(a) = board.annotations.iter().find(|a| a.id() == id) {
            return a.couleur_propre();
        }
        let f = board.folders.iter().find(|f| f.id == id)?;
        (f.teinte() != crate::types::COULEUR_DE_NAISSANCE).then_some(f.teinte())
    }

    /// Les dossiers choisis sur le tableau actif, dans l'ordre du tableau.
    pub fn dossiers_choisis(&self) -> Vec<&crate::types::CanvasFolder> {
        self.active_board().map_or_else(Vec::new, |b| {
            b.folders
                .iter()
                .filter(|f| self.selected_folder_ids.contains(&f.id))
                .collect()
        })
    }

    /// **Ce qui est choisi, et sa sorte**, sur le tableau actif : ce qu'une suppression emportera (🐞 591).
    pub fn sortes_choisies(&self) -> Vec<(String, Sorte)> {
        use crate::types::Annotation as A;
        let photos = self.active_board().into_iter().flat_map(|b| &b.images);
        let photos = photos
            .filter(|i| self.selected_image_ids.contains(&i.id))
            .map(|i| (i.id.clone(), Sorte::Photo));
        let notes = self.annotations_choisies(|_| true).into_iter().map(|a| {
            let sorte = match a {
                A::Text { .. } => Sorte::Texte,
                A::Sticky { .. } => Sorte::PostIt,
                A::Membrane { .. } => Sorte::Membrane,
                A::Arrow { .. } => Sorte::Fleche,
            };
            (a.id().to_string(), sorte)
        });
        let dossiers = self.dossiers_choisis().into_iter();
        let dossiers = dossiers.map(|f| (f.id.clone(), Sorte::Dossier));
        photos.chain(notes).chain(dossiers).collect()
    }

    /// Les sortes de ceux qui ne sont plus sur ce tableau.
    pub fn sortes_parties(&self, tableau: &str, avant: &[(String, Sorte)]) -> Vec<Sorte> {
        let Some(b) = self.board(tableau) else {
            return Vec::new();
        };
        let restent: std::collections::HashSet<&str> = (b.images.iter().map(|i| i.id.as_str()))
            .chain(b.annotations.iter().map(crate::types::Annotation::id))
            .chain(b.folders.iter().map(|f| f.id.as_str()))
            .collect();
        let partis = avant
            .iter()
            .filter(|(id, _)| !restent.contains(id.as_str()));
        partis.map(|(_, sorte)| *sorte).collect()
    }

    /// Les annotations choisies de cette sorte, dans l'ordre du document.
    pub(super) fn annotations_choisies(
        &self,
        sorte: impl Fn(&crate::types::Annotation) -> bool,
    ) -> Vec<&crate::types::Annotation> {
        let Some(board) = self.active_board() else {
            return Vec::new();
        };
        board
            .annotations
            .iter()
            .filter(|a| sorte(a))
            .filter(|a| self.selected_annotation_ids.contains(a.id()))
            .collect()
    }

    /// **Une copie du document pour un export** (EXPORT-PNG-1) : sans histoire ni sélection,
    /// et, si `la_selection`, réduite sur le tableau actif à ce qui est choisi — images,
    /// annotations, dossier — et à ce que copier emporterait avec : le contenu d'une membrane, les
    /// flèches entre deux nœuds du lot (536, fiche 706). Elle prend le document en lecture : celui qu'on édite n'est jamais
    /// touché.
    pub fn copie_a_exporter(&self, la_selection: bool) -> Store {
        let mut copie = Store::new(self.project.name.clone());
        copie.project = self.project.clone();
        copie.assets = self.assets.clone();
        if la_selection {
            if let Some(b) = copie.active_board_mut() {
                let e = Emport::de(b, &self.selected_image_ids, &self.selected_annotation_ids);
                b.images.retain(|i| e.contient(&i.id));
                b.annotations
                    .retain(|a| e.contient(a.id()) || relie_deux_du_lot(a, &e));
                b.folders
                    .retain(|f| self.selected_folder_ids.contains(&f.id));
                // Les cases d'un storyboard et les zones d'un gabarit ne se choisissent pas :
                // elles ne sont pas de la sélection, et leurs cadres n'ont rien à faire autour
                // des images choisies (fiche 68).
                b.panels.clear();
                b.storyboards.clear();
                b.zones.clear();
            }
        }
        copie
    }

    /// **Une copie de ce tableau, pour le montrer entier** — ou seulement cette membrane et ce qu'elle porte, flèches entre
    /// eux comprises. Rien si l'un ou l'autre n'existe pas (fiche 593).
    pub fn copie_a_montrer(&self, tableau: &str, dans: Option<&str>) -> Option<Store> {
        let mut copie = self.copie_a_exporter(false);
        copie.try_set_active_board_id(tableau).ok()?;
        let Some(m) = dans else {
            return Some(copie);
        };
        let b = copie.active_board_mut()?;
        matches!(b.annotation(m), Some(Annotation::Membrane { .. })).then_some(())?;
        let mut dedans: HashSet<String> = HashSet::from([m.to_string()]);
        // Un étage de plus à chaque tour ; une boucle de membranes n'ajoute plus rien, et s'arrête.
        loop {
            let avant = dedans.len();
            let porte = |chez: Option<&str>| chez.is_some_and(|c| dedans.contains(c));
            let notes = (b.annotations.iter().filter(|a| porte(a.membrane_id()))).map(|a| a.id());
            let photos = (b.images.iter()).filter(|i| porte(i.membrane_id.as_deref()));
            let neufs: Vec<String> = notes
                .chain(photos.map(|i| i.id.as_str()))
                .map(str::to_string)
                .collect();
            dedans.extend(neufs);
            if dedans.len() == avant {
                break;
            }
        }
        let ici = |bout: &Option<String>| bout.as_ref().is_some_and(|b| dedans.contains(b));
        b.annotations.retain(|a| match a {
            Annotation::Arrow {
                source_id,
                target_id,
                ..
            } => ici(source_id) && ici(target_id),
            _ => dedans.contains(a.id()),
        });
        b.images.retain(|i| dedans.contains(&i.id));
        b.folders.clear();
        b.panels.clear();
        b.storyboards.clear();
        b.zones.clear();
        Some(copie)
    }

    /// **Une copie du storyboard `sb` seul, pour ses planches** (P2.7, fiche 68) : ses cases, et
    /// ce qui est posé dedans — une image, un texte, un pense-bête, une membrane dont le centre
    /// tombe dans l'une d'elles, la règle qui fait appartenir une image à sa case. Ni les autres
    /// storyboards, ni ce qui traîne sous une planche sans être dans une case : une planche ne
    /// mélange jamais rien.
    pub fn copie_du_storyboard(&self, sb: &str) -> Store {
        let mut copie = self.copie_a_exporter(false);
        if let Some(b) = copie.active_board_mut() {
            b.panels.retain(|c| c.storyboard == sb);
            b.storyboards.retain(|s| s.id == sb);
            let cases = b.panels.clone();
            let dans = |point: (f64, f64)| cases.iter().any(|c| c.contient(point));
            b.images.retain(|i| dans((i.x, i.y)));
            b.annotations.retain(|a| {
                a.rect().is_some_and(|r| {
                    let c = r.center();
                    dans((c.x, c.y))
                })
            });
            b.folders.clear();
            b.zones.clear();
        }
        copie
    }

    /// **La photo la plus serrée du tableau actif** : le plus de pixels de son original qu'une
    /// photo y montre par unité ([`crate::types::BoardImage::pixels_par_unite`]) ; zéro sans
    /// photo. L'export « aux originaux » s'en sert (fiche 207).
    pub fn la_photo_la_plus_serree(&self) -> f64 {
        self.active_board().map_or(0.0, |b| {
            b.images
                .iter()
                .map(crate::types::BoardImage::pixels_par_unite)
                .fold(0.0, f64::max)
        })
    }

    /// **Les pixels de photos du tableau actif** : `(à 100 %, aux originaux)` — chaque photo
    /// réduite à sa densité, jamais agrandie, ou avec tous ceux que son cadre montre ; les vidéos à part, qui ne sont pas
    /// des photos. L'export SVG s'en sert (fiche 210) : les deux diffèrent quand une photo est
    /// montrée plus petite que ses pixels.
    pub fn les_pixels_des_photos(&self) -> (f64, f64) {
        let Some(b) = self.active_board() else {
            return (0.0, 0.0);
        };
        b.images
            .iter()
            .filter(|i| !i.is_video)
            .fold((0.0, 0.0), |(cent, originaux), i| {
                let vus = i.crop.largeur_visible() * i.crop.hauteur_visible();
                let tous = i.original_width * i.original_height * vus;
                (
                    cent + tous / i.pixels_par_unite().max(1.0).powi(2),
                    originaux + tous,
                )
            })
    }

    /// Le tableau actif porte-t-il au moins une annotation ?
    pub fn a_des_annotations(&self) -> bool {
        self.active_board()
            .is_some_and(|b| !b.annotations.is_empty())
    }
}

#[cfg(test)]
#[path = "selection_tests.rs"]
mod tests;
