//! **Ramener dans le monde ce qu'une porte a lu** : une loi par sorte de nœud, écrite une fois
//! (fiche 436).
//!
//! Chaque nombre lu a sa loi : une place, une taille, une épaisseur, un angle, un poids. La même
//! fonction ([`AuMonde::ramener`]) sert au document lu, à chaque état d'un geste de l'histoire
//! ([`Edit::ramener`]) et à un geste reçu d'un pair : défaire et refaire ne rendent donc que des
//! états du monde. Une translation ne porte pas de boîte, seulement un vecteur : c'est en
//! s'appliquant qu'elle ramène ce qu'elle déplace (`store/journal/edit.rs`).
//!
//! **Une valeur permise ne bouge pas d'un bit** : ramener deux fois rend ce que rend une fois. Deux
//! appareils qui lisent le même geste ont donc le même tableau, et une histoire récrite se compare
//! à l'ancienne.
//!
//! Un angle démesuré devient le même angle à moins d'un tour : rien n'a changé, rien ne se dit. Le recadrage d'une
//! photo a sa loi dans son constructeur (`Recadrage::depuis_les_marges`), par où passe sa lecture.

use super::{boite, coordonnee, taille, tient, GRAIN, MONDE, TAILLE_MAX};
use crate::store::domains::poids_permis;
use crate::store::journal::{Edit, Slot, Transaction};
use crate::types::{
    Annotation, Board, BoardImage, BoardZone, CanvasFolder, DomainAssignment, Project, Storyboard,
    StoryboardPanel,
};
use std::collections::HashMap;

/// Ce qu'un nœud ramené avait de plus loin : sa plus grande coordonnée ou taille d'avant, en
/// valeur absolue (l'infini pour ce qui n'était pas un nombre).
fn le_plus_loin(avant: &[f64]) -> f64 {
    avant
        .iter()
        .map(|v| if v.is_nan() { f64::INFINITY } else { v.abs() })
        .fold(0.0, f64::max)
}

/// Ramène ces nombres ; rend ce qu'ils avaient de plus loin s'ils ont changé.
fn ramener(valeurs: &mut [&mut f64], nouvelles: &[f64]) -> Option<f64> {
    let avant: Vec<f64> = valeurs.iter().map(|v| **v).collect();
    let change = avant
        .iter()
        .zip(nouvelles)
        .any(|(a, n)| a.to_bits() != n.to_bits());
    for (v, n) in valeurs.iter_mut().zip(nouvelles) {
        **v = *n;
    }
    change.then(|| le_plus_loin(&avant))
}

/// Une boîte de quatre champs, ramenée.
fn ramener_la_boite(x: &mut f64, y: &mut f64, l: &mut f64, h: &mut f64) -> Option<f64> {
    let (nx, ny, nl, nh) = boite((*x, *y, *l, *h));
    ramener(&mut [x, y, l, h], &[nx, ny, nl, nh])
}

/// Une boîte portée par son **centre** (une photo, `BoardImage::rect`), ramenée.
fn ramener_par_le_centre(x: &mut f64, y: &mut f64, l: &mut f64, h: &mut f64) -> Option<f64> {
    let (gx, gy, nl, nh) = boite((*x - *l / 2.0, *y - *h / 2.0, *l, *h));
    let (nx, ny) = (gx + nl / 2.0, gy + nh / 2.0);
    // Un centre déjà dans le monde, de même taille, ne bouge pas d'un bit (l'aller-retour par le
    // coin pourrait l'arrondir).
    let garde = |avant: f64, apres: f64, t0: f64, t1: f64| {
        if t0.to_bits() == t1.to_bits() && tient(avant - t0 / 2.0, t0) {
            avant
        } else {
            apres
        }
    };
    let (nx, ny) = (garde(*x, nx, *l, nl), garde(*y, ny, *h, nh));
    ramener(&mut [x, y, l, h], &[nx, ny, nl, nh])
}

/// **De combien un segment glisse pour tenir dans le monde** ; plus long que lui, il s'y centre.
fn glissement(debut: f64, longueur: f64) -> f64 {
    if tient(debut, longueur) {
        0.0
    } else if longueur > TAILLE_MAX {
        -(debut + longueur / 2.0)
    } else {
        debut.clamp(-MONDE, MONDE - longueur) - debut
    }
}

