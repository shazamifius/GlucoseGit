//! **Les réponses d'une question, dessinées** : une rangée par réponse, sous un filet ; le survol,
//! l'évidence d'Entrée (POPUP-1) ; et, pour une réponse qui se situe (RECENTS-1, fiche 174), son
//! nom à gauche et sa précision à droite.

use super::fenetre::Montree;
use super::{cerner, dans, filet, interrupteurs, rails, remplir, PAD};
use super::{Placee, Question, Rangee, Reponse};
use crate::theme::Theme;
use crate::typography::{Face, TextStyle, Typography};
use tiny_skia::{Color, PixmapMut};

/// La largeur d'une liste qui situe ses réponses : celle de la palette de VS Code (600 points),
/// où un nom et son dossier tiennent sur une ligne.
pub(super) const LARGEUR_LISTE: f32 = 600.0;
/// Le corps d'une précision écrite sous le nom, en part de celui du nom.
const PETIT: f32 = 0.82;

/// **Ce qu'une réponse dit de plus**, à droite de son nom, en encre discrète : le dossier d'un
/// document et depuis quand il n'a pas été touché. Introuvable, la rangée entière se dit en rouge.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Precision {
    pub texte: String,
    pub introuvable: bool,
    /// **Ce qu'on cherchait, dans le nom** (fiche 196) : ses tranches, en octets ; elles s'écrivent
    /// en clair sur le reste du nom, plus discret. Vide : le nom s'écrit d'une seule encre.
    pub eclats: Vec<(usize, usize)>,
    /// **Les membranes du résultat**, de la plus lointaine à la plus proche (fiche 270) : un rail
    /// chacune, à gauche du nom.
    pub rails: Vec<super::rails::Rail>,
    /// **Le titre du groupe qui commence à cette réponse** (fiche 688), au-dessus d'elle et de ses membranes.
    pub groupe: Option<String>,
    /// **Sous le nom, et non à sa droite** (fiche 708) : le nom prend toute la largeur, ce qu'on en dit de plus passe dessous.
    pub dessous: bool,
    /// **La vignette et l'étoile d'un document** (RECENTS-3) ; aucune ailleurs que dans leur liste.
    pub tuile: Option<super::tuiles::Tuile>,
}

/// Ce que cette réponse dit de plus, s'il y a lieu.
fn precision_de(precisions: &[(Reponse, Precision)], reponse: Reponse) -> Option<&Precision> {
    (precisions.iter())
        .find(|(r, _)| *r == reponse)
        .map(|(_, p)| p)
}

/// La place de ce qui s'écrit au-dessus d'une réponse : le titre de son groupe, les noms de ses membranes (fiche 270).
fn noms_au_dessus(precision: Option<&Precision>, corps: f32) -> f32 {
    precision.map_or(0.0, |p| {
        rails::hauteur_des_noms(&p.rails, corps) + rails::hauteur_du_groupe(&p.groupe, corps)
    })
}

/// **La hauteur de la réponse de ce rang**, les noms de ses membranes compris.
pub(super) fn hauteur_de(q: &Question, rang: usize, corps: f32, s: f32) -> f32 {
    let precision = precision_de(&q.precisions, q.choix[rang].1);
    noms_au_dessus(precision, corps) + interrupteurs::hauteur(q, q.choix[rang].1) * s
}

/// **Place ces rangées** l'une sous l'autre depuis `haut`. La rangée d'une réponse ne compte pas les
/// noms écrits au-dessus d'elle : les toucher ne répond rien.
pub(super) fn placer(
    q: &Question,
    typo: &Typography,
    montrees: &[Montree],
    (x, mut haut, largeur): (f32, f32, f32),
    (corps, s): (f32, f32),
) -> Vec<(Rangee, String, Reponse)> {
    let interieur = (largeur - 2.0 * PAD * s).max(1.0);
    montrees
        .iter()
        .map(|montree| {
            let (libelle, reponse) = &match montree {
                Montree::Choix(rang) => q.choix[*rang].clone(),
                Montree::Aller(libelle, reponse) => (libelle.clone(), *reponse),
            };
            let precision = precision_de(&q.precisions, *reponse);
            haut += noms_au_dessus(precision, corps);
            let rangee = (x, haut, largeur, interrupteurs::hauteur(q, *reponse) * s);
            haut += rangee.3;
            let avance = |c| typo.advance(c, corps, Face::Regular);
            // Une réponse précisée se coupe au dessin, à la place que sa précision lui laisse.
            let libelle = match precision.is_some() {
                true => libelle.clone(),
                false => crate::renderer::wrap::tronquer(libelle, interieur, avance),
            };
            (rangee, libelle, *reponse)
        })
        .collect()
}

