//! **Lire un canevas au format ouvert JSON Canvas 1.0** (jsoncanvas.org ; Obsidian l'écrit, et
//! Glucose dans sa copie de secours, [`crate::copie_md::canvas`]). Fiche 503.
//!
//! Pur : un texte entre, un tableau sort, avec **les fichiers qu'il nomme** — le noyau ne les ouvre
//! pas, il dit seulement où chacun se pose — et le compte de **ce qui n'a pas d'équivalent**, que
//! l'utilisateur lira. Rien n'est perdu en silence.
//!
//! | JSON Canvas | Glucose |
//! |---|---|
//! | `text`, `link` | un texte ; un post-it si Glucose l'a écrit ainsi (`glucose.sorte`) |
//! | `file` | [`FichierNomme`] : l'application y met son texte, sa photo ou sa tuile |
//! | `group` | une membrane ; ce qu'elle entoure en entier est dedans |
//! | arête | une flèche ; pointe aux deux bouts, elle est à double sens. Le côté où elle s'attache
//!   (`fromSide`, `toSide`) ne se garde ni ne se compte : Glucose le choisit, ses deux bouts restent |
//! | couleur `"1"` à `"6"` | la teinte qu'Obsidian leur donne (la norme n'en fixe aucune) |
//!
//! Le fichier vient d'un inconnu possible : rien ici ne panique ni ne descend la pile, et un nœud
//! qui ne se comprend pas se compte sans emporter les autres.

use crate::error::CoreError;
use crate::geometry::Rect;
use crate::persist::excalidraw::Dedans;
use crate::persist::tauri::{json, Valeur};
use crate::types::{
    Annotation, ArrowPredicate, Board, BoardImage, Domain, DomainAssignment, Inconnu, Project,
    Reserve, TemporalAnchor,
};
use std::collections::{BTreeMap, HashMap};

mod partie;
pub use partie::partie;

/// **Un fichier que le canevas nomme**, et la carte vide qui tient sa place. Le chemin est tel
/// qu'écrit : c'est à qui l'ouvre de vérifier qu'il reste dans le dossier choisi.
#[derive(Debug, Clone, PartialEq)]
pub struct FichierNomme {
    pub chemin: String,
    /// La partie de la note qu'il montre ([`partie`](partie())), telle qu'écrite ; `None` : tout.
    pub partie: Option<String>,
    pub carte: Annotation,
}

impl FichierNomme {
    /// **Son texte prend la carte** ; `miroir` : le nœud qui porte déjà ce fichier.
    pub fn en_texte(mut self, ecrit: String, miroir: Option<String>) -> Ne {
        if let Annotation::Text {
            text, mirror_of, ..
        }
        | Annotation::Sticky {
            text, mirror_of, ..
        } = &mut self.carte
        {
            (*text, *mirror_of) = (ecrit, miroir);
        }
        Ne::Carte(Box::new(self.carte))
    }

    /// **Une tuile qui porte ce nom**, et mène au fichier s'il s'est ouvert ; `fond` et `encre`
    /// l'habillent, sauf la couleur que le canevas lui donne.
    pub fn en_tuile(self, nom: String, chemin: Option<String>, (fond, encre): (&str, &str)) -> Ne {
        let teinte = self.carte.couleur_propre().unwrap_or(fond).to_string();
        let teinte = Some(teinte);
        let mut a = carte(self.carte.id(), nom, self.boite(), teinte, true);
        a.set_membrane_id(self.carte.membrane_id().map(str::to_string));
        a.domains_mut().extend_from_slice(self.carte.domains());
        *a.temporal_anchor_mut() = self.carte.temporal_anchor().cloned();
        *a.reserve_mut() = self.carte.reserve().clone();
        if let Annotation::Sticky {
            source_file, color, ..
        } = &mut a
        {
            (*source_file, *color) = (chemin, Some(encre.to_string()));
        }
        Ne::Carte(Box::new(a))
    }

    /// **La photo, à sa place** ; `src` dit où la lire.
    pub fn en_photo(self, src: String, (largeur, hauteur): (u32, u32)) -> Ne {
        let r = self.boite();
        // Le modèle ancre une photo par son centre.
        let c = r.center();
        let mut img = BoardImage::new(self.carte.id(), c.x, c.y, r.width, r.height);
        (img.original_width, img.original_height) = (f64::from(largeur), f64::from(hauteur));
        img.membrane_id = self.carte.membrane_id().map(str::to_string);
        img.domains = self.carte.domains().to_vec();
        img.temporal_anchor = self.carte.temporal_anchor().cloned();
        img.reserve = self.carte.reserve().clone();
        img.src = Some(src);
        Ne::Photo(Box::new(img))
    }