/// **Une photo tournée tient dans le monde par sa boîte englobante** : droite, elle y tenait ; penchée,
/// ses coins en sortaient. Son centre glisse vers le dedans, au grain près : l'angle passe par un sinus, que deux
/// machines n'arrondissent pas pareil, et une salle attend la même place partout.
fn ramener_les_coins(img: &mut BoardImage) -> Option<f64> {
    if img.rotation == 0.0 {
        return None;
    }
    let b = img.bounds();
    let au_grain = |v: f64, d: f64| {
        let grains = (v + d) / GRAIN;
        if d == 0.0 {
            v
        } else if d < 0.0 {
            grains.floor() * GRAIN
        } else {
            grains.ceil() * GRAIN
        }
    };
    let x = au_grain(img.x, glissement(b.left, b.width));
    let y = au_grain(img.y, glissement(b.top, b.height));
    ramener(&mut [&mut img.x, &mut img.y], &[x, y])
}

/// Une coordonnée seule (le point d'une flèche), au bord si elle sort du monde.
fn place(v: f64) -> f64 {
    if tient(v, 0.0) {
        v
    } else {
        coordonnee(v)
    }
}

/// Le plus loin des deux.
fn plus_loin(a: Option<f64>, b: Option<f64>) -> Option<f64> {
    a.into_iter().chain(b).reduce(f64::max)
}

/// La taille d'une police : une taille du monde. Le dessin ne la lit pas (fiche 436 § 3).
fn police(t: &mut Option<f64>) -> Option<f64> {
    let t = t.as_mut()?;
    let permise = taille(*t);
    ramener(&mut [t], &[permise])
}

/// La dimension d'origine d'une photo, en pixels : 0 quand elle est inconnue, la convention de tous
/// ses lecteurs (fiche 436 § 3).
fn dimension(d: f64) -> f64 {
    if d == 0.0 {
        d
    } else if d.is_finite() && d > 0.0 {
        d.min(TAILLE_MAX)
    } else {
        0.0
    }
}

/// Un angle : ses tours se gardent tels qu'un fichier les dit, tant que leur nombre reste dans le
/// monde ; au-delà, le même angle à moins d'un tour.
fn angle(a: f64) -> f64 {
    if a.abs() <= MONDE {
        a
    } else {
        crate::rotate::normalize(a)
    }
}

/// Les nombres d'une annotation ramenés : sa boîte, ou, pour une flèche, chacun de ses points — ce
/// qu'elle avait de plus loin — et son épaisseur (celle d'avant, celle où elle est dessinée,
/// 🐞 188).
fn nombres_d_une_annotation(a: &mut Annotation) -> (Option<f64>, Option<(f64, f64)>) {
    let loin = match a {
        Annotation::Membrane {
            x,
            y,
            width,
            height,
            curtains,
            ..
        } => {
            // La part de la membrane qu'un rideau couvre ; son usage la serre encore
            // (`curtain_panel::normalize_config`).
            let parts = (curtains.iter_mut())
                .flat_map(|c| [&mut c.collapsed_ratio, &mut c.expanded_ratio])
                .flatten()
                .filter_map(|p| {
                    let permise = if p.is_nan() { 0.0 } else { p.clamp(0.0, 1.0) };
                    ramener(&mut [p], &[permise])
                })
                .reduce(f64::max);
            plus_loin(ramener_la_boite(x, y, width, height), parts)
        }
        Annotation::Text {
            x,
            y,
            width,
            height,
            font_size,
            ..
        }
        | Annotation::Sticky {
            x,
            y,
            width,
            height,
            font_size,
            ..
        } => {
            // Une taille absente se mesure au texte : seule une taille donnée se ramène.
            let (mut l, mut h) = (width.unwrap_or(GRAIN), height.unwrap_or(GRAIN));
            let loin = ramener_la_boite(x, y, &mut l, &mut h);
            *width = width.map(|_| l);
            *height = height.map(|_| h);
            plus_loin(loin, police(font_size))
        }
        Annotation::Arrow {
            x,
            y,
            x2,
            y2,
            waypoints,
            stroke_width,
            font_size,
            ..
        } => {
            let mut points: Vec<&mut f64> = vec![x, y, x2, y2];
            points.extend(waypoints.iter_mut().flat_map(|p| [&mut p.x, &mut p.y]));
            let nouvelles: Vec<f64> = points.iter().map(|v| place(**v)).collect();
            let loin = plus_loin(ramener(&mut points, &nouvelles), police(font_size));
            // Son épaisseur, à ce qu'un geste pose (🐞 188) : sa pastille ne cache plus le tableau.
            let epaisse = stroke_width.as_mut().and_then(|e| {
                let (avant, permise) = (*e, crate::arrow::aspect::epaisseur_permise(*e));
                ramener(&mut [e], &[permise]).map(|_| (avant, permise))
            });
            return (loin, epaisse);
        }
    };
    (loin, None)
}

