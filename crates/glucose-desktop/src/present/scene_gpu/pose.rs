//! Où une photo se pose à l'écran : la boîte, l'angle, l'opacité — et la fenêtre de la source
//! qu'elle montre (RECADRAGE-1).
//!
//! Extrait de [`super`], qui portait la pose ET ce que la carte détient : deux raisons de
//! changer, et six cent onze lignes là où la fiche 05 en admet six cents. La coupure tombe là
//! où la nature du sujet change — ici la géométrie d'un quad, là-bas la mémoire de la carte.

/// Où une photo se pose à l'écran, et avec quelle opacité.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    /// Le coin haut-gauche, en pixels d'écran.
    pub x: f32,
    pub y: f32,
    pub largeur: f32,
    pub hauteur: f32,
    pub opacite: f32,
    /// L'angle, en radians, autour du **centre** de la photo.
    pub angle: f32,
    /// **La fenêtre de la source que ce quad montre**, en fractions de la texture : le coin
    /// haut-gauche puis la taille (RECADRAGE-1). [`Pose::TOUT`] est la texture entière.
    ///
    /// C'est ce qui rend le recadrage gratuit sur cette voie : la boîte ne change pas, le
    /// nuanceur lit un sous-rectangle, et pas un pixel n'est écrit de plus ni de moins.
    pub fenetre: [f32; 4],
    /// **Les coordonnées de texture que le nuanceur a le droit de lire** : `u` et `v`
    /// minimaux, puis maximaux (BORDURES-4). [`Pose::PARTOUT`] ne borne rien de plus que la
    /// texture elle-même.
    ///
    /// La fenêtre dit **quoi montrer** ; les bornes disent **quoi lire**. Elles diffèrent d'un
    /// demi-texel, et ce demi-texel est tout le liseré : au bord d'une fenêtre, le filtre
    /// lisse lirait le texel voisin, c'est-à-dire ce que le recadrage a retiré.
    pub bornes: [f32; 4],
    /// **En pixels nets** (fiche 214) : le nuanceur lit le texel le plus proche — la photo
    /// grossie, choisie ainsi ([`glucose_core::types::BoardImage::montree_en_pixels_nets`]).
    pub net: bool,
    /// **En niveaux de gris** (fiche 215) : le nuanceur rend le gris de même clarté
    /// ([`glucose_core::couleur::gris`]).
    pub gris: bool,
}

/// Ce qu'une pose occupe dans le tampon : quatre `vec4`, l'alignement d'un élément de tableau.
pub(super) const OCTETS_POSE: usize = 64;

impl Pose {
    /// La texture entière : aucun recadrage.
    pub const TOUT: [f32; 4] = [0.0, 0.0, 1.0, 1.0];

    /// Aucune borne de plus que la texture : ce qu'un composant, jamais recadré, emploie.
    pub const PARTOUT: [f32; 4] = [0.0, 0.0, 1.0, 1.0];

    /// **Les bornes qu'un recadrage donne à un niveau** `niveau` d'une image `native`, réduit
    /// `facteur` fois : le centre du premier et du dernier texel lisibles, selon la règle du
    /// noyau ([`glucose_core::types::Recadrage::texels_lisibles`]) — la même que la voie
    /// processeur suit, écrite une fois. Le filtre, ramené dans ces bornes, ne lit aucun autre
    /// texel, et un texel réduit qui mêlerait ce qu'on garde à ce qu'on a coupé n'est pas lu.
    pub fn bornes_de(
        crop: glucose_core::types::Recadrage,
        native: (u32, u32),
        (facteur, niveau): (u32, (u32, u32)),
    ) -> [f32; 4] {
        let [g, haut, d, bas] = crop.texels_lisibles(native, facteur);
        let (l, h) = (niveau.0 as f32, niveau.1 as f32);
        [
            (g as f32 + 0.5) / l,
            (haut as f32 + 0.5) / h,
            (d as f32 + 0.5) / l,
            (bas as f32 + 0.5) / h,
        ]
    }

    /// **La fenêtre d'une image retournée** (MIROIR-1) : la même, lue de droite à gauche — son
    /// bord droit pour origine, une largeur négative. Le nuanceur lit `fenetre.xy + c ×
    /// fenetre.zw` : il n'a rien à savoir du miroir, et les bornes ne changent pas.
    pub fn retournee(fenetre: [f32; 4], miroir: bool) -> [f32; 4] {
        let [u, v, l, h] = fenetre;
        if miroir {
            [u + l, v, -l, h]
        } else {
            fenetre
        }
    }

    /// La fenêtre qu'un recadrage du modèle donne à ce quad.
    pub fn fenetre_de(crop: glucose_core::types::Recadrage) -> [f32; 4] {
        let (g, h, _, _) = crop.marges();
        [
            g as f32,
            h as f32,
            crop.largeur_visible() as f32,
            crop.hauteur_visible() as f32,
        ]
    }

