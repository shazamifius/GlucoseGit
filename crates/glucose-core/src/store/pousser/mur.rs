//! **Le mur** (🐞 78) : la poignée qu'on tire bute sur une photo verrouillée, et rien de ce qu'elle
//! pousse ne finit dessous. Hors de l'écriture, qui ne refuse pas une lettre.

use super::{a_l_origine, pousser_en_ecrivant_range, retenir_les_poussees, Boite, Rangement};
use crate::geometry::Rect;
use crate::store::zones::ECART;
use crate::store::Store;

/// Deux boîtes se recouvrent-elles d'une surface (se toucher par un bord ne compte pas) ?
pub(super) fn se_recouvrent(a: Rect, b: Rect) -> bool {
    a.left < b.right() && b.left < a.right() && a.top < b.bottom() && b.top < a.bottom()
}

/// La boîte de départ du nœud `id` et les murs du tableau (leur rang, leur boîte) — `None` s'il n'y
/// a pas de mur, ou pas de nœud : rien à payer sans photo verrouillée.
fn les_murs<B: Boite>(depart: &[B], id: &str) -> Option<(Rect, Vec<(usize, Rect)>)> {
    let murs: Vec<(usize, Rect)> = (depart.iter().enumerate())
        // Une photo verrouillée de son propre contenu n'arrête pas une membrane qui grandit vers elle.
        .filter(|(_, a)| a.mur() && a.id() != id && a.membrane_id() != Some(id))
        .filter_map(|(rang, a)| Some((rang, a.rect()?)))
        .collect();
    let cadre = (depart.iter().find(|a| a.id() == id)).and_then(Boite::rect)?;
    (!murs.is_empty()).then_some((cadre, murs))
}

/// **Tous les murs** du nœud `id` : les photos verrouillées ([`les_murs`]) et les quatre murs du
/// monde (`murs_du_monde`), rangés après le tableau — la boîte de départ du nœud et ces murs ;
/// `None` s'il n'existe pas. Ce que la frappe et la poignée évitent, la même liste (🐞 182).
fn murs_et_monde<B: Boite>(depart: &[B], id: &str) -> Option<(Rect, Vec<(usize, Rect)>)> {
    let cadre = (depart.iter().find(|a| a.id() == id)).and_then(Boite::rect)?;
    let mut murs = les_murs(depart, id).map_or_else(Vec::new, |m| m.1);
    let apres = depart.len();
    murs.extend(
        (crate::monde::murs_du_monde().into_iter().enumerate()).map(|(k, m)| (apres + k, m)),
    );
    Some((cadre, murs))
}

/// **Les murs que la boîte `r` du nœud `id` recouvrirait**, elle ou ce qu'elle pousse
/// ([`super::pousser_en_ecrivant`]) : leurs rangs dans `depart`. Une seule loi : contre un mur, on s'arrête
/// à l'écart habituel entre deux nœuds poussés — le mur compte `ECART` de plus de chaque côté pour
/// ce qui arrive ; ce qui le recouvrait déjà (le vrai mur) n'est pas gelé.
fn murs_sous<B: Boite>(
    rangement: &Rangement<'_, B>,
    id: &str,
    (cadre, murs): (Rect, &[(usize, Rect)]),
    r: Rect,
) -> Vec<usize> {
    murs_sous_poussee(
        (cadre, murs),
        r,
        rangement.depart,
        &pousser_en_ecrivant_range(rangement, id, r),
    )
}

/// **Le mur tel que le voit ce qui arrive** : élargi de l'écart habituel (`ECART`) — ou de celui qu'il
/// en gardait déjà, s'il était plus près (🐞 182, fiche 424) : on ne s'en approche pas davantage,
/// mais on peut grandir ailleurs, ou s'en écarter.
fn elargi(m: &Rect, avant: Option<Rect>) -> Rect {
    let garde = avant.map_or(ECART, |a| {
        let ecart = (m.left - a.right())
            .max(a.left - m.right())
            .max(m.top - a.bottom())
            .max(a.top - m.bottom());
        ecart.clamp(0.0, ECART)
    });
    Rect {
        left: m.left - garde,
        top: m.top - garde,
        width: m.width + 2.0 * garde,
        height: m.height + 2.0 * garde,
    }
}