/// **Dessine les réponses.**
pub(super) fn dessiner(
    pixmap: &mut PixmapMut,
    p: &Placee,
    (typo, theme): (&Typography, &Theme),
    pointer: (f32, f32),
    s: f32,
) {
    let x = p.carte.0;
    for (rang, bouton) in p.boutons.iter().enumerate() {
        let (rangee, libelle, reponse) = bouton;
        // Un nom se lit avec la rangée qu'il annonce : le filet passe au-dessus de lui.
        let precision = precision_de(&p.precisions, *reponse);
        let haut = rangee.1 - noms_au_dessus(precision, p.corps.1);
        // À côté du texte, la première touche le bord de la carte, qui a déjà son trait.
        if haut > p.carte.1 {
            filet(pixmap, (rangee.0, haut, rangee.2), theme.border_medium);
        }
        let eteinte = p.eteintes.contains(reponse);
        if dans(*rangee, pointer.0, pointer.1) && !eteinte {
            remplir(pixmap, *rangee, 0.0, theme.bg_hover, None);
        }
        // Ce qu'Entrée donnerait : le filet blanc de la sélection, en retrait des filets.
        if rang == p.focus {
            cerner(pixmap, *rangee, (3.0 * s).round(), theme.selection_frame);
        }
        if interrupteurs::dessiner(pixmap, p, (typo, theme), bouton, s) {
            continue;
        }
        let ecrire = |pixmap: &mut PixmapMut, texte: &str, gauche: f32, (color, face)| {
            let haut = rangee.1 + (rangee.3 - p.corps.1) / 2.0;
            let style = TextStyle {
                size: p.corps.1,
                color,
                face,
            };
            typo.draw_text(pixmap, texte, gauche, haut, style);
        };
        if let Some(precision) = precision {
            if let Some(tuile) = &precision.tuile {
                super::tuiles::dessiner(pixmap, (rangee, tuile), theme, pointer);
            }
            let marge = p.gauche - x;
            let rangee = (rangee, marge);
            rangee_precisee(
                pixmap,
                (typo, theme),
                p.corps.1,
                rangee,
                (libelle, precision),
                &ecrire,
            );
            continue;
        }
        let encre = match (eteinte, rang) {
            (true, _) => theme.text_muted,
            (false, 0) if !matches!(reponse, Reponse::Montrer(_)) => theme.text_primary,
            (false, _) => theme.text_secondary,
        };
        let retenue = p.retenue.filter(|(r, _)| r == reponse).map(|(_, e)| e);
        let (libelle, encre) = match retenue {
            Some(e) => retenue_dessinee(pixmap, (*rangee, libelle), theme, (e, s)),
            None => (libelle.clone(), encre),
        };
        let (lw, _) = typo.measure_text(&libelle, p.corps.1, Face::Regular);
        ecrire(
            pixmap,
            &libelle,
            rangee.0 + (rangee.2 - lw) / 2.0,
            (encre, Face::Regular),
        );
    }
}

/// **La réponse retenue** (fiche 334) : pendant son compte, grise, ce qui reste à côté de son
/// nom, et une barre qui se remplit au pied de sa rangée ; le compte fini, rouge et cernée de rouge.
fn retenue_dessinee(
    pixmap: &mut PixmapMut,
    (rangee, libelle): (Rangee, &str),
    theme: &Theme,
    (ecoule, s): (f32, f32),
) -> (String, Color) {
    if ecoule >= 1.0 {
        cerner(pixmap, rangee, (3.0 * s).round(), theme.alert);
        return (libelle.to_string(), theme.alert);
    }
    let epaisseur = (2.0 * s).max(1.0);
    let barre = (
        rangee.0,
        rangee.1 + rangee.3 - epaisseur,
        rangee.2 * ecoule,
        epaisseur,
    );
    if barre.2 > 0.0 {
        remplir(pixmap, barre, 0.0, theme.text_muted, None);
    }
    let reste = super::retenue::secondes_restantes(ecoule);
    (format!("{libelle} · {reste}"), theme.text_muted)
}

