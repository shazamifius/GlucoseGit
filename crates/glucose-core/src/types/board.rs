//! Le tableau : sa caméra, ses nœuds, ses panneaux de storyboard, ses signets.

use super::{Annotation, BoardImage, BoardZone, CanvasFolder, Id, Storyboard, StoryboardPanel};
use crate::geometry::Rect;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    pub x: f64,
    pub y: f64,
    pub scale: f64,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            scale: 1.0,
        }
    }
}

impl Viewport {
    /// Échelle la plus petite que le **modèle** accepte : ×200 dézoomé (fiche 09 § 1).
    ///
    /// C'est la borne anti-crash du document, pas celle du geste : la molette s'arrête bien
    /// avant (fiche 07 § 7.1), mais un signet, un cadrage calculé ou un fichier venu de
    /// Glucose Tauri peuvent porter une échelle plus large, et doivent rester valides.
    pub const MIN_SCALE: f64 = 0.005;
    /// Échelle la plus grande que le modèle accepte : **celle où une unité du document vaut un
    /// pixel d'écran** — ×256, déduite de la précision des coordonnées (`fixed`, fiche 72).
    /// Au-delà, un glisser sauterait de plus d'un pixel. C'était ×50, une borne héritée (fiche
    /// 09 § 1) ; il a demandé de pouvoir zoomer « beaucoup plus ».
    pub const MAX_SCALE: f64 = (1u32 << crate::fixed::FRAC_BITS) as f64;
    /// **L'échelle par laquelle on divise des pixels pour les mettre au monde**, jamais sous celle du
    /// modèle (fiche 403 § 1 point 5). Une vue normalisée ne descend pas plus bas ; une échelle
    /// passée à la main (un calcul, une épreuve, `NaN`) ne divise jamais par zéro. Neuf planchers
    /// recopiés (`1e-6`, `1e-12`) n'avaient pas d'autre sens que celui-ci.
    pub fn echelle_admise(scale: f64) -> f64 {
        scale.max(Self::MIN_SCALE)
    }

    /// **Le point de l'écran au monde** : `monde = (écran − décalage) / échelle`. C'est la seule
    /// écriture de la loi (fiche 405) : le noyau et le bureau l'appellent, et l'échelle y est
    /// toujours admise ([`Self::echelle_admise`]). Le centre de l'écran s'écrit
    /// `vue.vers_le_monde((l / 2, h / 2))`.
    pub fn vers_le_monde(&self, (x, y): (f64, f64)) -> (f64, f64) {
        let s = Self::echelle_admise(self.scale);
        ((x - self.x) / s, (y - self.y) / s)
    }

    /// **Le point du monde à l'écran** : `écran = monde × échelle + décalage`, l'inverse exact de
    /// [`Self::vers_le_monde`], à la même échelle admise.
    pub fn vers_l_ecran(&self, (x, y): (f64, f64)) -> (f64, f64) {
        let s = Self::echelle_admise(self.scale);
        (x * s + self.x, y * s + self.y)
    }

    /// Une boîte du monde, à l'écran : son coin par la loi, ses côtés à l'échelle.
    pub fn boite_a_l_ecran(&self, r: crate::geometry::Rect) -> crate::geometry::Rect {
        let s = Self::echelle_admise(self.scale);
        let (x, y) = self.vers_l_ecran((r.left, r.top));
        crate::geometry::Rect::new(x, y, r.width * s, r.height * s)
    }

    /// Une boîte de l'écran, au monde : l'inverse de [`Self::boite_a_l_ecran`].
    pub fn boite_au_monde(&self, r: crate::geometry::Rect) -> crate::geometry::Rect {
        let s = Self::echelle_admise(self.scale);
        let (x, y) = self.vers_le_monde((r.left, r.top));
        crate::geometry::Rect::new(x, y, r.width / s, r.height / s)
    }

    /// Les deux bornes du modèle, sous la forme qu'attend [`Viewport::zoom_at`].
    pub const SCALE_RANGE: (f64, f64) = (Self::MIN_SCALE, Self::MAX_SCALE);

