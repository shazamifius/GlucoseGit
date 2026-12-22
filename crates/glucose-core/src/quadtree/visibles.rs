//! Lire les rangs qu'un culling vient de rendre (CULL-1).
//!
//! L'index spatial numérote les nœuds ; les passes de rendu veulent des nœuds. La traduction
//! vit ici, et nulle part ailleurs : c'est ce qui fait qu'un décalage oublié ne peut plus
//! dessiner un nœud à la place d'un autre.

/// Les nœuds visibles d'un tableau, rendus **par tranches de présentation** (CULL-1).
///
/// L'index numérote les nœuds d'un tableau d'affilée — ses images, puis ses annotations, puis
/// ses dossiers — et [`super::SpatialHash::query_rect_ranks`] rend ces numéros triés. Une passe de
/// rendu ne veut ni des numéros ni des indices : elle veut **les nœuds**. Ce type est le seul
/// endroit du moteur où un rang se traduit, et il rend directement de quoi dessiner.
///
/// # Pourquoi les nœuds et non des indices
///
/// La première version rendait des indices, et chaque passe écrivait `board.annotations[i]`
/// de son côté. Deux fautes en une : le décalage s'y rejouait à chaque appel — celle des
/// annotations l'avait déjà oublié une fois, et aurait dessiné un nœud à la place d'un autre
/// sans qu'aucun test de géométrie ne s'en aperçoive — et le rendu remettait la main dans les
/// champs du modèle, contre la règle S. En rendant les nœuds, l'indexation ne se fait plus
/// qu'ici, et il n'y a plus d'occasion de se tromper.
///
/// Les bornes se trouvent par deux recherches dichotomiques : lire une tranche ne parcourt
/// rien, et le parcours qui suit est séquentiel, donc favorable au cache. Elles viennent des
/// longueurs du tableau, si bien qu'un rang resté d'un tableau plus grand est ignoré au lieu
/// de devenir un accès hors bornes.
#[derive(Debug, Clone, Copy)]
pub struct Visibles<'a> {
    rangs: &'a [u32],
    board: &'a crate::types::Board,
    /// Les nœuds qu'on voit **ailleurs que dans le document** (🐞 57 et 80, fiche 292) : un nœud
    /// poussé glisse jusqu'à sa place — son rang, trié, et le nœud tel qu'il se voit. Vide,
    /// presque toujours.
    vues: &'a [(u32, Vu)],
}

/// **Un nœud tel qu'il se voit ailleurs que dans le document** (🐞 57, une annotation ; 🐞 80, une
/// photo) : une copie, déplacée. Le document n'est jamais touché.
#[derive(Debug, Clone, PartialEq)]
pub enum Vu {
    Image(crate::types::BoardImage),
    Annotation(crate::types::Annotation),
}

impl Vu {
    pub fn noeud(&self) -> Noeud<'_> {
        match self {
            Self::Image(i) => Noeud::Image(i),
            Self::Annotation(a) => Noeud::Annotation(a),
        }
    }

    pub fn id(&self) -> &str {
        match self {
            Self::Image(i) => &i.id,
            Self::Annotation(a) => a.id(),
        }
    }
}

/// Le nœud vu à ce rang, s'il est dans `vues` (trié par rang).
fn vu_au_rang(vues: &[(u32, Vu)], rang: usize) -> Option<&Vu> {
    let k = vues.binary_search_by_key(&(rang as u32), |v| v.0).ok()?;
    Some(&vues[k].1)
}

impl<'a> Visibles<'a> {
    /// Interprète des rangs bruts à la lumière du tableau qui les a présentés.
    ///
    /// Le tableau doit être **celui-là même** que le dernier [`super::SpatialHash::index_board`] a
    /// parcouru : ce sont ses longueurs qui situent les frontières entre les tranches.
    pub fn nouvelles(rangs: &'a [u32], board: &'a crate::types::Board) -> Self {
        Self {
            rangs,
            board,
            vues: &[],
        }
    }