    fn boite(&self) -> Rect {
        // Toujours une carte à boîte : `un_noeud` n'en fait pas d'autre.
        let r = self.carte.rect();
        r.unwrap_or(Rect::new(0.0, 0.0, 1.0, 1.0))
    }
}

/// **Un canevas lu.**
#[derive(Debug, Clone, PartialEq)]
pub struct Canevas {
    pub tableau: Board,
    pub fichiers: Vec<FichierNomme>,
    /// Les images qu'il porte en lui : un dessin d'Excalidraw ([`super::excalidraw`]) ; jamais un `.canvas`.
    pub dedans: Vec<Dedans>,
    /// Ses post-it grandissent plutôt que de couper leur texte : ils étaient des formes, dont le texte
    /// tenait. Un `.canvas` garde la taille écrite.
    pub textes_entiers: bool,
    /// Les domaines que ses nœuds portent, si Glucose l'a écrit.
    pub domaines: Vec<Domain>,
    /// Ce qui n'a pas d'équivalent dans Glucose, et combien de fois.
    pub omis: BTreeMap<&'static str, usize>,
}

/// Les teintes des six préréglages, celles du thème sombre d'Obsidian.
const PREREGLAGES: [&str; 6] = [
    "#fb464c", "#e9973f", "#e0de71", "#44cf6e", "#53dfdd", "#a882ff",
];

pub const SANS_PLACE: &str = "nœud sans place ni taille";
pub const SORTE_INCONNUE: &str = "nœud d'une sorte inconnue";
pub const SANS_BOUTS: &str = "flèche dont un bout n'existe pas";
pub const SANS_POINTE: &str = "trait sans pointe, devenu une flèche";
pub const COULEUR_INCONNUE: &str = "couleur illisible";
pub const FOND_DE_GROUPE: &str = "image de fond d'un groupe";
pub const A_RECALCULER: &str = "note qu'un autre programme avait calculée, à refaire";
pub const MISE_EN_FORME: &str = "mise en forme ajoutée par un greffon d'Obsidian";

/// **Ce qu'un fichier nommé est devenu** : une carte, ou une photo dont `src` dit où la lire.
#[derive(Debug, Clone, PartialEq)]
pub enum Ne {
    Carte(Box<Annotation>),
    Photo(Box<BoardImage>),
}

impl Canevas {
    /// Ses nœuds et ses flèches, sans les fichiers qu'il nomme.
    pub fn cartes(&self) -> impl Iterator<Item = &Annotation> {
        self.tableau.annotations.iter()
    }

    /// Les mêmes, à mettre à la mesure des vrais textes.
    pub fn cartes_a_mesurer(&mut self) -> impl Iterator<Item = &mut Annotation> {
        self.tableau.annotations.iter_mut()
    }

    /// **Le document d'un seul tableau que ce canevas donne**, une fois ses fichiers devenus des
    /// nœuds. Les flèches se rangent après eux : dessus.
    pub fn en_document(self, nom: &str, nes: Vec<Ne>) -> Project {
        let mut tableau = self.tableau;
        let est_une_fleche = |a: &Annotation| matches!(a, Annotation::Arrow { .. });
        let (fleches, mut autres): (Vec<_>, Vec<_>) =
            tableau.annotations.into_iter().partition(est_une_fleche);
        for ne in nes {
            match ne {
                Ne::Carte(a) => autres.push(*a),
                Ne::Photo(p) => tableau.images.push(*p),
            }
        }
        autres.extend(fleches);
        tableau.annotations = autres;
        let mut projet = Project::new(nom);
        projet.active_board_id.clone_from(&tableau.id);
        projet.boards = vec![tableau];
        projet.domains = self.domaines;
        projet
    }
}

/// Ce que Glucose avait laissé de côté en écrivant cette carte.
pub const ABSENT: &str = "nœud ou flèche que la copie de Glucose ne portait pas";

pub(super) type Omis = BTreeMap<&'static str, usize>;

pub(super) fn omettre(omis: &mut Omis, quoi: &'static str) {
    *omis.entry(quoi).or_insert(0) += 1;
}