    /// Le viewport ramené dans le domaine du modèle.
    ///
    /// Une échelle hors bornes est rabattue ; une échelle qui n'est pas un nombre — `NaN`,
    /// infini, ce qu'un fichier abîmé peut porter — devient 1, parce que `clamp` laisse
    /// passer `NaN` et qu'un `NaN` dans la caméra rend chaque pixel du canevas invisible
    /// sans faire tomber le programme. Un décalage non fini devient 0 pour la même raison.
    ///
    /// **La caméra s'arrête au bord du monde** (fiche 405 § 6.4) : le point du monde au coin de
    /// l'écran reste dans le monde ([`crate::monde::MONDE`]).
    pub fn normalized(self) -> Self {
        let finite_or = |v: f64, fallback: f64| if v.is_finite() { v } else { fallback };
        let scale = finite_or(self.scale, 1.0).clamp(Self::MIN_SCALE, Self::MAX_SCALE);
        let bord = crate::monde::MONDE * scale;
        Self {
            x: finite_or(self.x, 0.0).clamp(-bord, bord),
            y: finite_or(self.y, 0.0).clamp(-bord, bord),
            scale,
        }
    }

    /// Zoom ancré : le point du monde sous `(cx, cy)` (pixels écran) ne bouge pas à l'écran
    /// (fiche 07 § 7.1).
    ///
    /// ```text
    ///     s' = clamp(s × facteur, lo, hi)
    ///     v' = c − (c − v) × s' / s
    /// ```
    ///
    /// `range` est la borne de l'appelant — celle du geste, plus étroite que celle du
    /// modèle — et le résultat respecte **les deux** : l'échelle finale est dans
    /// l'intersection de `range` et de [`SCALE_RANGE`](Self::SCALE_RANGE). C'est la seule
    /// écriture de cette formule dans le programme ; le noyau et l'interface l'appellent.
    pub fn zoom_at(&mut self, factor: f64, cx: f64, cy: f64, range: (f64, f64)) {
        let lo = range.0.max(Self::MIN_SCALE);
        let hi = range.1.min(Self::MAX_SCALE);
        // Partir d'un viewport valide : la formule divise par l'échelle courante.
        let base = self.normalized();
        let new_scale = (base.scale * factor).clamp(lo, hi);
        self.x = cx - (cx - base.x) * (new_scale / base.scale);
        self.y = cy - (cy - base.y) * (new_scale / base.scale);
        self.scale = new_scale;
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FolderTreeNode {
    pub folder: CanvasFolder,
    pub annotations: Vec<Annotation>,
    pub images: Vec<BoardImage>,
    pub children: Vec<FolderTreeNode>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Board {
    pub id: Id,
    pub name: String,
    pub images: Vec<BoardImage>,
    pub annotations: Vec<Annotation>,
    pub folders: Vec<CanvasFolder>,
    /// Toutes les cases du tableau ; chacune nomme son storyboard (SEQUENCE-1, fiche 68).
    pub panels: Vec<StoryboardPanel>,
    /// **Les storyboards du tableau** — une séquence chacun (schéma 5, fiche 68) : sa grille
    /// (STORYBOARD-2), la durée et les champs de ses cases (schéma 4, fiche 67).
    pub storyboards: Vec<Storyboard>,
    pub zones: Vec<BoardZone>,
    pub viewport: Viewport,
    pub bookmarks: HashMap<String, Viewport>,
    pub created_at: i64,
    pub updated_at: i64,
}

/// **Une membrane entoure ce rectangle** : il est tracé dans son vide (MEMB-SEL-1).
fn entoure(
    a: &Annotation,
    vue: Option<crate::geometry::Rect>,
    lasso: crate::geometry::Rect,
) -> bool {
    matches!(a, Annotation::Membrane { .. }) && vue.is_some_and(|r| r.contains_rect(lasso))
}

impl Board {
    /// **Chaque nœud qui a une boîte**, à sa place vraie, et si c'est une membrane. Une flèche n'en a pas.
    pub fn noeuds_en_boite(&self) -> impl Iterator<Item = (&str, Rect, bool)> {
        let notes = (self.annotations.iter()).filter_map(|a| {
            let membrane = matches!(a, Annotation::Membrane { .. });
            Some((a.id(), a.rect()?, membrane))
        });
        let photos = self
            .images
            .iter()
            .map(|i| (i.id.as_str(), i.bounds(), false));
        let dossiers = (self.folders.iter()).map(|d| (d.id.as_str(), d.rect(), false));
        notes.chain(photos).chain(dossiers)
    }

    /// **Ce qui se lit** : les textes, les post-it, les photos. Une membrane se lit par ce qu'elle porte.
    pub fn ce_qui_se_lit(&self) -> impl Iterator<Item = &str> {
        let textes = self.annotations.iter().filter_map(|a| match a {
            Annotation::Text { id, .. } | Annotation::Sticky { id, .. } => Some(id.as_str()),
            Annotation::Arrow { .. } | Annotation::Membrane { .. } => None,
        });
        textes.chain(self.images.iter().map(|i| i.id.as_str()))
    }

    /// Les flèches qui relient deux nœuds et portent un mot : d'où, vers où, ce qu'elles disent.
    pub fn fleches_dites(&self) -> impl Iterator<Item = (&str, &str, &str)> {
        self.annotations.iter().filter_map(|a| match a {
            Annotation::Arrow {
                source_id: Some(s),
                target_id: Some(t),
                text: Some(mot),
                ..
            } => Some((s.as_str(), t.as_str(), mot.as_str())),
            _ => None,
        })
    }

    /// **Le nœud de ce tableau qui porte cet identifiant**, par sa sorte : ce qu'un lecteur cherche
    /// sans ouvrir les listes du modèle (le cliquet du couplage, règle S de la fiche 12 § 3).
    pub fn image(&self, id: &str) -> Option<&BoardImage> {
        self.images.iter().find(|i| i.id == id)
    }

    pub fn annotation(&self, id: &str) -> Option<&Annotation> {
        self.annotations.iter().find(|a| a.id() == id)
    }

    /// Le nœud de ce rang dans l'ordre du tableau (l'ordre de dessin).
    pub fn annotation_de_rang(&self, rang: usize) -> &Annotation {
        &self.annotations[rang]
    }

    /// Les nœuds de ce tableau avec leur rang, dans l'ordre du tableau.
    pub fn annotations_avec_rang(&self) -> impl Iterator<Item = (usize, &Annotation)> {
        self.annotations.iter().enumerate()
    }

    /// Ses images, dans l'ordre où elles se posent.
    pub fn les_images(&self) -> impl Iterator<Item = &BoardImage> {
        self.images.iter()
    }

    pub fn dossier(&self, id: &str) -> Option<&CanvasFolder> {
        self.folders.iter().find(|f| f.id == id)
    }

    /// **Les flèches du tableau** : ce qu'un lecteur parcourt — l'export en page web, ce que
    /// disent ses flèches (fiche 115) — sans ouvrir la liste du modèle (le cliquet du couplage).
    pub fn fleches(&self) -> impl Iterator<Item = &Annotation> {
        self.annotations
            .iter()
            .filter(|a| matches!(a, Annotation::Arrow { .. }))
    }

    /// **Ce point est-il couvert** par ce que ce tableau pose au-dessus de cette image : une image
    /// posée après elle, un texte, un pense-bête, un dossier — une membrane est dessous, une flèche
    /// ne couvre rien. Les commandes d'une vidéo (VIDEO-1) ne se dessinent ni ne se touchent sous
    /// un nœud qui la cache.
    pub fn couvre(&self, image: &str, p: crate::geometry::Point) -> bool {
        let apres = (self.images.iter())
            .position(|i| i.id == image)
            .map_or(0, |r| r + 1);
        self.images[apres..]
            .iter()
            .any(|i| i.bounds().contains_point(p))
            || (self.annotations.iter())
                .filter(|a| matches!(a, Annotation::Text { .. } | Annotation::Sticky { .. }))
                .any(|a| a.rect().is_some_and(|r| r.contains_point(p)))
            || self.folders.iter().any(|f| f.rect().contains_point(p))
    }

    /// **Ce que ce rectangle prend** — la sélection élastique : les images, les annotations
    /// (par leur encre ; une flèche, si `fleche` dit que ce rectangle touche son tracé, 🐞 367) et **les dossiers** (DOSSIER-2,
    /// demande du 22/11) qu'il croise, et que `voir` laisse voir — **sauf la membrane dans laquelle
    /// il est tracé tout entier** (MEMB-SEL-1) : tracé dans son vide, il vise ce qu'elle porte. Une seule question au noyau,
    /// sans ouvrir ses listes (le cliquet du couplage, règle S de la fiche 12 § 3).
    ///
    /// Chaque nœud se prend **là où il se voit** : le contenu d'une membrane minimisée, à son
    /// échelle (`reduites`, fiche 278) — une flèche qui en sort, pas encore (sa place vraie) ; un
    /// texte, à la hauteur qu'il montre (`montrees`, 🐞 201 : ceux qui ne montrent pas leur boîte).
    pub fn pris_par(
        &self,
        lasso: crate::geometry::Rect,
        voir: impl Fn(&str) -> bool,
        reduites: Option<&crate::membrane_reduite::CarteDesReductions>,
        montrees: &HashMap<String, f64>,
        fleche: impl Fn(&Annotation, crate::geometry::Rect) -> bool,
    ) -> Pris {
        let vue = |id: &str, r: crate::geometry::Rect| {
            crate::membrane_reduite::boite_dessinee(reduites, id, r)
        };
        // Une flèche se prend là où elle se dessine, jamais à la copie de ses bouts (ANCRE-1), ni à la boîte qui l'entoure.
        let croise = |a: &Annotation| {
            if matches!(a, Annotation::Arrow { .. }) {
                return fleche(a, lasso);
            }
            let mut encre = a.encre();
            if let (Some(hauteur), Some(boite)) = (montrees.get(a.id()), a.rect()) {
                encre = boite;
                encre.height = *hauteur;
            }
            lasso.overlaps(vue(a.id(), encre))
        };
        Pris {
            images: (self.images.iter())
                .filter(|i| lasso.overlaps(vue(&i.id, i.rect())) && voir(&i.id))
                .map(|i| i.id.clone())
                .collect(),
            annotations: (self.annotations.iter())
                .filter(|a| {
                    croise(a)
                        && !entoure(a, a.rect().map(|r| vue(a.id(), r)), lasso)
                        && voir(a.id())
                })
                .map(|a| a.id().to_string())
                .collect(),
            dossiers: (self.folders.iter())
                .filter(|f| lasso.overlaps(vue(&f.id, f.rect())) && voir(&f.id))
                .map(|f| f.id.clone())
                .collect(),
        }
    }

    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            images: Vec::new(),
            annotations: Vec::new(),
            folders: Vec::new(),
            panels: Vec::new(),
            storyboards: Vec::new(),
            zones: Vec::new(),
            viewport: Viewport::default(),
            bookmarks: HashMap::new(),
            created_at: 0,
            updated_at: 0,
        }
    }
}

/// **Ce qu'un rectangle prend dans un tableau**, par genre de nœud.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pris {
    pub images: Vec<String>,
    pub annotations: Vec<String>,
    pub dossiers: Vec<String>,
}