/// [`murs_sous`], la poussée de `r` déjà calculée (`faits`).
fn murs_sous_poussee<B: Boite>(
    (cadre, murs): (Rect, &[(usize, Rect)]),
    r: Rect,
    depart: &[B],
    faits: &[(usize, Rect)],
) -> Vec<usize> {
    let mut sous: Vec<usize> = Vec::new();
    let mut voir = |avant: Option<Rect>, apres: Rect| {
        for (rang, m) in murs {
            let neuf = se_recouvrent(apres, elargi(m, avant))
                && !avant.is_some_and(|a| se_recouvrent(a, *m));
            if neuf && !sous.contains(rang) {
                sous.push(*rang);
            }
        }
    };
    voir(Some(cadre), r);
    for &(rang, n) in faits {
        voir(depart[rang].rect(), n);
    }
    sous
}

/// **Les murs qui arrêtent `neuve`** (l'avertissement) : les photos
/// verrouillées que la boîte `neuve` du nœud `id`, ou ce qu'elle pousse, recouvrirait — leurs
/// identifiants ; vide si rien ne l'arrête.
pub fn murs_qui_arretent<B: Boite>(depart: &[B], id: &str, neuve: Rect) -> Vec<String> {
    let Some((cadre, murs)) = les_murs(depart, id) else {
        return Vec::new();
    };
    (murs_sous(&Rangement::new(depart), id, (cadre, &murs), neuve).into_iter())
        .map(|rang| depart[rang].id().to_string())
        .collect()
}

/// **La poignée bute sur le mur** (🐞 78, la règle) : une photo verrouillée ne bouge
/// jamais, et **une chaîne de poussée qui l'atteint s'arrête** — rien ne finit sous un mur ; **le bord
/// du monde est un mur comme un autre** (🐞 182 : la même loi). Rend la
/// plus grande boîte, de `cadre` (la boîte de départ du nœud `id`) vers `neuve`, dont la poussée
/// ([`super::pousser_en_ecrivant`]) ne met aucun nœud — le nôtre, un voisin poussé, une membrane qui
/// grandit — sur un mur où il n'était pas. `neuve` elle-même si rien ne touche un mur. La poussée
/// croît avec la boîte : une dichotomie sur la part du chemin suffit, et elle ne se lance que si la
/// boîte voulue touche un mur. L'écriture ne passe pas par ici : une lettre ne se refuse pas, le
/// texte qui grandit s'écarte du mur ([`s_ecarter_du_mur`]).
pub fn jusqu_au_mur<B: Boite>(depart: &[B], id: &str, neuve: Rect) -> Rect {
    let Some((cadre, murs)) = murs_et_monde(depart, id) else {
        return neuve;
    };
    let rangement = Rangement::new(depart);
    let bute = |r: Rect| !murs_sous(&rangement, id, (cadre, &murs), r).is_empty();
    if !bute(neuve) {
        return neuve;
    }
    jusqu_ou(cadre, neuve, bute)
}

/// **La plus grande boîte, de `de` vers `vers`, qui ne bute pas** : une dichotomie sur la part du
/// chemin (la poussée croît avec la boîte). `de` ne bute pas, `vers` bute.
fn jusqu_ou(de: Rect, vers: Rect, bute: impl Fn(Rect) -> bool) -> Rect {
    let entre = |t: f64| Rect {
        left: de.left + (vers.left - de.left) * t,
        top: de.top + (vers.top - de.top) * t,
        width: de.width + (vers.width - de.width) * t,
        height: de.height + (vers.height - de.height) * t,
    };
    let (mut libre, mut mur) = (0.0_f64, 1.0_f64);
    for _ in 0..24 {
        let milieu = (libre + mur) / 2.0;
        if bute(entre(milieu)) {
            mur = milieu;
        } else {
            libre = milieu;
        }
    }
    entre(libre)
}