/// L'encre et la graisse d'un morceau de texte.
type Encre = (Color, Face);

/// **Une rangée précisée** : son nom à gauche — ce qu'on cherchait en gras (fiche 196) —, sa
/// précision à droite, plus discrète. Introuvable, la rangée entière se dit en rouge.
fn rangee_precisee(
    pixmap: &mut PixmapMut,
    (typo, theme): (&Typography, &Theme),
    corps: f32,
    (rangee, marge): (&Rangee, f32),
    (libelle, precision): (&str, &Precision),
    ecrire: &dyn Fn(&mut PixmapMut, &str, f32, Encre),
) {
    // Les rails prennent la gauche de la rangée ; le nom commence après eux.
    let colonnes = precision.rails.iter().filter(|r| !r.est_un_titre()).count();
    let decal = rails::pas(corps) * colonnes as f32;
    rails::dessiner(pixmap, &precision.rails, rangee, corps);
    let encre = (typo, theme);
    rails::dessiner_les_noms(pixmap, encre, &precision.rails, (rangee, marge), corps);
    if let Some(titre) = &precision.groupe {
        let haut = rangee.1 - noms_au_dessus(Some(precision), corps);
        rails::dessiner_le_groupe(pixmap, encre, titre, (rangee, marge, haut), corps);
    }
    let decalee = (rangee.0 + decal, rangee.1, rangee.2 - decal, rangee.3);
    let decalee = super::tuiles::reserver(decalee, precision.tuile.as_ref(), marge);
    let rangee = &decalee;
    let interieur = rangee.2 - 2.0 * marge;
    let avance = |c| typo.advance(c, corps, Face::Regular);
    let (libelle, eclats) = rapprochee(libelle, &precision.eclats, interieur, avance);
    let largeur = |t: &str, face| typo.measure_text(t, corps, face).0;
    // Ce que le gras ajoute au nom : la précision lui laisse cette place en plus.
    let surplus = (eclats.iter())
        .map(|&(a, b)| largeur(&libelle[a..b], Face::Bold) - largeur(&libelle[a..b], Face::Regular))
        .sum();
    if precision.dessous {
        let dessous = (rangee, marge, interieur);
        return sur_deux_lignes(
            pixmap,
            (typo, theme),
            corps,
            dessous,
            (&libelle, &eclats, precision),
        );
    }
    let place = precisee(
        typo,
        corps,
        (rangee, marge, surplus),
        (&libelle, &precision.texte),
    );
    let (nom, encre) = match precision.introuvable {
        true => (theme.alert, theme.alert),
        false => (theme.text_primary, theme.text_muted),
    };
    let mut gauche = rangee.0 + marge;
    for (morceau, eclat) in morceaux(&place.nom, &eclats) {
        let face = if eclat { Face::Bold } else { Face::Regular };
        ecrire(pixmap, morceau, gauche, (nom, face));
        gauche += largeur(morceau, face);
    }
    let gauche = place.gauche_de_la_precision;
    ecrire(pixmap, &place.precision, gauche, (encre, Face::Regular));
}

/// Le nom sur toute la largeur, ce qu'on cherchait en gras ; dessous, plus petite et plus pâle, sa précision.
fn sur_deux_lignes(
    pixmap: &mut PixmapMut,
    (typo, theme): (&Typography, &Theme),
    corps: f32,
    (rangee, marge, interieur): (&Rangee, f32, f32),
    (nom, eclats, precision): (&str, &[(usize, usize)], &Precision),
) {
    let ecrire = |pixmap: &mut PixmapMut, texte: &str, (x, y), size: f32, (color, face)| {
        typo.draw_text(pixmap, texte, x, y, TextStyle { size, color, face });
        typo.measure_text(texte, size, face).0
    };
    let milieu = rangee.1 + rangee.3 / 2.0;
    let petit = corps * PETIT;
    let avance = |c| typo.advance(c, corps, Face::Bold);
    let nom = crate::renderer::wrap::tronquer(nom, interieur, avance);
    let mut x = rangee.0 + marge;
    for (morceau, eclat) in morceaux(&nom, eclats) {
        let encre = match eclat {
            true => (theme.text_accent, Face::Bold),
            false => (theme.text_primary, Face::Regular),
        };
        x += ecrire(pixmap, morceau, (x, milieu - corps * 1.2), corps, encre);
    }
    let avance = |c| typo.advance(c, petit, Face::Regular);
    let dit = crate::renderer::wrap::tronquer(&precision.texte, interieur, avance);
    let ici = (rangee.0 + marge, milieu + corps * 0.25);
    ecrire(pixmap, &dit, ici, petit, (theme.text_muted, Face::Regular));
}