/// Une couleur, si Glucose sait la lire : `#rgb`, `#rrggbb`, ou un préréglage.
fn couleur(v: &Valeur, omis: &mut Omis) -> Option<String> {
    let c = v.texte("color")?;
    let hexa = |h: &str| matches!(h.len(), 3 | 6) && h.bytes().all(|o| o.is_ascii_hexdigit());
    let lue = match c.parse::<usize>() {
        Ok(n @ 1..=6) => Some(PREREGLAGES[n - 1].to_string()),
        _ => c.strip_prefix('#').filter(|h| hexa(h)).map(|_| c.into()),
    };
    if lue.is_none() {
        omettre(omis, COULEUR_INCONNUE);
    }
    lue
}

/// La forme, le bord ou le trait qu'un greffon a donnés à ce nœud ou à cette arête (Advanced Canvas :
/// `styleAttributes`). Vide ou tout à `null`, il n'a rien changé : rien ne se perd.
fn mise_en_forme(v: &Valeur, omis: &mut Omis) {
    if let Some(Valeur::Carte(m)) = v.champ("styleAttributes") {
        if m.values().any(|x| !matches!(x, Valeur::Nul)) {
            omettre(omis, MISE_EN_FORME);
        }
    }
}

/// Ce nom, ou le premier libre qui le suit.
fn nom_libre(voulu: &str, pris: impl Fn(&str) -> bool) -> String {
    let voisins = (2..).map(|n| format!("{voulu}-{n}"));
    let mut noms = std::iter::once(voulu.to_string()).chain(voisins);
    noms.find(|n| !pris(n)).unwrap_or_default()
}

fn boite(v: &Valeur) -> Option<Rect> {
    Some(Rect::new(
        v.nombre("x")?,
        v.nombre("y")?,
        v.nombre("width")?.max(1.0),
        v.nombre("height")?.max(1.0),
    ))
}

/// Ce que Glucose a ajouté à ce nœud en l'écrivant : la norme n'interdit aucune clé de plus.
fn de_glucose<'a>(v: &'a Valeur, cle: &str) -> Option<&'a str> {
    v.champ("glucose")?.texte(cle)
}

/// **L'identité d'un domaine de la carte** : celle de sa naissance si Glucose l'a écrite (DOM-5), sinon
/// son nom — il naîtra dans le document qui le reçoit.
fn identite(d: &Valeur) -> Option<String> {
    let dite = d.texte("naissance").filter(|n| !n.is_empty());
    dite.or_else(|| d.texte("nom")).map(str::to_string)
}

/// **La réserve d'un nœud, relue** (579). Entre-temps, son texte a pu changer dans Obsidian, et sa place s'est arrondie : ce qui tient à
/// l'un ou à l'autre n'est plus sûr, et se compte. Ce que quelqu'un a écrit ou choisi ne tient à rien, et revient.
fn la_reserve(g: &Valeur, omis: &mut Omis) -> Reserve {
    let mut lus = Vec::new();
    for c in g.liste("reserve") {
        let garde = c.entier("tient").and_then(|n| u8::try_from(n).ok());
        let valeur = c.texte("valeur").and_then(crate::encodage::base64);
        match (c.texte("nom"), garde, valeur) {
            (Some(nom), Some(garde @ Inconnu::SEUL), Some(valeur)) => lus.push(Inconnu {
                nom: nom.to_string(),
                garde,
                valeur,
            }),
            _ => omettre(omis, A_RECALCULER),
        }
    }
    Reserve::de(lus)
}

/// Les domaines, la date et la réserve que Glucose a écrits avec ce nœud.
fn le_sens(v: &Valeur, a: &mut Annotation, omis: &mut Omis) {
    let Some(g) = v.champ("glucose") else {
        return;
    };
    *a.reserve_mut() = la_reserve(g, omis);
    for d in g.liste("domaines") {
        if let (Some(domain_id), Some(poids)) = (identite(d), d.nombre("poids")) {
            a.domains_mut().push(DomainAssignment {
                domain_id,
                weight: poids.clamp(0.0, 1.0),
            });
        }
    }
    if let Some(d) = g.champ("date") {
        if let (Some(start), Some(end)) = (d.entier("de"), d.entier("a")) {
            let label = d.texte("mot").map(str::to_string);
            *a.temporal_anchor_mut() = Some(TemporalAnchor { start, end, label });
        }
    }
}

/// Le catalogue de ces domaines, chacun une fois, avec son allure.
fn le_catalogue(v: &Valeur) -> Vec<Domain> {
    let liste = v.champ("glucose").map_or(&[][..], |g| g.liste("domaines"));
    let mut lus = BTreeMap::new();
    for d in liste {
        if let (Some(id), Some(nom)) = (identite(d), d.texte("nom")) {
            lus.entry(id.clone()).or_insert_with(|| Domain {
                id,
                name: nom.to_string(),
                color: d.texte("couleur").unwrap_or("#888888").to_string(),
                icon: d.texte("signe").unwrap_or_default().to_string(),
                defini_a: d.entier("le").unwrap_or(0),
            });
        }
    }
    lus.into_values().collect()
}