/// **Le texte qui grandit s'écarte du mur** (🐞 182, le choix, fiche
/// 424) : la boîte `voulue` du texte `id` — sa place d'origine, la taille que demande son contenu —
/// devient celle qui ne met rien de neuf sous un mur, ni le texte ni ce qu'il pousse. Les murs sont
/// les photos verrouillées et le bord du monde. Contre un mur à droite, sa largeur s'arrête et il
/// passe à la ligne (`hauteur_a` : la hauteur que son contenu demande à une largeur, que mesure
/// l'application) ; contre un mur en bas, il monte d'autant que le mur lui prend, et pousse vers le
/// haut ce qui est au-dessus (fiche 397). Serré en hauteur, il s'élargit du côté libre, la droite
/// d'abord ([`s_elargir`], 🐞 192 B, fiche 435). Aucune lettre n'est refusée : pris de partout, il
/// prend toute la place entre ses murs ([`toute_la_place`]), et ce qui dépasse défile (🐞 192 A,
/// fiche 438 ; le dessin lit [`hauteur_montree`]). Rend la boîte et
/// la poussée qu'elle fait — un seul calcul de poussée quand rien ne bute, le cas de chaque frappe.
pub(super) fn s_ecarter_du_mur<B: Boite>(
    depart: &[B],
    id: &str,
    voulue: Rect,
    hauteur_a: &dyn Fn(f64) -> f64,
) -> (Rect, Vec<(usize, Rect)>) {
    let rangement = Rangement::new(depart);
    let faits = pousser_en_ecrivant_range(&rangement, id, voulue);
    let Some((cadre, murs)) = murs_et_monde(depart, id) else {
        return (voulue, faits);
    };
    if murs_sous_poussee((cadre, &murs), voulue, depart, &faits).is_empty() {
        return (voulue, faits);
    }
    let bute = |r: Rect| !murs_sous(&rangement, id, (cadre, &murs), r).is_empty();
    // À droite : la largeur s'arrête au mur, le texte passe à la ligne.
    let large = Rect {
        height: cadre.height,
        ..voulue
    };
    let largeur = if bute(large) {
        jusqu_ou(cadre, large, bute).width
    } else {
        voulue.width
    };
    let haute = Rect {
        width: largeur,
        height: if largeur < voulue.width {
            hauteur_a(largeur).max(voulue.height)
        } else {
            voulue.height
        },
        ..voulue
    };
    // La rangée qu'il occupait, à sa largeur permise : libre, d'où il peut s'élargir.
    let rangee = Rect {
        width: largeur,
        ..large
    };
    let boite = (placer(haute, cadre, &bute))
        .or_else(|| s_elargir(rangee, Cote::Droite, (cadre, &bute), hauteur_a))
        .or_else(|| s_elargir(rangee, Cote::Gauche, (cadre, &bute), hauteur_a))
        .unwrap_or_else(|| toute_la_place(rangee, haute, &bute));
    (boite, pousser_en_ecrivant_range(&rangement, id, boite))
}

/// **Pris de partout, il prend toute la place entre ses murs** (🐞 192 A, fiche 438) : depuis sa
/// rangée, il descend jusqu'au mur du bas, puis monte jusqu'à celui du haut, sans recouvrir ni l'un
/// ni l'autre ; ce que son contenu demande de plus défile dans sa boîte ([`hauteur_montree`]).
fn toute_la_place(rangee: Rect, haute: Rect, bute: &impl Fn(Rect) -> bool) -> Rect {
    let de = Rect {
        height: rangee.height.min(haute.height),
        ..rangee
    };
    let descendue = jusqu_ou(
        de,
        Rect {
            width: de.width,
            ..haute
        },
        bute,
    );
    let montee = Rect {
        top: descendue.bottom() - haute.height,
        height: haute.height,
        ..descendue
    };
    if bute(montee) {
        jusqu_ou(descendue, montee, bute)
    } else {
        montee
    }
}

/// **La plus grande hauteur qu'un texte peut montrer** (🐞 192 A, la mesure (d)
/// à 18 h 55, fiche 438) : jusqu'au premier mur sous sa boîte `boite` (une photo verrouillée de
/// `murs`, [`murs_du_tableau`], ou le bord du monde), à l'écart qu'elle en gardait — jamais moins
/// que sa boîte : un mur plus près que l'écart ne la rogne pas. **Le mur se cherche depuis le haut
/// du texte** (🐞 202, fiche 441) : tout mur qui commence plus bas l'arrête, même si sa boîte le
/// chevauche déjà ; sans cela, une boîte qui a passé le haut d'un mur (par une autre porte) le
/// traversait. Une étiquette posée sur une photo commence dans la photo : celle-ci ne l'arrête pas.
/// Pure géométrie, sans poussée ni police : le dessin la demande à chaque image.
///
/// **Ni au-delà d'une page** ([`plafond_de_page`]) : un fichier de mille lignes ne s'étire pas sur mille lignes.
pub fn plafond_au_mur(boite: Rect, murs: &[Rect]) -> f64 {
    let bas = (murs.iter().copied())
        .chain(crate::monde::murs_du_monde())
        .filter(|m| m.left < boite.right() && boite.left < m.right() && m.top > boite.top)
        .map(|m| m.top - ECART)
        .fold(f64::INFINITY, f64::min);
    (bas - boite.top)
        .max(boite.height)
        .min(plafond_de_page(boite))
}

