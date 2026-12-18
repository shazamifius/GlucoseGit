//! **La loi de poussée, des quatre côtés** (fiches 145, 198 ; la garantie, option B du chef, le
//! 17/12 à 5 h 10 : fiche 397) — extrait de `pousser.rs` (cliquet : 600 lignes).
//!
//! Un seul balayage, celui qui pousse vers le bas ([`balayer_compte`]) ; les trois autres côtés
//! sont le même, vu dans un miroir ou de travers ([`Cote::vue`]) : une boîte qui grandit vers le
//! haut pousse vers le haut ce qui est au-dessus, comme elle pousse vers le bas ce qui est dessous.
//!
//! **La garantie** : après une poussée, plus rien de ce qu'elle recouvre de neuf ne chevauche le
//! pousseur. Ce qu'elle recouvre s'écarte du côté où la boîte a grandi — à la poignée d'angle, qui
//! grandit de deux côtés, du seul côté où il est le moins enfoncé, comme dans une résolution de
//! collision. Ce qui chevauchait déjà ne bouge pas (fiche 145 : un désordre d'avant ne saute pas à
//! chaque lettre) ; « déjà » veut une aire commune — le bord haut d'« Ordonner », sans hauteur, ne
//! chevauche rien.

use super::colonnes::Pousseurs;
use super::ECART;
use crate::geometry::Rect;

/// **Un côté où une boîte grandit**, et d'où elle pousse.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::store) enum Cote {
    Bas,
    Droite,
    Haut,
    Gauche,
}

impl Cote {
    pub(super) const TOUS: [Cote; 4] = [Cote::Bas, Cote::Droite, Cote::Haut, Cote::Gauche];

    /// Pousser à droite ou à gauche : ses x pour ses y (fiche 198).
    pub(super) fn de_travers(self) -> bool {
        matches!(self, Cote::Droite | Cote::Gauche)
    }

    /// Pousser vers le haut ou la gauche : le haut pour le bas.
    fn au_miroir(self) -> bool {
        matches!(self, Cote::Haut | Cote::Gauche)
    }

    /// **La boîte vue de ce côté** : ce côté devenu son bas.
    pub(super) fn vue(self, r: Rect) -> Rect {
        let t = if self.de_travers() { transposee(r) } else { r };
        if self.au_miroir() {
            miroir(t)
        } else {
            t
        }
    }

    /// La boîte vue de ce côté, rendue au tableau.
    pub(super) fn rendue(self, v: Rect) -> Rect {
        let t = if self.au_miroir() { miroir(v) } else { v };
        if self.de_travers() {
            transposee(t)
        } else {
            t
        }
    }
}

/// **Une boîte vue de travers** : ses x pour ses y.
fn transposee(r: Rect) -> Rect {
    Rect::new(r.top, r.left, r.height, r.width)
}

/// **Une boîte vue dans un miroir** : son haut pour son bas.
fn miroir(r: Rect) -> Rect {
    Rect::new(r.left, -r.bottom(), r.width, r.height)
}

/// Deux boîtes qui ont une aire en commun (un bord sans épaisseur ne chevauche rien).
pub(super) fn chevauchent(a: Rect, b: Rect) -> bool {
    a.width > 0.0 && a.height > 0.0 && b.width > 0.0 && b.height > 0.0 && a.overlaps(b)
}

/// **Le côté où s'écarte `c`, que le pousseur passé de `cadre` à `neuve` recouvre de neuf** —
/// aucun s'il ne le recouvre pas, ou le chevauchait déjà : parmi les côtés où la boîte a grandi et
/// où `c` dépasse d'elle, celui où il est le moins enfoncé ; le premier de [`Cote::TOUS`] à égalité.
pub(super) fn cote_du_recouvert(cadre: Rect, neuve: Rect, c: Rect) -> Option<Cote> {
    if !chevauchent(neuve, c) || chevauchent(cadre, c) {
        return None;
    }
    let mut choix: Option<(f64, Cote)> = None;
    for cote in Cote::TOUS {
        let (vc, vn, vx) = (cote.vue(cadre), cote.vue(neuve), cote.vue(c));
        if vn.bottom() <= vc.bottom() || vx.bottom() <= vc.bottom() {
            continue;
        }
        let enfonce = vn.bottom() - vx.top;
        if choix.is_none_or(|(e, _)| enfonce < e) {
            choix = Some((enfonce, cote));
        }
    }
    choix.map(|(_, cote)| cote)
}

