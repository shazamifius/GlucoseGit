//! **Les rails d'une recherche** (fiche 270) : à gauche de chaque résultat, une colonne par membrane
//! qui le contient, de la plus lointaine à la plus proche, dans la couleur de la membrane. Le trait
//! monte tant que la membrane continue ; il commence par un point, et s'arrête au milieu de la
//! rangée où elle finit — un blanc sépare deux membranes de même couleur.
//!
//! **Son nom, une fois** : à côté de son point, en petit, sur une ligne à lui au-dessus de la rangée
//! où elle commence. Cette ligne n'est pas une réponse : elle tient au rail, et ne se choisit pas.

use super::{Rangee, BOUTON, CORPS, INTERLIGNE};
use crate::theme::Theme;
use crate::typography::{Face, TextStyle, Typography};
use tiny_skia::{Color, PixmapMut, Rect};

/// Le corps d'un nom, en part de celui des phrases : il les annonce, il ne passe pas devant.
const PETIT: f32 = 0.8;

/// Une membrane, vue depuis une rangée.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rail {
    pub couleur: (u8, u8, u8),
    /// La membrane commence à cette rangée : un point, et le trait part de lui — sur la ligne de son
    /// nom, ou au milieu de la rangée si elle n'en a pas.
    pub commence: bool,
    /// Elle finit à cette rangée (le trait s'arrête au milieu).
    pub finit: bool,
    /// Une colonne laissée vide, pour que les phrases de la page s'alignent.
    pub vide: bool,
    /// **Son nom**, écrit au-dessus de cette rangée ; rien quand la membrane continue, ou quand la
    /// rangée est la membrane elle-même.
    pub nom: Option<String>,
}

impl Rail {
    /// Une colonne laissée vide.
    pub fn vide() -> Self {
        Rail {
            couleur: (0, 0, 0),
            commence: false,
            finit: false,
            vide: true,
            nom: None,
        }
    }

    /// **Son nom seul**, sans trait : le petit titre des rangées qui suivent.
    pub fn titre(nom: String) -> Self {
        Rail {
            nom: Some(nom),
            ..Self::vide()
        }
    }

    pub(super) fn est_un_titre(&self) -> bool {
        self.vide && self.nom.is_some()
    }
}

/// La largeur d'une colonne de rails : un peu plus que le corps du texte.
pub(super) fn pas(corps: f32) -> f32 {
    (corps * 0.9).round()
}

/// **La place que prennent les noms** au-dessus d'une rangée : une ligne de texte chacun.
pub(super) fn hauteur_des_noms(rails: &[Rail], corps: f32) -> f32 {
    let noms = rails.iter().filter(|r| r.nom.is_some()).count();
    noms as f32 * corps * INTERLIGNE
}

/// La place du titre d'un groupe : une ligne de texte.
pub(super) fn hauteur_du_groupe(groupe: &Option<String>, corps: f32) -> f32 {
    groupe.as_ref().map_or(0.0, |_| corps * INTERLIGNE)
}

/// **Combien de rangées tiennent dans la hauteur de `sans_nom` rangées**, quand chacune porte tant de
/// noms au-dessus d'elle — une au moins.
pub fn rangees_qui_tiennent(noms: impl Iterator<Item = usize>, sans_nom: usize) -> usize {
    let place = sans_nom as f32 * BOUTON;
    let mut prise = 0.0;
    noms.take_while(|n| {
        prise += BOUTON + *n as f32 * CORPS * INTERLIGNE;
        prise <= place
    })
    .count()
    .max(1)
}

/// **Combien de places prend une rangée** qui porte tant de noms au-dessus d'elle.
pub fn places_de(noms: usize) -> usize {
    (1.0 + noms as f32 * CORPS * INTERLIGNE / BOUTON).ceil() as usize
}

/// La `k`-ième colonne : son trait de `haut` à `bas`, et son point s'il en a un à cette hauteur.
fn colonne(
    pixmap: &mut PixmapMut,
    (x, k, corps): (f32, usize, f32),
    (rouge, vert, bleu): (u8, u8, u8),
    (haut, bas): (f32, f32),
    point: Option<f32>,
) {
    let couleur = Color::from_rgba8(rouge, vert, bleu, 255);
    let epais = (corps / 6.0).round().max(2.0);
    let centre = x + pas(corps) * (k as f32 + 0.5);
    let mut poser = |a: f32, b: f32, c: f32, d: f32| {
        if let Some(rect) = Rect::from_xywh(a, b, c, d) {
            crate::renderer::scale::fill_crisp(pixmap, rect, couleur);
        }
    };
    poser(centre - epais / 2.0, haut, epais, (bas - haut).max(0.0));
    if let Some(milieu) = point {
        let d = epais * 2.5;
        poser(centre - d / 2.0, milieu - d / 2.0, d, d);
    }
}