/// **Ce qu'une lecture a ramené**, chacun avec ses mots (🐞 188) : un nœud
/// hors du monde ou de taille impossible, et ce qu'il avait de plus loin ; une flèche d'une
/// épaisseur qu'aucun geste ne pose, celle qu'elle avait et celle où elle est dessinée ; un domaine
/// d'un poids qui n'en est pas un, retiré.
#[derive(Debug, Clone, PartialEq)]
pub enum Ramene {
    Monde { id: String, loin: f64 },
    Epaisseur { id: String, avant: f64, apres: f64 },
    Poids { id: String },
}

impl Ramene {
    /// Le nœud ramené.
    pub fn id(&self) -> &str {
        match self {
            Self::Monde { id, .. } | Self::Epaisseur { id, .. } | Self::Poids { id } => id,
        }
    }
}

/// **Ce qu'on a ramené, nœud par nœud, dans son dernier état lu** : une histoire relit chaque état
/// d'un nœud, et un vieux geste corrigé depuis n'a rien à dire à chaque ouverture.
#[derive(Debug, Clone, Default)]
pub struct Ramenes(HashMap<String, Vec<Ramene>>);

/// Ce qu'une lecture a ramené n'est pas du document : deux documents égaux le restent.
impl PartialEq for Ramenes {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Ramenes {
    /// Rien n'a été ramené.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Ce que la lecture de ce nœud a ramené ; rien, s'il se lit bon : ce qu'on en savait s'oublie.
    fn noter(&mut self, id: &str, lus: Vec<Ramene>) {
        if !lus.is_empty() {
            self.0.insert(id.to_string(), lus);
        } else if !self.0.is_empty() {
            self.0.remove(id);
        }
    }

    /// Joint ce qu'une autre lecture, plus récente, a ramené.
    pub fn joindre(&mut self, autres: Self) {
        self.0.extend(autres.0);
    }

    /// Ne garde que ceux des nœuds que `dit` choisit.
    pub(crate) fn garder(&mut self, dit: impl Fn(&str) -> bool) {
        self.0.retain(|id, _| dit(id));
    }