/// **Le balayage vers le bas** (Force Scan, Misue et al. 1995, sur un axe) : `voisins` sont les
/// nœuds du niveau, le pousseur passe de `cadre` à `neuve`. Ce qui était entièrement dessous et
/// que le pousseur neuf atteint descend du strict nécessaire — l'écart d'origine gardé, au plus
/// `ECART` —, et pousse à son tour, par haut croissant : l'ordre est gardé. Rend la boîte neuve de
/// chaque voisin qui descend, et son travail compté : le nombre de pousseurs que chaque voisin a
/// relus, au total. Un nombre, pas une durée — le même sur toutes les machines : c'est lui qui dit
/// qu'un mur de 6 000 cartes se pousse sans que chacune relise tous les pousseurs (🐞 69, fiche 299).
#[cfg(test)]
pub(super) fn balayer_compte(
    voisins: &[(usize, Rect)],
    cadre: Rect,
    neuve: Rect,
) -> (Vec<(usize, Rect)>, u64) {
    balayer_le_cote(voisins, cadre, neuve, &|_| None, true)
}

/// **Le balayage, et ce que la garantie lui confie** : `choix(i)` dit du voisin `i` qu'on recouvre
/// de neuf s'il est à ce balayage (`Some(true)` : il s'écarte même s'il n'était pas entièrement
/// dessous, ou que le pousseur ne l'atteint qu'en biais) ou à un autre (`Some(false)` : il ne bouge
/// pas ici).
#[cfg(test)]
fn balayer_le_cote(
    voisins: &[(usize, Rect)],
    cadre: Rect,
    neuve: Rect,
    choix: &dyn Fn(usize) -> Option<bool>,
    a_la_portee: bool,
) -> (Vec<(usize, Rect)>, u64) {
    // Un pousseur dont le bas n'avance pas ne pousse rien : le haut qu'il donne à un voisin
    // (`bas + min(ECART, écart)`) ne dépasse jamais le haut de ce voisin ; et la garantie ne confie
    // un voisin qu'à un côté où la boîte a grandi. Pousser sur un axe ne coûte que son balayage.
    if neuve.bottom() <= cadre.bottom() {
        return (Vec::new(), 0);
    }
    // Seul ce qui est entièrement sous le bas de départ peut descendre : un pousseur (le nôtre,
    // ou un voisin poussé, lui-même sous ce bas) ne donne à un nœud qu'un haut plus bas que le sien
    // si le nœud est dessous. Le rang dans `voisins` départage les hauts égaux (le tri reste stable).
    let mut ordre: Vec<(u64, usize)> = (voisins.iter().enumerate())
        .filter(|(i, v)| choix(*i).unwrap_or(v.1.top >= cadre.bottom()))
        .map(|(i, v)| (cle(v.1.top), i))
        .collect();
    ordre.sort_unstable();
    let ordre = ordre.into_iter().map(|(_, i)| i);
    let colonne = super::colonnes::colonne_de(voisins);
    derouler(voisins, ordre, (cadre, neuve), choix, colonne, a_la_portee)
}

/// **La clé d'un haut**, pour ranger des hauts dans l'ordre des nombres (les négatifs compris).
pub(super) fn cle(t: f64) -> u64 {
    let b = t.to_bits();
    if b >> 63 == 1 {
        !b
    } else {
        b | 1 << 63
    }
}