/// La largeur d'un texte qui se lit bien : celle d'un fichier déposé, et la plus petite largeur d'une page.
pub const LARGEUR_DE_LECTURE: f64 = 520.0;

/// **La hauteur d'une page de cette largeur** : une feuille debout, √2 fois sa largeur (celle du papier A4). La feuille, et
/// non l'écran : un même document se regarde d'un téléphone et d'un grand écran, et son texte doit y avoir une seule
/// hauteur. Un texte étroit a la page d'un texte lisible : une liste de vingt mots courts n'est pas un long texte.
pub fn hauteur_de_page(largeur: f64) -> f64 {
    largeur.max(LARGEUR_DE_LECTURE) * std::f64::consts::SQRT_2
}

/// **Jusqu'où un texte s'étire de lui-même** : une page, ou sa boîte si une main l'a voulue plus haute. Au-delà, il défile.
pub fn plafond_de_page(boite: Rect) -> f64 {
    boite.height.max(hauteur_de_page(boite.width))
}

/// **La hauteur qu'un texte montre** (🐞 192 A, fiche 438) : sa boîte `boite`, son contenu mis en
/// page sur cette machine (`besoin`). Un contenu qui tient n'y change rien ; sinon la carte s'étire
/// comme toujours (TEXT-FIT-1), mais pas au-delà de [`plafond_au_mur`] : ce qui dépasse défile.
/// Sans mur, et sous une page, rien ne change. 10 000 textes contre 25 murs : la mesure est dans la fiche 438.
pub fn hauteur_montree(boite: Rect, besoin: f64, murs: &[Rect]) -> f64 {
    if besoin <= boite.height {
        return boite.height;
    }
    besoin.min(plafond_au_mur(boite, murs))
}

/// **Les murs d'un tableau** : la boîte de chaque photo verrouillée (🐞 78).
pub fn murs_du_tableau(b: &crate::types::Board) -> Vec<Rect> {
    (b.images.iter())
        .filter(|i| i.locked)
        .map(|i| i.rect())
        .collect()
}

/// **La boîte `b` là où elle ne bute pas** : telle quelle, ou montée d'autant que le mur du bas lui
/// prend (fiche 424) ; `None` si elle bute encore — serrée entre deux murs.
fn placer(b: Rect, cadre: Rect, bute: &impl Fn(Rect) -> bool) -> Option<Rect> {
    if !bute(b) {
        return Some(b);
    }
    let de = Rect {
        height: cadre.height.min(b.height),
        ..b
    };
    let atteinte = jusqu_ou(de, b, bute);
    let montee = Rect {
        top: b.top - (b.bottom() - atteinte.bottom()),
        ..b
    };
    (!bute(montee)).then_some(montee)
}

/// Le côté vers lequel un texte serré s'élargit ; l'autre bord ne bouge pas.
#[derive(Clone, Copy)]
enum Cote {
    Droite,
    Gauche,
}