/// **Dessine les rails d'une rangée**, à partir de son bord gauche.
pub(super) fn dessiner(pixmap: &mut PixmapMut, rails: &[Rail], rangee: &Rangee, corps: f32) {
    let (x, y, _, h) = *rangee;
    let milieu = y + h / 2.0;
    for (k, r) in rails.iter().enumerate() {
        if r.vide {
            continue;
        }
        // Nommée, elle a commencé plus haut, à côté de son nom.
        let ici = r.commence && r.nom.is_none();
        let haut = if ici { milieu } else { y };
        let bas = if r.finit { milieu } else { y + h };
        let point = ici.then_some(milieu);
        colonne(pixmap, (x, k, corps), r.couleur, (haut, bas), point);
    }
}

/// **Dessine les noms au-dessus d'une rangée**, l'un sous l'autre, de la membrane la plus lointaine à
/// la plus proche : le point de la membrane, son nom coupé à la place qui reste, et le trait de
/// celles qui la contiennent.
pub(super) fn dessiner_les_noms(
    pixmap: &mut PixmapMut,
    (typo, theme): (&Typography, &Theme),
    rails: &[Rail],
    (rangee, marge): (&Rangee, f32),
    corps: f32,
) {
    let (x, y, largeur, _) = *rangee;
    let (h, petit) = (corps * INTERLIGNE, corps * PETIT);
    let mut haut = y - hauteur_des_noms(rails, corps);
    for (k, r) in rails.iter().enumerate() {
        let Some(nom) = &r.nom else { continue };
        let (milieu, bas) = (haut + h / 2.0, haut + h);
        for (j, autour) in rails[..k].iter().enumerate() {
            colonne(pixmap, (x, j, corps), autour.couleur, (haut, bas), None);
        }
        let gauche = if r.est_un_titre() {
            x + marge
        } else {
            let point = Some(milieu);
            colonne(pixmap, (x, k, corps), r.couleur, (milieu, bas), point);
            x + pas(corps) * (k as f32 + 1.5)
        };
        let place = (x + largeur - marge - gauche).max(0.0);
        let avance = |c| typo.advance(c, petit, Face::Bold);
        let dit = crate::renderer::wrap::tronquer(nom, place, avance);
        let style = TextStyle {
            size: petit,
            color: theme.text_secondary,
            face: Face::Bold,
        };
        typo.draw_text(pixmap, &dit, gauche, haut + (h - petit) / 2.0, style);
        haut = bas;
    }
}