/// Un texte ou un post-it, à cette place.
fn carte(id: &str, texte: String, r: Rect, teinte: Option<String>, post_it: bool) -> Annotation {
    let mut a = if post_it {
        Annotation::sticky(id, r.left, r.top, texte)
    } else {
        Annotation::text(id, r.left, r.top, texte)
    };
    match &mut a {
        Annotation::Text {
            width,
            height,
            color: c,
            ..
        }
        | Annotation::Sticky {
            width,
            height,
            bg_color: c,
            ..
        } => {
            (*width, *height) = (Some(r.width), Some(r.height));
            *c = teinte;
        }
        _ => {}
    }
    a
}

/// La lecture en cours : ce qui est posé, et où.
#[derive(Default)]
struct Lecture {
    groupes: Vec<(Annotation, Rect)>,
    cartes: Vec<(Annotation, Rect)>,
    fichiers: Vec<FichierNomme>,
    /// La boîte de chaque nœud posé, par le nom que le canevas lui donne.
    boites: HashMap<String, Rect>,
    omis: Omis,
}

impl Lecture {
    fn un_noeud(&mut self, v: &Valeur, adresse: impl Fn(&str) -> String) {
        let Some(r) = boite(v) else {
            return omettre(&mut self.omis, SANS_PLACE);
        };
        // Un nom déjà pris, ou absent : le contenu compte plus que son nom.
        let id = &nom_libre(v.texte("id").unwrap_or("noeud"), |n| {
            self.boites.contains_key(n)
        });
        let teinte = couleur(v, &mut self.omis);
        mise_en_forme(v, &mut self.omis);
        let post_it = de_glucose(v, "sorte") == Some("sticky");
        let mut une_carte = |texte: String, teinte| {
            let mut a = carte(id, texte, r, teinte, post_it);
            le_sens(v, &mut a, &mut self.omis);
            a
        };
        match v.texte("type") {
            Some("text") => {
                let t = v.texte("text").unwrap_or_default().to_string();
                self.cartes.push((une_carte(t, teinte), r));
            }
            Some("link") => {
                let t = adresse(v.texte("url").unwrap_or_default());
                self.cartes.push((une_carte(t, teinte), r));
            }
            Some("file") => {
                let sous = v.texte("subpath").filter(|s| !s.is_empty());
                self.fichiers.push(FichierNomme {
                    chemin: v.texte("file").unwrap_or_default().to_string(),
                    partie: sous.map(str::to_string),
                    carte: une_carte(String::new(), teinte),
                });
            }
            Some("group") => {
                if v.champ("background").is_some() {
                    omettre(&mut self.omis, FOND_DE_GROUPE);
                }
                let mut m = Annotation::membrane(id, r.left, r.top, r.width, r.height);
                if let Annotation::Membrane { color, text, .. } = &mut m {
                    *color = teinte;
                    *text = v.texte("label").map(str::to_string);
                }
                le_sens(v, &mut m, &mut self.omis);
                self.groupes.push((m, r));
            }
            _ => return omettre(&mut self.omis, SORTE_INCONNUE),
        }
        self.boites.insert(id.to_string(), r);
    }

    /// **Un groupe contient ce qu'il entoure en entier** : la norme ne nomme pas d'autre lien. Le
    /// plus petit d'abord ; deux groupes égaux se rangent dans leur ordre, jamais l'un dans l'autre
    /// des deux côtés.
    fn ranger(&mut self) {
        let mut par_taille: Vec<usize> = (0..self.groupes.len()).collect();
        let aire = |r: &Rect| r.width * r.height;
        par_taille.sort_by(|&a, &b| {
            let (ra, rb) = (&self.groupes[a].1, &self.groupes[b].1);
            aire(ra).total_cmp(&aire(rb)).then(b.cmp(&a))
        });
        let tries: Vec<(String, Rect)> = par_taille
            .iter()
            .map(|&i| (self.groupes[i].0.id().to_string(), self.groupes[i].1))
            .collect();
        let dans = |depuis: usize, r: Rect| {
            let autour = tries[depuis..].iter().find(|(_, g)| g.contains_rect(r));
            autour.map(|(id, _)| id.clone())
        };
        for (rang, &i) in par_taille.iter().enumerate() {
            let r = self.groupes[i].1;
            self.groupes[i].0.set_membrane_id(dans(rang + 1, r));
        }
        for (a, r) in &mut self.cartes {
            a.set_membrane_id(dans(0, *r));
        }
        for f in &mut self.fichiers {
            let r = f.boite();
            f.carte.set_membrane_id(dans(0, r));
        }
    }