    /// **Les mêmes nœuds, dont certaines annotations se voient à une autre place** : la seule
    /// lecture du tableau qui connaît la place vue (🐞 57). `vues` est trié par rang.
    pub fn avec(self, vues: &'a [(u32, Vu)]) -> Self {
        Self { vues, ..self }
    }

    /// **Les rangs des images visibles** : les premiers, puisque les images viennent d'abord dans
    /// les rangs du tableau.
    pub fn rangs_des_images(self) -> &'a [u32] {
        let images = self.board.images.len() as u32;
        &self.rangs[..self.rangs.partition_point(|&r| r < images)]
    }

    /// Les images visibles, dans l'ordre du tableau.
    pub fn images(self) -> impl Iterator<Item = &'a crate::types::BoardImage> {
        let (board, vues) = (self.board, self.vues);
        self.tranche(0, board.images.len())
            .map(move |i| match vu_au_rang(vues, i) {
                Some(Vu::Image(vue)) => vue,
                _ => &board.images[i],
            })
    }

    /// Les annotations visibles, dans l'ordre du tableau.
    pub fn annotations(self) -> impl Iterator<Item = &'a crate::types::Annotation> {
        let board = self.board;
        let debut = board.images.len();
        let vues = self.vues;
        self.tranche(debut, debut + board.annotations.len())
            .map(move |i| match vu_au_rang(vues, debut + i) {
                Some(Vu::Annotation(vue)) => vue,
                _ => &board.annotations[i],
            })
    }

    /// **Les annotations visibles, chacune marquée « se voit ailleurs »** (🐞 69, 10/12) : `true` si
    /// elle vient de `vues` (un nœud qui glisse), `false` si elle est à sa place du document. Une
    /// recherche dichotomique par nœud visible, jamais un parcours de `vues` : poussées, des
    /// milliers de cartes glissent, dont quelques dizaines seulement se voient.
    pub fn annotations_marquees(
        self,
    ) -> impl Iterator<Item = (&'a crate::types::Annotation, bool)> {
        let board = self.board;
        let debut = board.images.len();
        let vues = self.vues;
        self.tranche(debut, debut + board.annotations.len())
            .map(move |i| match vu_au_rang(vues, debut + i) {
                Some(Vu::Annotation(vue)) => (vue, true),
                _ => (&board.annotations[i], false),
            })
    }

    /// Les annotations visibles **avec leur indice dans le tableau**, à leur
    /// vraie place : de quoi bâtir les places vues sans lire le tableau ailleurs.
    pub fn annotations_indexees(self) -> impl Iterator<Item = (u32, &'a crate::types::Annotation)> {
        let board = self.board;
        let debut = board.images.len();
        self.tranche(debut, debut + board.annotations.len())
            .map(move |i| (i as u32, &board.annotations[i]))
    }

    /// Les dossiers visibles, dans l'ordre du tableau.
    pub fn dossiers(self) -> impl Iterator<Item = &'a crate::types::CanvasFolder> {
        let board = self.board;
        let debut = board.images.len() + board.annotations.len();
        self.tranche(debut, debut + board.folders.len())
            .map(move |i| &board.folders[i])
    }

    /// La tranche `[debut, fin)` des rangs, ramenée à des indices de la liste concernée.
    fn tranche(self, debut: usize, fin: usize) -> impl Iterator<Item = usize> + 'a {
        let (debut, fin) = (debut as u32, fin as u32);
        let d = self.rangs.partition_point(|&r| r < debut);
        let f = self.rangs.partition_point(|&r| r < fin);
        self.rangs[d..f].iter().map(move |&r| (r - debut) as usize)
    }
}