    pub(super) fn ecrire(&self, dans: &mut Vec<u8>) {
        for v in [
            self.x,
            self.y,
            self.largeur,
            self.hauteur,
            self.opacite,
            self.angle,
            f32::from(u8::from(self.net)),
            f32::from(u8::from(self.gris)),
            self.fenetre[0],
            self.fenetre[1],
            self.fenetre[2],
            self.fenetre[3],
            self.bornes[0],
            self.bornes[1],
            self.bornes[2],
            self.bornes[3],
        ] {
            dans.extend_from_slice(&v.to_le_bytes());
        }
    }
}

/// **Ce qu'une texture de composant montre, et à quelle échelle** (🐞 83, fiche 412) : ses pixels,
/// l'échelle de rendu à laquelle elle les a, et où son contenu y commence (sa marge plus sa phase
/// sous-pixel) — ce que l'assemblage d'un composant pose (`renderer::composants`) : son coin à
/// l'écran moins la marge, et ses pixels, au rapport de la vue à cette échelle.
///
/// Une photo n'en a pas : ce qu'elle montre suit sa boîte, et l'étirer est juste.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gabarit {
    pub pixels: (u32, u32),
    pub echelle: f64,
    /// Le coin du contenu dans la texture, en pixels : la marge, plus la phase sous-pixel.
    pub debut: (f32, f32),
}

impl Gabarit {
    /// **Où se pose la texture qu'on tient (`self`), quand la scène en demande une autre**
    /// (`voulu`, posée en `demandee`) : au même coin du contenu, **à sa propre taille**.
    ///
    /// Une texture périmée se posait à la place demandée, donc étirée sur la boîte neuve. Une
    /// carte qu'on tape grandit à chaque lettre ; tant que sa texture neuve n'est pas rendue —
    /// une image ou deux au téléphone —, l'ancienne s'étirait : ses lettres glissaient vers la
    /// droite, de quelques pixels, puis revenaient. C'était le tremblement filmé le 17/12. Une
    /// texture montre ce qu'elle a rendu, à la taille où elle l'a rendu : le contenu ne bouge
    /// plus, seul le bord droit attend la texture neuve. D'un palier à l'autre, la même loi la
    /// pose à sa vraie taille au lieu de l'étirer.
    pub fn reposer(self, demandee: Pose, voulu: Gabarit) -> Pose {
        if self == voulu {
            return demandee;
        }
        // Le rapport de la vue à l'échelle voulue : l'assemblage pose ses pixels à ce rapport.
        let rapport = demandee.largeur / voulu.pixels.0.max(1) as f32;
        let tenu = rapport * (voulu.echelle / self.echelle) as f32;
        // Le coin du contenu à l'écran : là où la texture voulue l'aurait posé.
        let (coin_x, coin_y) = (
            demandee.x + voulu.debut.0 * rapport,
            demandee.y + voulu.debut.1 * rapport,
        );
        let propre = Pose {
            x: coin_x - self.debut.0 * tenu,
            y: coin_y - self.debut.1 * tenu,
            largeur: self.pixels.0 as f32 * tenu,
            hauteur: self.pixels.1 as f32 * tenu,
            ..demandee
        };
        // Ce qui dépasse du cadre de la texture voulue — la boîte et son anneau — ne se pose
        // pas (fiche 413) : pas plus loin, l'anneau d'une carte sélectionnée se couperait.
        propre.rognee_a(demandee)
    }
}

impl Pose {
    /// **Ce qui dépasse de `cadre` ne se pose pas** (🐞 83, fiche 413) : la même pose, réduite à
    /// sa part dans le cadre, et la fenêtre de la source réduite d'autant — les pixels qui
    /// restent ne bougent pas. Une lettre effacée rétrécit la carte : sa texture d'avant, posée
    /// à sa taille, déborderait de la boîte neuve pendant une image. Sans angle seulement : un
    /// composant ne tourne pas.
    pub fn rognee_a(self, cadre: Pose) -> Pose {
        let (x0, x1) = (
            self.x.max(cadre.x),
            (self.x + self.largeur).min(cadre.x + cadre.largeur),
        );
        let (y0, y1) = (
            self.y.max(cadre.y),
            (self.y + self.hauteur).min(cadre.y + cadre.hauteur),
        );
        if self.angle != 0.0 || self.largeur <= 0.0 || self.hauteur <= 0.0 {
            return self;
        }
        let [u, v, l, h] = self.fenetre;
        let (du, dv) = (l / self.largeur, h / self.hauteur);
        Pose {
            x: x0,
            y: y0,
            largeur: (x1 - x0).max(0.0),
            hauteur: (y1 - y0).max(0.0),
            fenetre: [
                u + (x0 - self.x) * du,
                v + (y0 - self.y) * dv,
                (x1 - x0).max(0.0) * du,
                (y1 - y0).max(0.0) * dv,
            ],
            ..self
        }
    }
}
