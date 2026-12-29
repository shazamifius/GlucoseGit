//! **Un nœud, tel qu'un agent le lit** : ce qu'il est, où il est, ce qu'il dit, à quels domaines il
//! appartient. La même description sert au tableau qu'on regarde et au recensement des fichiers
//! fermés (`recensement`) : un agent lit un nœud de la même façon, où qu'il soit.
//!
//! # DOM-6 — le nom d'une région vaut pour ce qu'elle contient (fiche 94)
//!
//! Un domaine posé sur une membrane vaut pour tout ce qu'elle porte, comme le nom d'un pays vaut
//! pour ses villes : posées sur l'article « Eau » de Wikipédia, ses sept catégories n'ont plus à se
//! répéter sur ses 198 paragraphes. **Rien ne s'écrit sur les nœuds** : l'héritage se lit, ici. Un
//! nœud garde ses domaines **propres** (le sommaire ne dit qu'eux, le compte des endroits aussi), et
//! porte à côté ceux qu'il **hérite** : de la membrane la plus proche qui les porte ; son propre
//! poids l'emporte toujours — il dit autre chose.

use super::domaines::{decrire_les_domaines, DomaineDecrit};
use super::Sorte;
use crate::geometry::Rect;
use crate::types::{Annotation, ArrowPredicate, Board, Domain, StickyOperator, TemporalAnchor};

/// **Un nœud, tel qu'un agent le lit.**
#[derive(Debug, Clone, PartialEq)]
pub struct Decrit {
    pub id: String,
    pub sorte: Sorte,
    pub boite: Rect,
    pub texte: Option<String>,
    pub membrane: Option<String>,
    /// Pour une flèche : ce qu'elle relie, et la relation qu'elle dit.
    pub source: Option<String>,
    pub cible: Option<String>,
    pub relation: Option<ArrowPredicate>,
    /// Pour un post-it : l'opérateur qu'il est devenu (ET, OU, MAIS, PARCE QUE) — ce que l'humain
    /// voit à sa place, une pilule (OPERATEUR-2, fiche 98).
    pub operateur: Option<StickyOperator>,
    /// **Sa couleur à lui** — celle que l'humain lui a donnée par la barre de couleur, ou un agent
    /// (COULEUR-2, fiche 98) : le papier d'un post-it, la teinte d'un texte ou d'une membrane.
    pub couleur: Option<String>,
    /// **Pour une membrane : elle montre son contenu plus petit, dans sa boîte** (🐞 231) — la place de ce qu'elle porte est
    /// celle du dedans, pas celle que l'humain voit.
    pub minimisee: bool,
    /// Pour une photo : l'adresse d'où elle vient — la page qu'elle montre.
    pub adresse: Option<String>,
    /// **Pour un dossier : le tableau qu'il ouvre** (MCP-DOSSIER-1) — celui qu'un agent lit pour
    /// voir ce qu'il contient, comme l'humain y entre d'un double-clic.
    pub ouvre: Option<String>,
    /// Les domaines qu'il porte, leur nom et leur poids.
    pub domaines: Vec<DomaineDecrit>,
    /// **Ceux qu'il hérite de ses membranes** (DOM-6), et de laquelle — sans ceux qu'il porte.
    pub herites: Vec<Herite>,
    /// **Sa date** (DATE-1, fiche 113) : ce que la pastille montre à l'humain, en bas à droite du
    /// nœud — une année, une plage, une ère.
    pub date: Option<TemporalAnchor>,
}

/// **Un domaine hérité** : le domaine, et la membrane qui le donne.
#[derive(Debug, Clone, PartialEq)]
pub struct Herite {
    pub domaine: DomaineDecrit,
    pub de: String,
}

impl Decrit {
    /// **Ce que l'œil en voit** (🐞 94) : sa boîte, et le titre d'une membrane
    /// ([`crate::membrane_titre::vue`]). La place libre, la pose « sous le contenu » et le cadre
    /// tenu se mesurent sur elle ; ce qu'on dit d'un nœud à une IA reste sa boîte.
    pub fn vue(&self) -> Rect {
        let titree = self.sorte == Sorte::Membrane
            && crate::membrane_titre::porte_un_titre(self.texte.as_deref());
        crate::membrane_titre::vue(self.boite, titree)
    }

    /// **Son poids dans ce domaine**, et la membrane qui le donne s'il en hérite — ou rien s'il n'y
    /// appartient pas.
    pub fn poids_dans(&self, domaine: &str) -> Option<(f64, Option<&str>)> {
        if let Some(p) = self.domaines.iter().find(|p| p.id == domaine) {
            return Some((p.poids, None));
        }
        self.herites
            .iter()
            .find(|h| h.domaine.id == domaine)
            .map(|h| (h.domaine.poids, Some(h.de.as_str())))
    }
}