/// **Le balayage déroulé** : `ordre` donne les voisins à lire par haut croissant (le rang dans
/// `voisins` départage les hauts égaux), le pousseur passe de `cadre` à `neuve` ; `colonne`, la
/// largeur des colonnes des pousseurs. Le même pour la loi qui range à chaque poussée et pour le
/// niveau rangé une fois par geste (`niveau.rs`).
pub(super) fn derouler(
    voisins: &[(usize, Rect)],
    ordre: impl Iterator<Item = usize>,
    (cadre, neuve): (Rect, Rect),
    choix: &dyn Fn(usize) -> Option<bool>,
    colonne: f64,
    a_la_portee: bool,
) -> (Vec<(usize, Rect)>, u64) {
    // Chaque pousseur : sa boîte de départ, et sa boîte neuve — rangés par colonnes (leur étendue
    // en x), pour que chaque voisin ne relise que les pousseurs de ses colonnes, pas tous : un mur
    // de 6 000 cartes poussées était quadratique (🐞 69, fiche 299).
    let mut pousseurs = Pousseurs::new(colonne);
    pousseurs.ajouter(cadre, neuve);
    // **La portée** (🐞 194) : un pousseur passé de `p` à `n` donne à `c` au plus `n.bas + ECART`
    // (`haut_pour` : `n.bas + min(ECART, c.haut − p.bas)`). Par haut croissant, le premier voisin
    // dont le haut atteint la plus basse des boîtes neuves plus `ECART` ne bouge pas, ni aucun
    // après lui : le balayage s'arrête là où la poussée meurt, au lieu de relire tout le niveau.
    // Ce que la garantie confie recouvre `neuve` : son haut est avant la portée.
    let mut portee = neuve.bottom() + ECART;
    let mut pousses = Vec::new();
    for i in ordre {
        let (rang, c) = voisins[i];
        if a_la_portee && c.top >= portee {
            break;
        }
        let mut haut = pousseurs.haut_pour(c);
        if choix(i) == Some(true) {
            // Recouvert : sous le pousseur, l'écart d'origine gardé (au plus `ECART`) — `ECART`
            // pour ce qui le chevauchait en biais, sans écart d'origine.
            let ecart = c.top - cadre.bottom();
            haut = haut.max(neuve.bottom() + if ecart < 0.0 { ECART } else { ecart.min(ECART) });
        }
        // Un nœud qui n'a pas bougé ne pousse rien (sa boîte neuve est la sienne : le plus bas que
        // `haut` atteigne est le haut de `c`) : seuls ceux qui descendent deviennent pousseurs, et
        // la passe reste linéaire pour qui ne pousse que quelques voisins (fiche 278).
        if haut > c.top {
            let descendu = Rect { top: haut, ..c };
            pousses.push((rang, descendu));
            pousseurs.ajouter(c, descendu);
            portee = portee.max(descendu.bottom() + ECART);
        }
    }
    (pousses, pousseurs.lectures.get())
}

/// **La loi de poussée, pour tout pousseur** (🐞 59 : la seule — « Ordonner » y passe, son bloc
/// déroulé depuis son bord haut) : le pousseur passe de `cadre` à `neuve` parmi `voisins` (rang,
/// boîte). De chaque côté où il grandit, le même balayage : en haut et en bas, le pousseur entier
/// (ce qui est en biais suit l'axe vertical) ; à droite et à gauche, réduit à la hauteur qu'il
/// avait et qu'il a encore (fiche 198). Bouger sur un axe garde la séparation sur l'autre ; ce que
/// la garantie confie à un côté ne bouge que de celui-là. Rend le rang de chaque voisin qui bouge
/// et sa boîte neuve.
pub(in crate::store) fn pousser_les_voisins(
    voisins: &[(usize, Rect)],
    cadre: Rect,
    neuve: Rect,
) -> Vec<(usize, Rect)> {
    super::niveau::Niveau::new(voisins.to_vec()).pousser(cadre, neuve)
}

/// **La loi qui range le niveau à chaque poussée**, le balayage arrêté à sa portée ou non : sans
/// elle, il relit tout le niveau — la loi d'avant le 🐞 194, que l'épreuve d'équivalence
/// (`portee_tests.rs`) compare au niveau rangé une fois.
#[cfg(test)]
pub(super) fn pousser_jusqu_a(
    voisins: &[(usize, Rect)],
    cadre: Rect,
    neuve: Rect,
    a_la_portee: bool,
) -> Vec<(usize, Rect)> {
    let (haut, bas) = (cadre.top.max(neuve.top), cadre.bottom().min(neuve.bottom()));
    let bande = Rect::new(neuve.left, haut, neuve.width, (bas - haut).max(0.0));
    let confies: Vec<Option<Cote>> = (voisins.iter())
        .map(|v| cote_du_recouvert(cadre, neuve, v.1))
        .collect();
    let mut pousses: Vec<(usize, Rect)> = Vec::new();
    let mut place: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    for cote in Cote::TOUS {
        let pousseur = cote.vue(if cote.de_travers() { bande } else { neuve });
        if pousseur.bottom() <= cote.vue(cadre).bottom() {
            continue;
        }
        let vus: Vec<(usize, Rect)> = voisins.iter().map(|&(r, c)| (r, cote.vue(c))).collect();
        let choix = |i: usize| confies[i].map(|c| c == cote);
        let (faits, _) = balayer_le_cote(&vus, cote.vue(cadre), pousseur, &choix, a_la_portee);
        for (rang, v) in faits {
            let n = cote.rendue(v);
            match place.get(&rang) {
                Some(&k) if cote.de_travers() => pousses[k].1.left = n.left,
                Some(&k) => pousses[k].1.top = n.top,
                None => {
                    place.insert(rang, pousses.len());
                    pousses.push((rang, n));
                }
            }
        }
    }
    pousses
}