    /// Ceux des nœuds que le document porte encore, dans son ordre.
    fn du_document(mut self, p: &Project) -> Vec<Ramene> {
        if self.is_empty() {
            return Vec::new();
        }
        let mut dits = Vec::new();
        for id in p.boards.iter().flat_map(noms) {
            dits.extend(self.0.remove(id).unwrap_or_default());
        }
        dits
    }
}

/// Le nom de tout ce qu'un tableau porte et qui a sa loi.
fn noms(b: &Board) -> impl Iterator<Item = &str> {
    (b.images.iter().map(|i| i.id.as_str()))
        .chain(b.folders.iter().map(|f| f.id.as_str()))
        .chain(b.panels.iter().map(|p| p.id.as_str()))
        .chain(b.zones.iter().map(|z| z.slot_id.as_str()))
        .chain(b.annotations.iter().map(Annotation::id))
        .chain(b.storyboards.iter().map(|s| s.id.as_str()))
}

/// **Ce qui a une loi dans le monde**, et s'y ramène.
pub(crate) trait AuMonde {
    /// Ramène chaque nombre à sa loi, et note ce qui a changé.
    fn ramener(&mut self, notes: &mut Ramenes);
}

/// Note un nœud : ce qu'il avait de plus loin, et ses poids impossibles, retirés.
fn noter(id: &str, loin: Option<f64>, poids: bool, notes: &mut Ramenes) {
    let id_ = || id.to_string();
    let monde = loin.map(|loin| Ramene::Monde { id: id_(), loin });
    let poids = poids.then(|| Ramene::Poids { id: id_() });
    notes.noter(id, monde.into_iter().chain(poids).collect());
}

/// Retire les domaines d'un poids impossible ; vrai s'il y en avait.
fn peser(domaines: &mut Vec<DomainAssignment>) -> bool {
    let avant = domaines.len();
    domaines.retain(|d| poids_permis(d.weight));
    domaines.len() != avant
}

impl BoardImage {
    /// **Un geste qui tourne ou agrandit une photo la laisse dans le monde** : sans cela elle en
    /// sortait, et sa réouverture la ramenait ailleurs que là où on l'avait laissée.
    pub(crate) fn tenir_dans_le_monde(&mut self) {
        ramener_par_le_centre(&mut self.x, &mut self.y, &mut self.width, &mut self.height);
        ramener_les_coins(self);
    }
}

impl AuMonde for BoardImage {
    fn ramener(&mut self, notes: &mut Ramenes) {
        let boite =
            ramener_par_le_centre(&mut self.x, &mut self.y, &mut self.width, &mut self.height);
        let (l, h) = (&mut self.original_width, &mut self.original_height);
        let permises = [dimension(*l), dimension(*h)];
        let origine = ramener(&mut [l, h], &permises);
        self.rotation = angle(self.rotation);
        let boite = plus_loin(boite, ramener_les_coins(self));
        let poids = peser(&mut self.domains);
        noter(&self.id, plus_loin(boite, origine), poids, notes);
    }
}

impl AuMonde for CanvasFolder {
    fn ramener(&mut self, notes: &mut Ramenes) {
        let loin = ramener_la_boite(&mut self.x, &mut self.y, &mut self.width, &mut self.height);
        noter(&self.id, loin, false, notes);
    }
}

impl AuMonde for StoryboardPanel {
    fn ramener(&mut self, notes: &mut Ramenes) {
        let loin = ramener_la_boite(&mut self.x, &mut self.y, &mut self.width, &mut self.height);
        noter(&self.id, loin, false, notes);
    }
}

impl AuMonde for BoardZone {
    fn ramener(&mut self, notes: &mut Ramenes) {
        let loin = ramener_la_boite(&mut self.x, &mut self.y, &mut self.width, &mut self.height);
        noter(&self.slot_id, loin, false, notes);
    }
}

impl AuMonde for Storyboard {
    fn ramener(&mut self, notes: &mut Ramenes) {
        // La largeur d'une case est une taille ; l'écart entre deux peut être nul.
        let (l, e) = (&mut self.grille.largeur, &mut self.grille.ecart);
        let permis = [
            taille(*l),
            if e.is_nan() { 0.0 } else { e.clamp(0.0, MONDE) },
        ];
        let loin = ramener(&mut [l, e], &permis);
        noter(&self.id, loin, false, notes);
    }
}

impl AuMonde for Annotation {
    fn ramener(&mut self, notes: &mut Ramenes) {
        let (loin, epaisse) = nombres_d_une_annotation(self);
        let poids = peser(self.domains_mut());
        let id = || self.id().to_string();
        let lus = [
            loin.map(|loin| Ramene::Monde { id: id(), loin }),
            epaisse.map(|(avant, apres)| Ramene::Epaisseur {
                id: id(),
                avant,
                apres,
            }),
            poids.then(|| Ramene::Poids { id: id() }),
        ];
        notes.noter(self.id(), lus.into_iter().flatten().collect());
    }
}

impl AuMonde for Board {
    fn ramener(&mut self, notes: &mut Ramenes) {
        self.images.iter_mut().for_each(|n| n.ramener(notes));
        self.folders.iter_mut().for_each(|n| n.ramener(notes));
        self.panels.iter_mut().for_each(|n| n.ramener(notes));
        self.zones.iter_mut().for_each(|n| n.ramener(notes));
        self.annotations.iter_mut().for_each(|n| n.ramener(notes));
        self.storyboards.iter_mut().for_each(|n| n.ramener(notes));
        self.viewport = self.viewport.normalized();
        for vue in self.bookmarks.values_mut() {
            *vue = vue.normalized();
        }
    }
}

/// Les deux états d'une case, l'avant puis l'après : le dernier lu est celui qui reste.
fn une_case<T: AuMonde>(case: &mut Slot<T>, notes: &mut Ramenes) {
    for etat in [&mut case.before, &mut case.after].into_iter().flatten() {
        etat.ramener(notes);
    }
}

impl Edit {
    /// **Chaque état que porte une édition, ramené dans le monde** : défaire et refaire ne rendent
    /// que lui. Une translation n'en porte aucun : elle ramène en s'appliquant.
    pub(crate) fn ramener(&mut self, notes: &mut Ramenes) {
        match self {
            Self::Image { slot, .. } => une_case(slot, notes),
            Self::Annotation { slot, .. } => une_case(slot, notes),
            Self::Folder { slot, .. } => une_case(slot, notes),
            Self::Panel { slot, .. } => une_case(slot, notes),
            Self::Storyboard { slot, .. } => une_case(slot, notes),
            Self::Board { slot } => une_case(slot, notes),
            Self::Zones { whole, .. } => {
                let etats = whole.before.iter_mut().chain(&mut whole.after);
                etats.for_each(|z| z.ramener(notes));
            }
            // Aucun nombre du monde.
            Self::Translation { .. }
            | Self::BoardName { .. }
            | Self::Domain { .. }
            | Self::Preset { .. }
            | Self::ProjectName { .. }
            | Self::ActiveBoard { .. }
            | Self::BoardOrder { .. } => {}
        }
    }
}

impl Transaction {
    /// Chaque état de chaque édition, dans l'ordre où elles s'appliquent.
    pub(crate) fn ramener(&mut self, notes: &mut Ramenes) {
        self.edits.iter_mut().for_each(|e| e.ramener(notes));
    }
}

impl Project {
    /// Ramène tout ce que porte le document, et le retient jusqu'à ce qu'une porte le dise
    /// ([`Project::ramener_au_monde`]) : ce que fait une lecture.
    pub(crate) fn ramener_en_lisant(&mut self) {
        let mut notes = std::mem::take(&mut self.ramenes);
        self.boards.iter_mut().for_each(|b| b.ramener(&mut notes));
        self.ramenes = notes;
    }

