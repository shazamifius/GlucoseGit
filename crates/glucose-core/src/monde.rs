//! **Le monde de Glucose : ±2²³ px, et rien ne s'en échappe en silence** (fiche 405 § 6, fiche 409).
//!
//! Le monde est celui de l'arène ([`crate::fixed::Fx::SPAN`]), décidé par le chef le 17/12 : ses
//! documents s'arrêtent à 23 855 px, 350 fois en deçà ; l'arène (la vague 4) reste possible sans
//! migration. Relever cette borne ne coûte rien ; l'abaisser demanderait de ramener des documents.
//!
//! Une taille vit dans le même monde : positive, au moins un [`GRAIN`] (le plus petit écart que le
//! monde distingue, 1/256 px, fiche 72), au plus le monde entier. Une taille négative, nulle ou non
//! finie n'est pas un état que le modèle porte : une plage de cases renversée a gelé l'index
//! (🐞 178, fiche 408).
//!
//! Chaque porte fait ce que dit le chef : un fichier, une salle, un collage sont **ramenés** et le
//! disent ([`Project::ramener_au_monde`]) ; une IA est **refusée**, la règle dans le refus
//! ([`hors_du_monde`], [`taille_impossible`]) ; un déplacement relatif **s'arrête au bord**
//! ([`borner_le_deplacement`]) ; la vue aussi (`Viewport::normalized`).

use crate::fixed::{Fx, FRAC_BITS};
use crate::geometry::Rect;
use crate::types::{Annotation, Board, Project};

/// La moitié du monde : une coordonnée vit dans `[-MONDE, MONDE]`.
pub const MONDE: f64 = Fx::SPAN;

/// Le plus petit écart que le monde distingue : 2⁻⁸ px (fiche 72, `FRAC_BITS`).
pub const GRAIN: f64 = 1.0 / (1u32 << FRAC_BITS) as f64;

/// La plus grande taille : le monde d'un bord à l'autre.
pub const TAILLE_MAX: f64 = 2.0 * MONDE;

/// Une coordonnée ramenée au monde : au bord le plus proche, l'origine pour ce qui n'est pas un
/// nombre.
pub fn coordonnee(v: f64) -> f64 {
    if v.is_nan() {
        0.0
    } else {
        v.clamp(-MONDE, MONDE)
    }
}

/// Une taille ramenée au monde : sa grandeur, entre un grain et le monde entier.
pub fn taille(t: f64) -> f64 {
    if t.is_nan() {
        GRAIN
    } else {
        t.abs().clamp(GRAIN, TAILLE_MAX)
    }
}

/// **Un côté d'une boîte ramené** : une taille négative est la même boîte décrite depuis son
/// autre coin, puis la boîte entière glisse dans le monde.
fn cote(debut: f64, longueur: f64) -> (f64, f64) {
    let (debut, longueur) = if longueur < 0.0 {
        (debut + longueur, -longueur)
    } else {
        (debut, longueur)
    };
    let l = taille(longueur);
    (coordonnee(debut).clamp(-MONDE, MONDE - l), l)
}

/// Une boîte `(x, y, largeur, hauteur)` ramenée dans le monde.
pub fn boite((x, y, l, h): (f64, f64, f64, f64)) -> (f64, f64, f64, f64) {
    let ((x, l), (y, h)) = (cote(x, l), cote(y, h));
    (x, y, l, h)
}

/// **Le refus d'une coordonnée qu'une IA donne hors du monde**, la règle dedans ; `None` si elle y
/// est.
pub fn hors_du_monde(cle: &str, v: f64) -> Option<String> {
    (!(v.is_finite() && v.abs() <= MONDE)).then(|| {
        format!(
            "{cle} = {v} est hors du monde de Glucose : une coordonnée va de −{MONDE} à {MONDE} px"
        )
    })
}

/// **Le refus d'une taille impossible** : négative, nulle, non finie ou plus grande que le monde.
pub fn taille_impossible(cle: &str, t: f64) -> Option<String> {
    (!(t.is_finite() && (GRAIN..=TAILLE_MAX).contains(&t)))
        .then(|| format!("{cle} = {t} n'est pas une taille : elle va de {GRAIN} à {TAILLE_MAX} px"))
}

/// **Le bord du monde, en quatre murs** (🐞 182, fiches 418 et 424) : tout ce qui sort du monde,
/// à gauche, à droite, au-dessus, au-dessous. Chaque mur couvre ce qu'une coordonnée du monde plus
/// une taille du monde peut atteindre. La place les évite (PLACE-1) ; un texte qui grandit s'en
/// écarte comme d'une photo verrouillée.
pub fn murs_du_monde() -> [Rect; 4] {
    let (m, loin) = (MONDE, 4.0 * MONDE);
    [
        Rect::new(-loin, -loin, loin - m, 2.0 * loin), // à gauche
        Rect::new(m, -loin, loin - m, 2.0 * loin),     // à droite
        Rect::new(-loin, -loin, 2.0 * loin, loin - m), // au-dessus
        Rect::new(-loin, m, 2.0 * loin, loin - m),     // au-dessous
    ]
}

