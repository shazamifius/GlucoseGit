//! **Ce qu'un composant montre** : une carte de texte, le cadre d'une photo en chemin, ou le titre
//! d'une membrane — et l'empreinte qui dit quand ses pixels changent.
//!
//! Extrait de [`super`] quand le découpage des composants plus grands que l'écran (DE-PRES-1) y
//! est entré : six cent sept lignes là où la fiche 05 en admet six cents. La coupure tombe là
//! où la question change — ici *ce qu'on montre*, là-bas *comment on le pose*.

use std::hash::{Hash, Hasher};

/// **Les passages qui brillent dans une carte**, tels que sa texture les porte : leurs plages
/// en octets de sa source, et leur teinte (PASSAGE-2).
#[derive(Debug, Clone, Hash)]
pub(super) struct Passages {
    pub plages: Vec<(usize, usize)>,
    pub teinte: (u8, u8, u8),
}

/// Ce qu'un composant montre, et ce qu'il faut pour le dessiner.
#[derive(Debug, Clone)]
pub(super) enum Contenu {
    Carte {
        origine: (f64, f64),
        taille: (f32, f32),
        corps: String,
        /// Sa teinte, et l'encre de ses mots si elle est nue et colorée (fiche 683).
        teinte: crate::renderer::card::Couleurs,
        /// Le fond que la carte peint sous son texte (LUEUR-3) : le mode Focus le teinte, et la
        /// texture change avec lui. Rien, si elle est nue (fiche 670).
        fond: Option<(u8, u8, u8)>,
        /// **Les passages qui y brillent**, et leur teinte (PASSAGE-2) : ils sont du contenu —
        /// la place que leurs cadres ouvrent, leur fond, leurs lettres teintées. Survoler une
        /// flèche refait donc la texture de ses deux cartes, une fois ; la quitter, une fois.
        eclaires: Option<Passages>,
        /// La saisie en cours sur cette carte, **figee** (COMPOSANT-2).
        ///
        /// Une carte qu'on edite changeait a chaque image parce que personne ne s'etait
        /// demande a quelle frequence elle change VRAIMENT : son texte bouge a la frappe,
        /// son curseur deux fois par seconde, et rien d'autre. Le terrain du 22/09 la
        /// chiffre a 9,74 ms en median sur le geste « editer du texte », dont l'image
        /// mediane coute 19,48 ms -- cinquante et une images par seconde pendant qu'on
        /// ecrit, la ou la charte en demande cent.
        edition: Option<crate::renderer::TextEditSession>,
        /// Jusqu'où elle se montre, et ce qu'elle a défilé (🐞 192 A) : du contenu, dans la clé.
        defile: crate::renderer::card::defile::Defile,
    },
    PhotoEnChemin {
        /// Ce que son cadre dit : son identifiant, de qui elle attend ses octets (Q18), ou son
        /// fichier introuvable, en rouge (ABSENT-1) — dans l'empreinte : quand quelqu'un arrive,
        /// la texture se refait.
        cadre: crate::renderer::magasin::Cadre,
        /// Son centre **dans le monde** : ce que ses formes posent à l'écran (fiche 73). Il
        /// n'entre pas dans l'empreinte — la texture ne dépend pas de sa place.
        centre: (f64, f64),
        /// La taille de la photo **dans le monde** : celle de rendu s'en déduit à chaque
        /// échelle par [`cadre_en_chemin`], y compris celle du repli, qui n'est pas la même.
        taille: (f64, f64),
        /// En radians, autour du centre — l'unité du modèle.
        rotation: f64,
    },
    /// **Le titre d'une membrane** (TITRE-3, fiche 108) : le même dessin que la voie processeur
    /// pose en place — le texte détouré de la teinte du canevas.
    Titre {
        texte: String,
        /// Son corps **dans le monde**, déjà ramené à la largeur de sa membrane (TITRE-1) : celui
        /// de rendu s'en déduit à chaque échelle, et il ne change pas pendant un zoom — la
        /// texture ne se refait qu'à chaque palier.
        corps: f32,
        /// La teinte de ses lettres : celle de sa membrane.
        teinte: (u8, u8, u8),
        /// La teinte de son détourage : le fond du canevas, que le mode Focus teinte.
        contour: tiny_skia::Color,
    },
}