/// Un nœud du tableau, quelle que soit sa nature.
#[derive(Debug, Clone, Copy)]
pub enum Noeud<'a> {
    Image(&'a crate::types::BoardImage),
    Annotation(&'a crate::types::Annotation),
    Dossier(&'a crate::types::CanvasFolder),
}

impl Noeud<'_> {
    pub fn id(&self) -> &str {
        match self {
            Self::Image(i) => &i.id,
            Self::Annotation(a) => a.id(),
            Self::Dossier(f) => &f.id,
        }
    }

    /// Sa boîte, s'il en a une — une flèche n'en a pas.
    pub fn rect(&self) -> Option<crate::geometry::Rect> {
        match self {
            Self::Image(i) => Some(i.rect()),
            Self::Annotation(a) => a.rect(),
            Self::Dossier(f) => Some(f.rect()),
        }
    }

    /// La membrane qui le contient, s'il est dans une.
    pub fn membrane(&self) -> Option<&str> {
        match self {
            Self::Image(i) => i.membrane_id.as_deref(),
            Self::Annotation(a) => a.membrane_id(),
            Self::Dossier(_) => None,
        }
    }
}

/// Le nœud présenté à ce rang — images, puis annotations, puis dossiers, l'ordre de
/// [`super::SpatialHash::index_board`].
pub fn noeud_au_rang(board: &crate::types::Board, rang: u32) -> Option<Noeud<'_>> {
    let mut r = rang as usize;
    if let Some(i) = board.images.get(r) {
        return Some(Noeud::Image(i));
    }
    r -= board.images.len();
    if let Some(a) = board.annotations.get(r) {
        return Some(Noeud::Annotation(a));
    }
    r -= board.annotations.len();
    board.folders.get(r).map(Noeud::Dossier)
}

/// **L'annotation `id` si c'est bien elle qu'on trouve à ce rang**, avec son indice dans les
/// annotations du tableau : un rang d'un index en retard ne fait pas
/// viser le mauvais nœud.
pub fn annotation_au_rang<'a>(
    board: &'a crate::types::Board,
    rang: u32,
    id: &str,
) -> Option<(u32, &'a crate::types::Annotation)> {
    let i = (rang as usize).checked_sub(board.images.len())?;
    let ann = board.annotations.get(i).filter(|a| a.id() == id)?;
    Some((i as u32, ann))
}

/// **Le nœud présenté à ce rang, tel qu'il se voit** : [`noeud_au_rang`], sauf un nœud
/// dont la place vue (`vues`, triée par rang) n'est pas la vraie (🐞 57 ; une photo, 🐞 80). Avec
/// [`Visibles::avec`], c'est le seul endroit où un rang se traduit en place vue.
pub fn noeud_vu<'a>(
    board: &'a crate::types::Board,
    vues: &'a [(u32, Vu)],
    rang: u32,
) -> Option<Noeud<'a>> {
    match vu_au_rang(vues, rang as usize) {
        Some(vu) => Some(vu.noeud()),
        None => noeud_au_rang(board, rang),
    }
}

/// **Le nœud `id` du tableau, de quelque sorte qu'il soit** — une image, une annotation, un
/// dossier —, en parcourant le tableau. Avec l'index, [`noeud_au_rang`] le trouve en temps
/// constant ; ceci est la porte de ceux qui n'en ont pas, et de l'index en retard.
pub fn noeud_par_id<'a>(board: &'a crate::types::Board, id: &str) -> Option<Noeud<'a>> {
    board
        .images
        .iter()
        .find(|i| i.id == id)
        .map(Noeud::Image)
        .or_else(|| {
            board
                .annotations
                .iter()
                .find(|a| a.id() == id)
                .map(Noeud::Annotation)
        })
        .or_else(|| {
            board
                .folders
                .iter()
                .find(|f| f.id == id)
                .map(Noeud::Dossier)
        })
}

/// Les rangs de **tous** les nœuds d'un tableau, dans l'ordre de présentation.
///
/// C'est le culling qui ne retient rien. Les preuves de rendu et les bancs en ont besoin :
/// ils mesurent une passe entière, et ne veulent pas que la fenêtre décide à leur place ce
/// qui compte. Associé à [`Visibles::nouvelles`], il rend un ensemble de tranches pleines.
pub fn tous_les_rangs(board: &crate::types::Board) -> Vec<u32> {
    let total = board.images.len() + board.annotations.len() + board.folders.len();
    (0..total as u32).collect()
}