/// **Un déplacement relatif s'arrête au bord** : ce qui bouge (`emporte`, la boîte qui l'englobe)
/// ne sort pas du monde. Ce qui en est déjà sorti ne s'en éloigne pas. C'est le vecteur qui est
/// borné, pas les positions : le journal l'écrit tel quel, et son inverse défait exactement.
pub fn borner_le_deplacement(emporte: Rect, (dx, dy): (f64, f64)) -> (f64, f64) {
    let axe = |d: f64, debut: f64, fin: f64| {
        let (bas, haut) = ((-MONDE - debut).min(0.0), (MONDE - fin).max(0.0));
        if d.is_nan() {
            0.0
        } else {
            d.clamp(bas, haut)
        }
    };
    (
        axe(dx, emporte.left, emporte.right()),
        axe(dy, emporte.top, emporte.bottom()),
    )
}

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
        let coin = avant - t0 / 2.0;
        if t0.to_bits() == t1.to_bits() && coin >= -MONDE && coin + t0 <= MONDE {
            avant
        } else {
            apres
        }
    };
    let (nx, ny) = (garde(*x, nx, *l, nl), garde(*y, ny, *h, nh));
    ramener(&mut [x, y, l, h], &[nx, ny, nl, nh])
}

/// Une annotation ramenée : sa boîte, ou, pour une flèche, chacun de ses points — ce qu'elle avait
/// de plus loin — et son épaisseur (celle d'avant, celle où elle est dessinée, 🐞 188).
fn ramener_l_annotation(a: &mut Annotation) -> (Option<f64>, Option<(f64, f64)>) {
    let loin = match a {
        Annotation::Membrane {
            x,
            y,
            width,
            height,
            ..
        } => ramener_la_boite(x, y, width, height),
        Annotation::Text {
            x,
            y,
            width,
            height,
            ..
        }
        | Annotation::Sticky {
            x,
            y,
            width,
            height,
            ..
        } => {
            // Une taille absente se mesure au texte : seule une taille donnée se ramène.
            let (mut l, mut h) = (width.unwrap_or(GRAIN), height.unwrap_or(GRAIN));
            let loin = ramener_la_boite(x, y, &mut l, &mut h);
            *width = width.map(|_| l);
            *height = height.map(|_| h);
            loin
        }
        Annotation::Arrow {
            x,
            y,
            x2,
            y2,
            waypoints,
            stroke_width,
            ..
        } => {
            let mut points: Vec<&mut f64> = vec![x, y, x2, y2];
            points.extend(waypoints.iter_mut().flat_map(|p| [&mut p.x, &mut p.y]));
            let nouvelles: Vec<f64> = points.iter().map(|v| coordonnee(**v)).collect();
            let loin = ramener(&mut points, &nouvelles);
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

/// **Ce qu'une lecture a ramené**, chacun avec ses mots (🐞 188, le chef du 18/12 à 9 h 01) : un nœud
/// hors du monde ou de taille impossible, et ce qu'il avait de plus loin ; ou une flèche d'une
/// épaisseur qu'aucun geste ne pose, celle qu'elle avait et celle où elle est dessinée.
#[derive(Debug, Clone, PartialEq)]
pub enum Ramene {
    Monde { id: String, loin: f64 },
    Epaisseur { id: String, avant: f64, apres: f64 },
}

impl Ramene {
    /// Le nœud ramené.
    pub fn id(&self) -> &str {
        match self {
            Self::Monde { id, .. } | Self::Epaisseur { id, .. } => id,
        }
    }
}

/// Les nœuds d'un tableau ramenés.
fn ramener_le_tableau(b: &mut Board) -> Vec<Ramene> {
    let mut ramenes = Vec::new();
    let mut noter = |id: &str, loin: Option<f64>, epaisse: Option<(f64, f64)>| {
        if let Some(loin) = loin {
            let id = id.to_string();
            ramenes.push(Ramene::Monde { id, loin });
        }
        if let Some((avant, apres)) = epaisse {
            let id = id.to_string();
            ramenes.push(Ramene::Epaisseur { id, avant, apres });
        }
    };
    for i in &mut b.images {
        let loin = ramener_par_le_centre(&mut i.x, &mut i.y, &mut i.width, &mut i.height);
        noter(&i.id, loin, None);
    }
    for f in &mut b.folders {
        let loin = ramener_la_boite(&mut f.x, &mut f.y, &mut f.width, &mut f.height);
        noter(&f.id, loin, None);
    }
    for p in &mut b.panels {
        let loin = ramener_la_boite(&mut p.x, &mut p.y, &mut p.width, &mut p.height);
        noter(&p.id, loin, None);
    }
    for z in &mut b.zones {
        let loin = ramener_la_boite(&mut z.x, &mut z.y, &mut z.width, &mut z.height);
        noter(&z.slot_id, loin, None);
    }
    for a in &mut b.annotations {
        let (loin, epaisse) = ramener_l_annotation(a);
        noter(a.id(), loin, epaisse);
    }
    b.viewport = b.viewport.normalized();
    for vue in b.bookmarks.values_mut() {
        *vue = vue.normalized();
    }
    ramenes
}

impl Project {
    /// **Ramène dans le monde tout ce qui en sort** — position, taille comprise —, au bord le plus
    /// proche, sans toucher à rien d'autre. Rend chaque nœud ramené et ce qu'il avait de plus
    /// loin : la porte qui l'appelle le dit (« 3 nœuds hors du monde, le plus loin à 1,2 × 10²⁰
    /// px : ramenés à son bord »). Idempotent : un document du monde n'y change pas d'un bit.
    pub fn ramener_au_monde(&mut self) -> Vec<Ramene> {
        self.boards
            .iter_mut()
            .flat_map(ramener_le_tableau)
            .collect()
    }
}

impl crate::store::Store {
    /// Ramène le document dans le monde, hors du journal, et garde ce qui l'a été pour l'unique
    /// endroit du bureau qui le dit (`Store::ramenes_au_monde`).
    pub(crate) fn ramener_au_monde(&mut self) {
        let ramenes = self.project.ramener_au_monde();
        self.ramenes_au_monde.extend(ramenes);
    }
}

/// **Ce qu'une porte dit d'un document ramené** ; `None` s'il n'y avait rien. Le monde a sa phrase
/// (fiche 409), l'épaisseur la sienne (🐞 188) : chacun dit ce qui s'est passé avec ses mots.
pub fn phrase_du_monde(ramenes: &[Ramene]) -> Option<String> {
    let loins: Vec<f64> = (ramenes.iter())
        .filter_map(|r| match r {
            Ramene::Monde { loin, .. } => Some(*loin),
            Ramene::Epaisseur { .. } => None,
        })
        .collect();
    let epaisseurs: Vec<(f64, f64)> = (ramenes.iter())
        .filter_map(|r| match r {
            Ramene::Epaisseur { avant, apres, .. } => Some((*avant, *apres)),
            Ramene::Monde { .. } => None,
        })
        .collect();
    let monde = (!loins.is_empty()).then(|| {
        let loin = loins.iter().copied().fold(0.0, f64::max);
        format!(
            "{} nœud(s) hors du monde de Glucose (±{MONDE} px) ou de taille impossible, le plus \
             loin à {loin:e} px : ramené(s) à son bord",
            loins.len()
        )
    });
    let phrases: Vec<String> = monde
        .into_iter()
        .chain(phrase_des_epaisseurs(&epaisseurs))
        .collect();
    (!phrases.is_empty()).then(|| phrases.join(" ; "))
}

/// **Ce que dit une épaisseur ramenée** (🐞 188, les mots du chef du 18/12 à 9 h 01).
fn phrase_des_epaisseurs(epaisseurs: &[(f64, f64)]) -> Option<String> {
    use crate::arrow::aspect::EPAISSEURS;
    match epaisseurs {
        [] => None,
        [(avant, apres)] => {
            let avait = if avant.is_nan() {
                "une épaisseur qui n'est pas un nombre".to_string()
            } else {
                format!(
                    "une épaisseur de {}, qu'aucun geste ne pose",
                    nombre(*avant)
                )
            };
            Some(format!(
                "Une flèche avait {avait} : elle est dessinée à {}. Le fichier la garde telle \
                 quelle tant que tu ne la changes pas.",
                nombre(*apres)
            ))
        }
        _ => Some(format!(
            "{} flèches avaient une épaisseur qu'aucun geste ne pose : elles sont dessinées entre \
             {} et {}. Le fichier les garde telles quelles tant que tu ne les changes pas.",
            epaisseurs.len(),
            nombre(EPAISSEURS[0].0),
            nombre(EPAISSEURS[EPAISSEURS.len() - 1].0)
        )),
    }
}

/// Un nombre comme on l'écrit : `5`, `0,01`, `10¹²`, `2,5 × 10¹²`.
fn nombre(v: f64) -> String {
    if v != 0.0 && !(1e-4..1e6).contains(&v.abs()) {
        let ecrit = format!("{v:e}");
        let (mantisse, exposant) = ecrit.split_once('e').unwrap_or((&ecrit, "0"));
        let haut: String = exposant
            .chars()
            .map(|c| match c {
                '-' => '⁻',
                c => "⁰¹²³⁴⁵⁶⁷⁸⁹"
                    .chars()
                    .nth(c.to_digit(10).unwrap_or(0) as usize)
                    .unwrap_or(c),
            })
            .collect();
        return match mantisse {
            "1" => format!("10{haut}"),
            m => format!("{} × 10{haut}", m.replace('.', ",")),
        };
    }
    format!("{v}").replace('.', ",")
}

#[cfg(test)]
#[path = "monde_tests.rs"]
mod tests;