/// **Le mot trouvé se lit** : une phrase dont le premier éclat tomberait au-delà du premier tiers de
/// la rangée perd son début, à une frontière de mot, et commence par « … » — le contexte d'avant
/// garde un tiers de la place, la suite le reste. Les éclats suivent le texte coupé.
pub(super) fn rapprochee(
    nom: &str,
    eclats: &[(usize, usize)],
    interieur: f32,
    avance: impl Fn(char) -> f32,
) -> (String, Vec<(usize, usize)>) {
    use crate::typography::signes::signes;
    let Some(&(debut, _)) = eclats.first() else {
        return (nom.to_string(), Vec::new());
    };
    let contexte = interieur / 3.0;
    if signes(&nom[..debut]).map(|(_, c)| avance(c)).sum::<f32>() <= contexte {
        return (nom.to_string(), eclats.to_vec());
    }
    let (mut depart, mut cumul) = (debut, 0.0);
    let avant: Vec<(usize, char)> = signes(&nom[..debut]).collect();
    for (i, c) in avant.into_iter().rev() {
        cumul += avance(c);
        if cumul > contexte {
            break;
        }
        if c == ' ' {
            depart = i + 1;
        }
    }
    let coupee = format!("…{}", &nom[depart..]);
    let decale = |o: usize| o - depart + '…'.len_utf8();
    let eclats = (eclats.iter())
        .filter(|e| e.0 >= depart)
        .map(|&(a, b)| (decale(a), decale(b)))
        .collect();
    (coupee, eclats)
}

/// **Le nom en morceaux** : chacun, et s'il est un éclat. Ce que la coupe a ôté de la fin n'en a
/// plus ; « … » n'en est jamais un.
pub(super) fn morceaux<'a>(nom: &'a str, eclats: &[(usize, usize)]) -> Vec<(&'a str, bool)> {
    let garde = nom.strip_suffix('…').map_or(nom.len(), str::len);
    let mut out = Vec::new();
    let mut lu = 0;
    for &(a, b) in eclats {
        let (a, b) = (a.max(lu).min(garde), b.min(garde));
        if a >= b || !nom.is_char_boundary(a) || !nom.is_char_boundary(b) {
            continue;
        }
        out.push((&nom[lu..a], false));
        out.push((&nom[a..b], true));
        lu = b;
    }
    out.push((&nom[lu..], false));
    out.retain(|(m, _)| !m.is_empty());
    out
}

/// Une rangée précisée, placée : son nom et sa précision, coupés à ce qui tient.
struct Precisee {
    nom: String,
    precision: String,
    gauche_de_la_precision: f32,
}

/// **Le partage d'une rangée entre le nom et sa précision** : chacun en entier s'ils tiennent ;
/// sinon le nom garde au moins la moitié de la place, et la précision se coupe la première. Le
/// `surplus` est ce que le gras de ses éclats ajoute au nom, mesuré en romain.
fn precisee(
    typo: &Typography,
    corps: f32,
    (rangee, marge, surplus): (&Rangee, f32, f32),
    (nom, precision): (&str, &str),
) -> Precisee {
    let interieur = (rangee.2 - 2.0 * marge).max(1.0);
    let largeur = |t: &str| typo.measure_text(t, corps, Face::Regular).0;
    let avance = |c| typo.advance(c, corps, Face::Regular);
    let entre = marge;
    let pour_le_nom = (largeur(nom))
        .min((interieur - surplus - entre - largeur(precision)).max(interieur / 2.0 - surplus));
    let nom = crate::renderer::wrap::tronquer(nom, pour_le_nom, avance);
    let reste = (interieur - largeur(&nom) - surplus - entre).max(0.0);
    let precision = crate::renderer::wrap::tronquer(precision, reste, avance);
    let gauche_de_la_precision = rangee.0 + rangee.2 - marge - largeur(&precision);
    Precisee {
        nom,
        precision,
        gauche_de_la_precision,
    }
}
