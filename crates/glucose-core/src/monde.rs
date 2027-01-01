//! **Le monde de Glucose : ±2²³ px, et rien ne s'en échappe en silence** (fiche 405 § 6, fiche 409).
//!
//! Le monde est celui de l'arène ([`crate::fixed::Fx::SPAN`]), décidé le 17/12 : ses
//! documents s'arrêtent à 23 855 px, 350 fois en deçà ; l'arène (la vague 4) reste possible sans
//! migration. Relever cette borne ne coûte rien ; l'abaisser demanderait de ramener des documents.
//!
//! Une taille vit dans le même monde : positive, au moins un [`GRAIN`] (le plus petit écart que le
//! monde distingue, 1/256 px, fiche 72), au plus le monde entier. Une taille négative, nulle ou non
//! finie n'est pas un état que le modèle porte : une plage de cases renversée a gelé l'index
//! (🐞 178, fiche 408).
//!
//! Chaque porte suit la même loi : un fichier, une salle, un collage sont **ramenés** et le
//! disent ([`Project::ramener_au_monde`](crate::types::Project::ramener_au_monde), `monde/ramener.rs`) ; une IA est **refusée**, la règle dans le refus
//! ([`hors_du_monde`], [`taille_impossible`]) ; un déplacement relatif **s'arrête au bord**
//! ([`borner_le_deplacement`]) ; la vue aussi (`Viewport::normalized`).

use crate::fixed::{Fx, FRAC_BITS};
use crate::geometry::Rect;

pub(crate) mod pas;
mod ramener;
pub(crate) use ramener::AuMonde;
pub use ramener::{Ramene, Ramenes};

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

/// **Deux places à moins d'un grain sont la même** : le monde ne les distingue pas. Avancer puis reculer du
/// même pas, en nombres à virgule, peut manquer la place d'un milliardième.
pub fn meme_place(a: Rect, b: Rect) -> bool {
    pareils(a.left, b.left) && pareils(a.top, b.top)
}

/// La même place ([`meme_place`]) et la même taille.
pub fn meme_boite(a: Rect, b: Rect) -> bool {
    meme_place(a, b) && meme_taille(a, b)
}

/// **Deux tailles à moins d'un grain sont la même** : une membrane qui passe de l'une à l'autre n'a pas grandi.
pub fn meme_taille(a: Rect, b: Rect) -> bool {
    pareils(a.width, b.width) && pareils(a.height, b.height)
}

/// Deux nombres du monde que moins d'un grain sépare.
pub fn pareils(a: f64, b: f64) -> bool {
    (a - b).abs() < GRAIN
}

/// **Ce segment tient-il déjà dans le monde ?** À un demi-grain près, ce que le monde ne distingue
/// pas : un nœud poussé contre le bord peut en dépasser d'un arrondi, et n'en est pas sorti.
fn tient(debut: f64, longueur: f64) -> bool {
    let bord = MONDE + GRAIN / 2.0;
    debut >= -bord && debut + longueur <= bord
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
    if tient(debut, l) {
        return (debut, l);
    }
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

/// **Ce qu'une porte dit d'un document ramené** ; `None` s'il n'y avait rien. Le monde a sa phrase
/// (fiche 409), l'épaisseur la sienne (🐞 188) : chacun dit ce qui s'est passé avec ses mots.
pub fn phrase_du_monde(ramenes: &[Ramene]) -> Option<String> {
    let loins: Vec<f64> = (ramenes.iter())
        .filter_map(|r| match r {
            Ramene::Monde { loin, .. } => Some(*loin),
            Ramene::Epaisseur { .. } | Ramene::Poids { .. } => None,
        })
        .collect();
    let epaisseurs: Vec<(f64, f64)> = (ramenes.iter())
        .filter_map(|r| match r {
            Ramene::Epaisseur { avant, apres, .. } => Some((*avant, *apres)),
            Ramene::Monde { .. } | Ramene::Poids { .. } => None,
        })
        .collect();
    let poids = (ramenes.iter())
        .filter(|r| matches!(r, Ramene::Poids { .. }))
        .count();
    let poids = (poids > 0).then(|| {
        format!(
            "Un domaine d'un poids impossible (il va de 0 à 1) est retiré de {}",
            crate::compter::compte(poids, "bloc")
        )
    });
    let monde = (!loins.is_empty()).then(|| {
        let loin = loins.iter().copied().fold(0.0, f64::max);
        format!(
            "{} hors du monde de Glucose (±{MONDE} px) ou de taille impossible, le plus \
             loin à {loin:e} px : {} à son bord",
            crate::compter::compte(loins.len(), "bloc"),
            crate::compter::accorde(loins.len(), "ramené")
        )
    });
    let phrases: Vec<String> = monde
        .into_iter()
        .chain(phrase_des_epaisseurs(&epaisseurs))
        .chain(poids)
        .collect();
    (!phrases.is_empty()).then(|| phrases.join(" ; "))
}

/// **Ce que dit une épaisseur ramenée** (🐞 188).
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