/// **La taille d'une photo en chemin à l'échelle `echelle`, et la boîte englobante de son
/// cadre tourné**, en pixels.
///
/// Une seule fonction pour la mesure et pour le rendu : l'englobante était gardée telle quelle
/// parce que la recalculer depuis la texture arrondie décalait le cadre d'un pixel, et un
/// cadre anti-crénelé décalé d'un pixel n'a plus un bord en commun avec lui-même. La calculer
/// deux fois par la même expression donne les mêmes bits.
pub(super) fn cadre_en_chemin(
    taille: (f64, f64),
    rotation: f64,
    echelle: f64,
) -> ((f32, f32), (f32, f32)) {
    let rendu = ((taille.0 * echelle) as f32, (taille.1 * echelle) as f32);
    let (cos, sin) = (rotation.cos().abs() as f32, rotation.sin().abs() as f32);
    let englobante = (rendu.0 * cos + rendu.1 * sin, rendu.0 * sin + rendu.1 * cos);
    (rendu, englobante)
}

impl Contenu {
    /// **La carte que ce composant montre**, telle que la passe la dessine — sans sa sélection,
    /// qui se pose au-dessus : jamais dans la texture (COMPOSANT-4).
    pub(super) fn carte(&self) -> Option<crate::renderer::card::TextCard<'_>> {
        let Self::Carte {
            origine,
            taille,
            corps,
            teinte,
            fond,
            eclaires,
            edition,
            defile,
        } = self
        else {
            return None;
        };
        Some(crate::renderer::card::TextCard {
            origin: *origine,
            size: *taille,
            body: corps,
            tint: teinte.teinte,
            encre: teinte.encre,
            fond: *fond,
            bord: teinte.bord,
            eclaires: eclaires
                .as_ref()
                .map(|p| crate::renderer::passages::Eclaires {
                    plages: &p.plages,
                    teinte: p.teinte,
                    style: &crate::renderer::passages::SUR_LA_CARTE,
                }),
            selected: false,
            editing: edition.as_ref(),
            defile: *defile,
        })
    }

    pub(super) fn hacher(&self, h: &mut impl Hasher) {
        match self {
            Self::Carte {
                taille,
                corps,
                teinte,
                fond,
                eclaires,
                edition,
                defile,
                ..
            } => {
                0u8.hash(h);
                defile.hash(h);
                corps.hash(h);
                taille.0.to_bits().hash(h);
                taille.1.to_bits().hash(h);
                teinte.hash(h);
                fond.hash(h);
                eclaires.hash(h);
                // **Pas la selection** (COMPOSANT-4) : l'anneau qui la montre se pose au-dessus,
                // et selectionner une carte ne refait plus sa texture.
                // **Ce que la saisie change, et rien d'autre.** Le texte est deja dans
                // `corps` -- `carte_de` y met le tampon d'edition. Reste l'etendue
                // selectionnee, que la texture peint sous le texte ; **pas le curseur**, qui
                // se pose au-dessus (COMPOSANT-3). Une selection vide ne peint rien : ni sa
                // place ni la phase du curseur n'entrent dans la cle, et ni un clignotement ni
                // une fleche du clavier ne refont la texture.
                //
                // `goal_x` et `blink_timer` n'y sont pas non plus : ils decident de ce que le
                // curseur fera, jamais de ce que la texture montre.
                match edition {
                    Some(e) => {
                        1u8.hash(h);
                        if !e.selection.is_empty() {
                            e.selection.range().hash(h);
                        }
                    }
                    None => 0u8.hash(h),
                }
            }
            Self::PhotoEnChemin {
                cadre,
                taille,
                rotation,
                ..
            } => {
                1u8.hash(h);
                cadre.hash(h);
                taille.0.to_bits().hash(h);
                taille.1.to_bits().hash(h);
                rotation.to_bits().hash(h);
            }
            Self::Titre {
                texte,
                corps,
                teinte,
                contour,
            } => {
                2u8.hash(h);
                texte.hash(h);
                corps.to_bits().hash(h);
                teinte.hash(h);
                for c in [contour.red(), contour.green(), contour.blue()] {
                    c.to_bits().hash(h);
                }
            }
        }
    }
}

impl super::Composant {
    /// **Ce que sa texture montre, et à quelle échelle** (🐞 83, fiche 412) : ses pixels, son
    /// échelle de rendu, et où son contenu y commence — sa marge plus sa phase sous-pixel. Le
    /// rendu y place le contenu, et la pose d'une texture périmée l'y retrouve : une seule loi.
    pub(crate) fn gabarit(&self) -> crate::present::scene_gpu::Gabarit {
        crate::present::scene_gpu::Gabarit {
            pixels: self.pixels,
            echelle: self.echelle,
            debut: (self.marge + self.phase.0, self.marge + self.phase.1),
        }
    }

    /// **Une saisie est en cours sur cette carte** (fiche 414) : elle est ce que l'œil fixe.
    pub(crate) fn en_saisie(&self) -> bool {
        matches!(
            &*self.contenu,
            Contenu::Carte {
                edition: Some(_),
                ..
            }
        )
    }
}