impl Board {
    /// **Le nom qu'un tableau porte tant que personne ne l'a nommé.**
    pub fn nom_d_office(rang: usize) -> String {
        format!("Tableau {rang}")
    }

    /// Ce nom, en minuscules, est-il un de ceux-là ?
    pub fn est_nom_d_office(plie: &str) -> bool {
        let rang = plie.strip_prefix("tableau ").unwrap_or_default();
        !rang.is_empty() && rang.bytes().all(|c| c.is_ascii_digit())
    }
}

impl Default for Board {
    fn default() -> Self {
        Self::new("default", "Tableau")
    }
}

#[cfg(test)]
mod tests {

    /// **La loi, aller et retour** (fiche 405) : un point de l'écran mis au monde puis ramené
    /// retombe sur lui-même, à chaque échelle admise ; une boîte aussi ; et une échelle sous le
    /// modèle se lit à l'échelle admise, jamais en divisant par zéro.
    #[test]
    fn test_405_l_ecran_et_le_monde_aller_et_retour() {
        use crate::geometry::Rect;
        for scale in [Viewport::MIN_SCALE, 1.0, 2.5, Viewport::MAX_SCALE] {
            let vue = Viewport {
                x: 123.5,
                y: -40.25,
                scale,
            };
            let ecran = (250.0, 150.0);
            let monde = vue.vers_le_monde(ecran);
            let (rx, ry) = vue.vers_l_ecran(monde);
            assert!(
                (rx - ecran.0).abs() < 1e-9 && (ry - ecran.1).abs() < 1e-9,
                "{scale}"
            );
            assert_eq!(
                monde.0,
                (ecran.0 - vue.x) / scale,
                "la loi elle-même, {scale}"
            );
            let boite = Rect::new(10.0, 20.0, 300.0, 40.0);
            let retour = vue.boite_au_monde(vue.boite_a_l_ecran(boite));
            for (a, b) in [
                (retour.left, boite.left),
                (retour.top, boite.top),
                (retour.width, boite.width),
                (retour.height, boite.height),
            ] {
                assert!((a - b).abs() < 1e-9, "{scale} : {retour:?}");
            }
        }
        let nulle = Viewport {
            x: 0.0,
            y: 0.0,
            scale: 0.0,
        };
        assert_eq!(nulle.vers_le_monde((1.0, 0.0)).0, 1.0 / Viewport::MIN_SCALE);
    }