    /// **Ramène dans le monde tout ce qui en sort** — position, taille comprise —, au bord le plus
    /// proche, sans toucher à rien d'autre. Rend chaque nœud ramené, ici ou par la lecture, et ce
    /// qu'il avait de plus loin : la porte qui l'appelle le dit (« 3 nœuds hors du monde, le plus
    /// loin à 1,2 × 10²⁰ px : ramenés à son bord »). Idempotent : un document du monde n'y change
    /// pas d'un bit.
    pub fn ramener_au_monde(&mut self) -> Vec<Ramene> {
        self.ramener_et_savoir().0
    }

    /// Le même, et si cela a changé quelque chose **ici** : ce que la lecture avait ramené avant se dit aussi, et n'y change rien.
    /// Les caméras et les signets ne se disent pas ; ils comptent.
    pub(crate) fn ramener_et_savoir(&mut self) -> (Vec<Ramene>, bool) {
        let vues = |p: &Self| -> Vec<_> {
            (p.boards.iter())
                .map(|b| (b.viewport, b.bookmarks.clone()))
                .collect()
        };
        let avant = vues(self);
        let mut ici = Ramenes::default();
        self.boards.iter_mut().for_each(|b| b.ramener(&mut ici));
        let change = !ici.is_empty() || vues(self) != avant;
        self.ramenes.joindre(ici);
        (self.prendre_les_ramenes(), change)
    }

    /// Ce que les lectures ont ramené, une fois : à dire.
    pub(crate) fn prendre_les_ramenes(&mut self) -> Vec<Ramene> {
        std::mem::take(&mut self.ramenes).du_document(self)
    }
}

impl crate::store::Store {
    /// Ramène le document dans le monde, hors du journal, et garde ce qui l'a été pour l'unique
    /// endroit du bureau qui le dit (`Store::ramenes_au_monde`).
    pub(crate) fn ramener_au_monde(&mut self) {
        let ramenes = self.project.ramener_au_monde();
        self.ramenes_au_monde.extend(ramenes);
    }

    /// **Ce qu'une lecture ou un geste rejoué a ramené, laissé à dire** au bureau.
    pub fn laisser_a_dire(&mut self, ramenes: Ramenes) {
        self.project.ramenes.joindre(ramenes);
        let ramenes = self.project.prendre_les_ramenes();
        self.ramenes_au_monde.extend(ramenes);
    }
}