/// **Serré en hauteur, il s'élargit du côté libre** (🐞 192 B, le choix,
/// fiche 435) : plus large, son contenu demande moins de hauteur (`hauteur_a` décroît). Rend la
/// plus petite largeur, depuis `rangee` (sa rangée libre) vers `cote`, où il se place ([`placer`]) ;
/// `None` si aucune ne tient avant le mur de ce côté — le bord du monde au plus loin. La largeur
/// voulue n'est pas connue d'avance (les murs et ce qu'il pousse la décident) : on la double jusqu'à
/// ce qu'il tienne — ou qu'il ne gagne plus rien en hauteur —, puis on resserre à l'unité près — un texte un peu plus large qu'il ne faut
/// n'est pas une faute, une lettre de trop à chaque frappe le serait.
fn s_elargir(
    rangee: Rect,
    cote: Cote,
    (cadre, bute): (Rect, &impl Fn(Rect) -> bool),
    hauteur_a: &dyn Fn(f64) -> f64,
) -> Option<Rect> {
    let a = |w: f64| match cote {
        Cote::Droite => Rect { width: w, ..rangee },
        Cote::Gauche => Rect {
            left: rangee.right() - w,
            width: w,
            ..rangee
        },
    };
    let au_bout = match cote {
        Cote::Droite => crate::monde::MONDE - rangee.left,
        Cote::Gauche => rangee.right() + crate::monde::MONDE,
    };
    let plus_large = jusqu_ou(rangee, a(au_bout), bute).width;
    // Plus large qu'ici, il ne serait pas moins haut : des lignes tapées à la main ne se replient
    // pas, et l'élargir ne lui gagne rien (le défilement, 🐞 192 A, prendra la suite).
    let plus_bas = hauteur_a(plus_large);
    let place = |w: f64| {
        let b = a(w);
        placer(
            Rect {
                height: hauteur_a(w),
                ..b
            },
            cadre,
            bute,
        )
    };
    let (mut serre, mut pas) = (rangee.width, rangee.width.max(1.0));
    let mut tient = loop {
        let w = (serre + pas).min(plus_large);
        if w <= serre {
            return None;
        }
        if place(w).is_some() {
            break w;
        }
        if hauteur_a(w) <= plus_bas {
            return None;
        }
        (serre, pas) = (w, 2.0 * pas);
    };
    while tient - serre > 1.0 {
        let milieu = (serre + tient) / 2.0;
        if place(milieu).is_some() {
            tient = milieu;
        } else {
            serre = milieu;
        }
    }
    place(tient)
}

impl Store {
    /// **Le texte `id` grandit en écrivant, et s'écarte du mur** ([`s_ecarter_du_mur`]) : `voulue`
    /// est sa place d'origine (dans `origines`, que l'appelant y a mise) et la taille que demande son
    /// contenu. Écrit la boîte où il va, puis ce qu'il pousse (POUSSER-145), dans le geste ouvert ;
    /// rend cette boîte.
    pub fn grandir_en_ecrivant(
        &mut self,
        board_id: &str,
        origines: &mut Vec<(String, Rect)>,
        id: &str,
        voulue: Rect,
        hauteur_a: &dyn Fn(f64) -> f64,
    ) -> Rect {
        let Some(b) = self.project.boards.iter().find(|b| b.id == board_id) else {
            return voulue;
        };
        let depart = a_l_origine(b, origines);
        let (boite, faits) = s_ecarter_du_mur(&depart, id, voulue, hauteur_a);
        let touches = retenir_les_poussees(&depart, &faits, origines, id);
        self.set_annotation_rect(board_id, id, boite);
        self.ecrire_les_poussees(board_id, touches);
        boite
    }

    /// **La boîte que la poignée peut atteindre sans mettre rien sous un mur** ([`jusqu_au_mur`]) :
    /// `origines` est celui du geste (la boîte d'origine de ce qu'il a poussé), `neuve` ce que la
    /// main demande — les photos verrouillées et le bord du monde. `neuve` telle quelle si rien ne
    /// bute, ou si le nœud n'existe pas.
    pub fn borner_au_mur(
        &self,
        board_id: &str,
        origines: &[(String, Rect)],
        id: &str,
        neuve: Rect,
    ) -> Rect {
        let Some(b) = self.project.boards.iter().find(|b| b.id == board_id) else {
            return neuve;
        };
        jusqu_au_mur(&a_l_origine(b, origines), id, neuve)
    }

    /// **Les murs qui arrêtent la membrane `membrane`** (l'avertissement ; étirée ou
    /// classique, fiche 315) : les photos verrouillées que sa boîte voulue, ou ce qu'elle pousserait,
    /// recouvrirait. Vide si elle contient son contenu, ou si rien ne l'arrête.
    pub fn murs_d_une_membrane(&self, board_id: &str, membrane: &str) -> Vec<String> {
        let Some(voulue) = self.boite_qui_contient(board_id, membrane) else {
            return Vec::new();
        };
        let Some(b) = (self.project.boards.iter().find(|b| b.id == board_id))
            .filter(|b| b.images.iter().any(|i| i.locked))
        else {
            return Vec::new();
        };
        murs_qui_arretent(&a_l_origine(b, &[]), membrane, voulue)
    }
}