    fn une_arete(&mut self, v: &Valeur) -> Option<Annotation> {
        let bout = |cle: &str| {
            let id = v.texte(cle)?;
            Some((id.to_string(), *self.boites.get(id)?))
        };
        let (Some(de), Some(vers)) = (bout("fromNode"), bout("toNode")) else {
            omettre(&mut self.omis, SANS_BOUTS);
            return None;
        };
        let pointe = |cle: &str, defaut: bool| v.texte(cle).map_or(defaut, |e| e == "arrow");
        let (au_debut, au_bout) = (pointe("fromEnd", false), pointe("toEnd", true));
        if !au_debut && !au_bout {
            omettre(&mut self.omis, SANS_POINTE);
        }
        mise_en_forme(v, &mut self.omis);
        // Une pointe au seul départ : la même flèche, lue dans l'autre sens.
        let (de, vers) = if au_debut && !au_bout {
            (vers, de)
        } else {
            (de, vers)
        };
        let milieu = |r: Rect| (r.left + r.width / 2.0, r.top + r.height / 2.0);
        let ((x, y), (x2, y2)) = (milieu(de.1), milieu(vers.1));
        let mut a = Annotation::arrow(v.texte("id").unwrap_or("arete"), x, y, x2, y2);
        let teinte = couleur(v, &mut self.omis);
        if let Annotation::Arrow {
            text,
            color,
            arrow_bidirectional,
            predicate,
            source_id,
            target_id,
            ..
        } = &mut a
        {
            *text = v.texte("label").map(str::to_string);
            *color = teinte;
            *arrow_bidirectional = au_debut && au_bout;
            *predicate = de_glucose(v, "relation")
                .and_then(|r| ArrowPredicate::ALL.into_iter().find(|p| p.as_str() == r));
            (*source_id, *target_id) = (Some(de.0), Some(vers.0));
        }
        le_sens(v, &mut a, &mut self.omis);
        Some(a)
    }
}

/// **Lit un canevas.** `adresse` : comment une adresse web s'écrit dans un texte de Glucose.
pub fn lire(texte: &str, adresse: impl Fn(&str) -> String) -> Result<Canevas, CoreError> {
    let illisible = |detail: String| {
        CoreError::DeserializationError(format!("canevas illisible (JSON Canvas) : {detail}"))
    };
    // Le BOM qu'un éditeur de Windows pose en tête n'est pas du JSON.
    let v = json::lire(texte.trim_start_matches('\u{feff}')).map_err(|e| {
        let dit = e.to_string();
        illisible(
            dit.split_once("illisible : ")
                .map_or(dit.clone(), |(_, fin)| fin.into()),
        )
    })?;
    if !v.est_carte() {
        return Err(illisible("ce n'est pas un canevas".into()));
    }
    let mut l = Lecture::default();
    for n in v.liste("nodes") {
        l.un_noeud(n, &adresse);
    }
    l.ranger();
    let mut noms: std::collections::HashSet<String> = l.boites.keys().cloned().collect();
    let mut fleches = Vec::new();
    for e in v.liste("edges") {
        if let Some(mut a) = l.une_arete(e) {
            // Une arête peut porter le nom d'un nœud : Glucose veut des noms uniques.
            let nom = nom_libre(a.id(), |n| noms.contains(n));
            noms.insert(nom.clone());
            a.set_id(nom);
            fleches.push(a);
        }
    }
    let mut tableau = Board::new("main", "Canevas");
    // Un groupe est dessous (il s'écrit d'abord), et les plus grands dessous les plus petits.
    tableau.annotations = l.groupes.into_iter().map(|(a, _)| a).collect();
    tableau
        .annotations
        .extend(l.cartes.into_iter().map(|(a, _)| a));
    tableau.annotations.append(&mut fleches);
    let absents = v.champ("glucose").and_then(|g| g.entier("absents"));
    if let Some(n @ 1..) = absents.and_then(|n| usize::try_from(n).ok()) {
        l.omis.insert(ABSENT, n);
    }
    Ok(Canevas {
        tableau,
        fichiers: l.fichiers,
        dedans: Vec::new(),
        textes_entiers: false,
        domaines: le_catalogue(&v),
        omis: l.omis,
    })
}

#[cfg(test)]
mod tests;