/// **Dessine le titre d'un groupe** (fiche 688), à partir de `haut` : il commence où commencent les phrases sans membrane, et aucun
/// trait n'en part — ce n'est pas une membrane.
pub(super) fn dessiner_le_groupe(
    pixmap: &mut PixmapMut,
    (typo, theme): (&Typography, &Theme),
    titre: &str,
    (rangee, marge, haut): (&Rangee, f32, f32),
    corps: f32,
) {
    let (h, petit) = (corps * INTERLIGNE, corps * PETIT);
    let avance = |c| typo.advance(c, petit, Face::Bold);
    let dit = crate::renderer::wrap::tronquer(titre, rangee.2 - 2.0 * marge, avance);
    let style = TextStyle {
        size: petit,
        color: theme.text_muted,
        face: Face::Bold,
    };
    let gauche = rangee.0 + marge;
    typo.draw_text(pixmap, &dit, gauche, haut + (h - petit) / 2.0, style);
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiny_skia::Pixmap;

    fn plein(p: &Pixmap, x: u32, y: u32) -> bool {
        p.pixel(x, y).is_some_and(|c| c.alpha() > 0)
    }

    /// **RAILS-1** : le trait traverse la rangée tant que la membrane continue ; il commence au milieu
    /// (avec son point) et s'arrête au milieu ; chaque profondeur a sa colonne.
    #[test]
    fn rails_1_le_trait_commence_et_finit_au_milieu() {
        let corps = 20.0;
        let pas = pas(corps);
        let rangee: Rangee = (0.0, 40.0, 300.0, 40.0);
        let rail = |commence, finit| Rail {
            couleur: (200, 160, 0),
            commence,
            finit,
            vide: false,
            nom: None,
        };
        let col = |k: u32| (pas * (k as f32 + 0.5)) as u32;
        let mut p = Pixmap::new(300, 120).unwrap();
        dessiner(
            &mut p.as_mut(),
            &[
                rail(false, false),
                rail(true, true),
                Rail {
                    vide: true,
                    ..rail(false, false)
                },
            ],
            &rangee,
            corps,
        );
        // Colonne 0 : continue, haut et bas de la rangée pleins.
        assert!(plein(&p, col(0), 41) && plein(&p, col(0), 78));
        // Colonne 1 : commence et finit au milieu — vide en haut et en bas, plein au milieu (le point).
        assert!(!plein(&p, col(1), 41) && !plein(&p, col(1), 78));
        assert!(plein(&p, col(1), 60));
        // La troisième colonne est vide : elle prend sa place, sans rien dessiner.
        assert!(!plein(&p, col(2), 60));
    }

    /// Une membrane jaune, nommée ou non.
    fn jaune(commence: bool, nom: Option<&str>) -> Rail {
        Rail {
            couleur: (200, 160, 0),
            commence,
            finit: false,
            vide: false,
            nom: nom.map(str::to_string),
        }
    }

    /// Les noms de ces rails, seuls, au-dessus de cette rangée.
    fn noms_dessines(rails: &[Rail], rangee: &Rangee, corps: f32) -> Pixmap {
        let mut p = Pixmap::new(320, 160).unwrap();
        let encre = (&Typography::new(), &Theme::default());
        dessiner_les_noms(&mut p.as_mut(), encre, rails, (rangee, 20.0), corps);
        p
    }

    /// **RAILS-7** : la ligne du nom porte le point de la membrane — un blanc au-dessus de lui, le
    /// trait en dessous, qui traverse ensuite la rangée d'un bord à l'autre — ; le trait de celle qui la
    /// contient passe sans se couper.
    #[test]
    fn rails_7_le_trait_part_du_nom() {
        let corps = 20.0;
        let rangee: Rangee = (0.0, 100.0, 300.0, 40.0);
        let col = |k: u32| (pas(corps) * (k as f32 + 0.5)) as u32;
        let rails = [jaune(false, None), jaune(true, Some("Idées"))];
        let haut = hauteur_des_noms(&rails, corps);
        assert!((haut - 28.0).abs() < 0.01, "un seul nom : {haut}");
        let p = noms_dessines(&rails, &rangee, corps);
        assert!(plein(&p, col(0), 74) && plein(&p, col(0), 97), "autour");
        assert!(!plein(&p, col(1), 75), "un blanc au-dessus du point");
        assert!(plein(&p, col(1), 86) && plein(&p, col(1), 97));
        let ecrit = (45..280).any(|x| (72..100).any(|y| plein(&p, x, y)));
        assert!(ecrit, "le nom se lit");
        let mut p = Pixmap::new(320, 160).unwrap();
        dessiner(&mut p.as_mut(), &rails, &rangee, corps);
        assert!(
            plein(&p, col(1), 101) && plein(&p, col(1), 138),
            "commencé à son nom, le trait traverse la rangée"
        );
    }

    /// **RAILS-8** : un nom trop long se coupe à la marge de la carte.
    #[test]
    fn rails_8_un_nom_trop_long_se_coupe() {
        let rangee: Rangee = (0.0, 100.0, 140.0, 40.0);
        let long = "une membrane au nom interminable ".repeat(4);
        let p = noms_dessines(&[jaune(true, Some(&long))], &rangee, 20.0);
        let encre = |de: u32, a: u32| (de..a).any(|x| (70..102).any(|y| plein(&p, x, y)));
        assert!(encre(40, 120), "son début se lit");
        assert!(!encre(122, 320), "rien au-delà de la marge");
    }

    /// **Le titre d'un groupe s'écrit dans sa ligne** (fiche 688), et rien ne dépasse sur la rangée ni au-delà de la marge.
    #[test]
    fn retrouver_688_le_titre_d_un_groupe_tient_dans_sa_ligne() {
        let (corps, rangee) = (20.0, (0.0, 100.0, 140.0, 40.0));
        let h = hauteur_du_groupe(&Some("À peu près".into()), corps);
        assert!(h > corps && hauteur_du_groupe(&None, corps) == 0.0);
        let mut p = Pixmap::new(320, 160).unwrap();
        let encre = (&Typography::new(), &Theme::default());
        let long = "À peu près ".repeat(6);
        let haut = rangee.1 - h;
        dessiner_le_groupe(&mut p.as_mut(), encre, &long, (&rangee, 20.0, haut), corps);
        let ecrit = |xs: std::ops::Range<u32>, ys: std::ops::Range<u32>| {
            xs.into_iter().any(|x| ys.clone().any(|y| plein(&p, x, y)))
        };
        assert!(ecrit(20..120, haut as u32..100), "le titre se lit");
        assert!(
            !ecrit(0..19, 0..160) && !ecrit(122..320, 0..160),
            "sa marge"
        );
        assert!(!ecrit(0..320, 0..haut as u32) && !ecrit(0..320, 100..160));
    }

    /// **RAILS-9** : les noms prennent leur place sur les rangées, jamais sur l'écran.
    #[test]
    fn rails_9_combien_de_rangees_tiennent() {
        let tiennent =
            |noms: usize, combien: usize| rangees_qui_tiennent((0..combien).map(|_| noms), 10);
        assert_eq!(tiennent(0, 50), 10);
        assert_eq!(tiennent(1, 50), 6);
        assert_eq!(tiennent(0, 3), 3, "pas plus qu'il n'y en a");
        assert_eq!(tiennent(40, 50), 1, "une au moins");
    }
}