/// **Chaque photo et chaque annotation d'un tableau**, avec sa boîte et son texte.
pub(crate) fn decrire_le_tableau(board: &Board, catalogue: &[Domain]) -> Vec<Decrit> {
    let photos = board.images.iter().map(|i| Decrit {
        id: i.id.clone(),
        sorte: Sorte::Photo,
        boite: i.rect(),
        texte: None,
        membrane: i.membrane_id.clone(),
        source: None,
        cible: None,
        relation: None,
        operateur: None,
        couleur: None,
        minimisee: false,
        adresse: i.source_url.clone(),
        ouvre: None,
        domaines: decrire_les_domaines(catalogue, &i.domains),
        herites: Vec::new(),
        date: i.temporal_anchor.clone(),
    });
    // La boîte d'une flèche, dite à une IA, est celle de son tracé : là où l'humain la voit
    // (ANCRE-1), jamais la copie de ses bouts.
    let boites = crate::arrow::boites_du_tableau(board);
    let boite = |id: &str| boites.get(id).copied();
    let annotations = board.annotations.iter().map(|a| Decrit {
        boite: crate::arrow::enveloppe_with(a, boite).unwrap_or_else(|| a.bounds()),
        ..decrire_une_annotation(a, catalogue)
    });
    let dossiers = board.folders.iter().map(decrire_un_dossier);
    let mut decrits: Vec<Decrit> = photos.chain(annotations).chain(dossiers).collect();
    heriter(&mut decrits);
    decrits
}

/// **DOM-6** : chaque nœud reçoit les domaines de ses membranes, de la plus proche à la plus
/// lointaine, sans ceux qu'il porte ni ceux qu'une plus proche a déjà donnés. Sa membrane d'abord : ce
/// qu'elle porte, puis ce qu'elle hérite, dit tous ses étages d'un coup (🐞 439 : les remonter depuis chaque
/// nœud coûtait le cube de la profondeur, 6 s pour 3 000 membranes l'une dans l'autre).
fn heriter(decrits: &mut [Decrit]) {
    let rang: std::collections::HashMap<&str, usize> = decrits
        .iter()
        .enumerate()
        .map(|(i, d)| (d.id.as_str(), i))
        .collect();
    let meres: Vec<Option<usize>> = decrits
        .iter()
        .map(|d| rang.get(d.membrane.as_deref()?).copied())
        .collect();
    for i in crate::membrane_space::meres_d_abord(&meres) {
        if let Some(m) = meres[i] {
            decrits[i].herites = de_sa_membrane(&decrits[i], &decrits[m]);
        }
    }
}

/// Ce qu'un nœud hérite, sa membrane ayant déjà ce qu'elle hérite elle-même.
fn de_sa_membrane(noeud: &Decrit, membrane: &Decrit) -> Vec<Herite> {
    let portes = membrane.domaines.iter().map(|p| Herite {
        domaine: p.clone(),
        de: membrane.id.clone(),
    });
    let mut herites: Vec<Herite> = Vec::new();
    for h in portes.chain(membrane.herites.iter().cloned()) {
        let deja = noeud.domaines.iter().any(|q| q.id == h.domaine.id)
            || herites.iter().any(|d| d.domaine.id == h.domaine.id);
        if !deja {
            herites.push(h);
        }
    }
    herites
}

fn decrire_une_annotation(a: &Annotation, catalogue: &[Domain]) -> Decrit {
    let (source, cible, relation) = match a {
        Annotation::Arrow {
            source_id,
            target_id,
            predicate,
            ..
        } => (source_id.clone(), target_id.clone(), *predicate),
        _ => (None, None, None),
    };
    let operateur = match a {
        Annotation::Sticky { operator, .. } => *operator,
        _ => None,
    };
    Decrit {
        id: a.id().to_string(),
        sorte: Sorte::de(a),
        boite: a.bounds(),
        texte: texte_porte(a),
        membrane: a.membrane_id().map(str::to_string),
        source,
        cible,
        relation,
        operateur,
        couleur: a.couleur_propre().map(str::to_string),
        minimisee: false,
        adresse: None,
        ouvre: None,
        domaines: decrire_les_domaines(catalogue, a.domains()),
        herites: Vec::new(),
        date: a.temporal_anchor().cloned(),
    }
}

/// **MCP-DOSSIER-1 — un dossier, tel qu'un agent le lit** (demande du 23/11 : *« réparer le MCP »* ;
/// celle d'une IA, le 22/11 : *« les dossiers sont invisibles pour une IA ; ça va contre ta règle
/// "lu par un humain ET par une IA de la même façon" »*). Ce que l'humain voit d'un dossier : sa
/// boîte, son nom, sa couleur s'il en a reçu une ; et ce qu'il ouvre, où l'agent entre comme
/// l'humain d'un double-clic.
fn decrire_un_dossier(f: &crate::types::CanvasFolder) -> Decrit {
    // Sa couleur entière, l'opacité comprise (`#rrggbbaa`, OPACITE-1) : ce que l'humain voit.
    let nee = f.color == crate::types::COULEUR_DE_NAISSANCE;
    let couleur = (!nee).then(|| f.color.clone());
    Decrit {
        id: f.id.clone(),
        sorte: Sorte::Dossier,
        boite: f.rect(),
        texte: Some(f.name.clone()),
        membrane: None,
        source: None,
        cible: None,
        relation: None,
        operateur: None,
        couleur,
        minimisee: false,
        adresse: None,
        ouvre: Some(f.child_board_id.clone()),
        domaines: Vec::new(),
        herites: Vec::new(),
        date: None,
    }
}

/// Le texte qu'une annotation porte — celui d'une flèche compris, que [`Annotation::own_text`]
/// ne rend pas.
pub(super) fn texte_porte(a: &Annotation) -> Option<String> {
    match a {
        Annotation::Arrow { text, .. } => text.clone(),
        _ => a.own_text(),
    }
}

#[cfg(test)]
#[path = "decrit_tests.rs"]
mod tests;