    /// Une échelle se divise sans jamais tomber sous celle du modèle (fiche 403 § 1 point 5).
    #[test]
    fn test_403_l_echelle_admise_est_celle_du_modele() {
        assert_eq!(Viewport::echelle_admise(2.0), 2.0);
        for basse in [0.0, -1.0, 1e-12, f64::NAN] {
            assert_eq!(
                Viewport::echelle_admise(basse),
                Viewport::MIN_SCALE,
                "{basse}"
            );
        }
        let quart = crate::arrow::trace::quart_de_pixel(0.0);
        assert_eq!(quart, 0.25 / Viewport::MIN_SCALE);
    }
    use super::*;
    use crate::geometry::Point;

    #[test]
    fn video_1_ce_qui_est_pose_au_dessus_couvre_ce_qui_est_dessous_non() {
        let mut board = Board::default();
        board
            .images
            .push(BoardImage::new("dessous", 0.0, 0.0, 100.0, 100.0));
        board
            .images
            .push(BoardImage::new("v", 0.0, 0.0, 400.0, 200.0));
        board
            .images
            .push(BoardImage::new("dessus", 300.0, 0.0, 50.0, 50.0));
        board
            .annotations
            .push(Annotation::membrane("m", -10.0, -10.0, 900.0, 900.0));
        board
            .annotations
            .push(Annotation::text("t", 150.0, 50.0, "x"));
        let mut dossier = CanvasFolder::new("d", "dossier", "b2");
        (dossier.x, dossier.y) = (50.0, 120.0);
        board.folders.push(dossier);
        let couvert = |x, y| board.couvre("v", Point::new(x, y));
        assert!(
            !couvert(10.0, 10.0),
            "l'image d'avant et la membrane sont dessous"
        );
        assert!(couvert(310.0, 10.0), "l'image d'après");
        assert!(couvert(151.0, 51.0), "le texte");
        assert!(couvert(51.0, 121.0), "le dossier");
    }
}
