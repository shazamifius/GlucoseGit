//! **Le texte serré défile dans sa boîte** (🐞 192 A, fiche 438 ; la mesure (d)).
//!
//! Un texte se montre jusqu'au premier mur sous lui ([`plafond_au_mur`] : une photo verrouillée, le
//! bord du monde) ; ce que son contenu, mis en page sur cette machine, demande de plus défile dans
//! sa boîte. **Par lignes entières** : la fenêtre montre `visibles` lignes à partir de `premiere`,
//! jamais une moitié de ligne. Le nombre de lignes cachées, en haut et en bas, est donc exact — c'est
//! lui que l'étiquette dit ([`super::signe`]) — et la place d'une ligne ne dépend que de son rang.
//!
//! Rien de cela n'est enregistré : le document garde sa boîte, la géométrie décide à chaque image
//! (le format ne change pas). Sans mur, rien ne change : la carte s'étire comme toujours (TEXT-FIT-1).

use std::collections::HashMap;

use glucose_core::geometry::Rect;
use glucose_core::store::pousser::{hauteur_montree, plafond_au_mur};
use tiny_skia::PixmapMut;

use super::{CardLayout, MisesEnPage, TextEditSession, TextMode};
use crate::renderer::math::MathRenderer;
use crate::renderer::pass::Pass;
use crate::typography::Typography;

/// **Ce qu'un texte montre de ses lignes** : `visibles` lignes à partir de `premiere`, sur `lignes`.
/// Un texte qui tient les montre toutes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Fenetre {
    pub premiere: usize,
    pub visibles: usize,
    pub lignes: usize,
}

impl Fenetre {
    /// Toutes les lignes : un texte qui tient.
    pub fn entiere(lignes: usize) -> Self {
        Self {
            premiere: 0,
            visibles: lignes,
            lignes,
        }
    }

    /// **La fenêtre de `lignes` lignes dans une place de `places` lignes**, la première voulue
    /// ramenée à ce qui existe : on ne défile pas au-delà de la dernière ligne.
    pub fn dans(lignes: usize, places: usize, voulue: usize) -> Self {
        if places >= lignes {
            return Self::entiere(lignes);
        }
        let visibles = places.max(1);
        Self {
            premiere: voulue.min(lignes - visibles),
            visibles,
            lignes,
        }
    }

    /// Les lignes cachées au-dessus.
    pub fn cachees_en_haut(self) -> usize {
        self.premiere
    }

    /// Les lignes cachées au-dessous.
    pub fn cachees_en_bas(self) -> usize {
        self.lignes - self.premiere - self.visibles
    }

    /// **Le texte dépasse-t-il sa boîte ?** Alors seulement il défile, et porte son signe.
    pub fn coupee(self) -> bool {
        self.visibles < self.lignes
    }

    /// La ligne de rang `rang` est-elle à l'écran ?
    pub fn montre(self, rang: usize) -> bool {
        (self.premiere..self.premiere + self.visibles).contains(&rang)
    }

    /// La même fenêtre, `de` lignes plus loin (vers le bas si positif), ramenée au texte.
    pub fn defilee(self, de: isize) -> Self {
        let voulue = self.premiere.saturating_add_signed(de);
        Self::dans(self.lignes, self.visibles, voulue)
    }
}

/// **Ce qu'une carte sait de son défilement** au moment de se dessiner : la plus grande hauteur
/// qu'elle peut montrer, en unités monde ([`plafond_au_mur`] ; l'infini sans mur), et la première
/// ligne qu'on lui a demandée.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Defile {
    pub plafond: f32,
    pub premiere: usize,
}

impl Default for Defile {
    fn default() -> Self {
        Self {
            plafond: f32::INFINITY,
            premiere: 0,
        }
    }
}

impl std::hash::Hash for Defile {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        self.plafond.to_bits().hash(h);
        self.premiere.hash(h);
    }
}

/// **L'état du défilement** : les murs du tableau qu'on dessine, posés une fois par version du
/// document (`Renderer::sync_spatial_index`), et la première ligne que chaque texte montre — un
/// état de la vue, comme le zoom : il n'est pas enregistré.
#[derive(Debug, Default)]
pub struct Defilement {
    murs: Vec<Rect>,
    premieres: HashMap<String, usize>,
    /// **La hauteur que montre chaque texte demandé** (🐞 201), pour la boîte où elle fut mesurée.
    /// Les flèches la lisent à chaque image, à chaque bout ; elle s'oublie avec les murs, quand le
    /// document change.
    montrees: std::cell::RefCell<HashMap<String, (Rect, f64)>>,
    /// Ceux qui ont quelque chose sous eux, et gardent leur papier (fiche 676).
    pub(in crate::renderer) poses: super::poses::Poses,
    /// Le reste d'un cran de pavé, entre deux lignes (comme la palette).
    pub(crate) molette: crate::dock::molette::Molette,
}

impl Defilement {
    /// Les murs du tableau `board` : ses photos verrouillées.
    pub fn poser_les_murs(&mut self, board: &glucose_core::types::Board) {
        self.murs = glucose_core::store::pousser::murs_du_tableau(board);
        self.montrees.get_mut().clear();
        self.poses.perimer();
    }

    /// Les murs du tableau dessiné.
    pub fn murs(&self) -> &[Rect] {
        &self.murs
    }

    /// Ce texte a-t-il quelque chose sous lui ?
    pub fn est_pose(&self, id: &str) -> bool {
        self.poses.contient(id)
    }

    /// **Le défilement de la carte `id`**, dont la boîte enregistrée est `boite`.
    pub fn de(&self, id: &str, boite: Rect) -> Defile {
        Defile {
            plafond: plafond_au_mur(boite, &self.murs) as f32,
            premiere: self.premiere_ligne(id),
        }
    }

    /// La première ligne demandée à la carte `id` : 0 tant qu'elle n'a pas défilé.
    pub fn premiere_ligne(&self, id: &str) -> usize {
        self.premieres.get(id).copied().unwrap_or(0)
    }

    /// **La boîte que montre `texte`** hors saisie, retenue tant que le document et sa boîte ne
    /// changent pas : celle de [`boite_montree`], sans remettre le texte en page. `None` si ce
    /// n'est pas un texte.
    pub fn boite_montree(
        &self,
        (typographie, math, memoire): (&Typography, &MathRenderer, &MisesEnPage),
        texte: &glucose_core::types::Annotation,
    ) -> Option<Rect> {
        let glucose_core::types::Annotation::Text { id, text, .. } = texte else {
            return None;
        };
        let ecrite = texte.rect()?;
        let connue = self.montrees.borrow().get(id).copied();
        let height = match connue.filter(|(boite, _)| *boite == ecrite) {
            Some((_, hauteur)) => hauteur,
            None => {
                let besoin = memoire.besoin((typographie, math), id, text, ecrite.width);
                let hauteur = hauteur_montree(ecrite, besoin, &self.murs);
                let mut montrees = self.montrees.borrow_mut();
                montrees.insert(id.clone(), (ecrite, hauteur));
                hauteur
            }
        };
        Some(Rect { height, ..ecrite })
    }

    /// **Les lignes que montre la carte `id`**, qui en compte `lignes` : la fenêtre du dessin
    /// ([`CardLayout::dans_sa_place`]).
    pub fn fenetre(&self, id: &str, boite: Rect, lignes: usize) -> Fenetre {
        CardLayout::text_card(boite.width as f32, boite.height as f32, lignes)
            .dans_sa_place(self.de(id, boite))
            .fenetre
    }

    /// **Montre `fenetre` sur la carte `id`** : la molette, l'étiquette touchée, la frappe qui
    /// garde sa ligne en vue. Rend vrai si la fenêtre a bougé.
    pub fn montrer(&mut self, id: &str, avant: Fenetre, apres: Fenetre) -> bool {
        if apres.premiere == 0 {
            self.premieres.remove(id);
        } else {
            self.premieres.insert(id.to_string(), apres.premiere);
        }
        apres.premiere != avant.premiere
    }
}

impl CardLayout {
    /// **La carte dans sa place** (🐞 192 A) : au-delà de `defile.plafond`, elle s'arrête, et
    /// montre les lignes entières qui y tiennent, à partir de celle demandée. En unités monde,
    /// avant `scaled`, comme toute sa mise en page. Une ligne de plus ou de moins à un cheveu près
    /// (la hauteur enregistrée passe par f32) ne coupe rien : le millième de ligne qu'on accorde.
    pub(crate) fn dans_sa_place(mut self, defile: Defile) -> Self {
        if self.height <= defile.plafond {
            return self;
        }
        let places = (defile.plafond - 2.0 * self.pad_y) / self.line_height + 1e-3;
        let places = places.floor().max(0.0) as usize;
        self.fenetre = Fenetre::dans(self.fenetre.lignes, places, defile.premiere);
        self.height = defile.plafond;
        self
    }
}

/// **Le contenu d'une carte, dans sa fenêtre** : entière, `dessin` la pose en place ; serrée, il
/// la pose remontée de ses lignes cachées, dans une couche découpée à ses lignes visibles — rien
/// ne déborde, ni une demi-ligne dans la marge, ni un passage, ni une sélection.
pub(super) fn dans_la_fenetre(
    ctx: &Pass,
    pixmap: &mut PixmapMut,
    at: (f32, f32),
    layout: &CardLayout,
    dessin: impl FnOnce(&Pass, &mut PixmapMut, (f32, f32)),
) {
    let f = layout.fenetre;
    if !f.coupee() {
        return dessin(ctx, pixmap, at);
    }
    let d = f.premiere as f32 * layout.line_height;
    let bande = (
        at.0,
        at.1 + layout.pad_y,
        layout.width,
        f.visibles as f32 * layout.line_height,
    );
    crate::renderer::estompe::en_couche(pixmap, 1.0, bande, |p, (ox, oy)| {
        let decale = Pass {
            vp: glucose_core::types::Viewport {
                x: ctx.vp.x - f64::from(ox),
                y: ctx.vp.y - f64::from(oy + d),
                scale: ctx.vp.scale,
            },
            clip: ctx.clip.recadre(
                (p.width() as f32, p.height() as f32),
                (ctx.clip.top - oy).max(0.0),
            ),
            ..*ctx
        };
        dessin(&decale, p, (at.0 - ox, at.1 - oy - d));
    });
}

/// **La boîte qu'un texte montre**, en unités monde — ou `None` si ce nœud n'est pas un texte.
///
/// Son coin et sa largeur sont ceux du document ; sa hauteur est celle que son texte pousse
/// ([`CardLayout::text_card`]). Pendant une saisie, c'est le texte qu'on écrit, coupé comme on
/// l'édite (MODE-1), et le document ne l'apprend qu'à la validation (TEXT-FIT-1) : le nœud se
/// dessine déjà à cette hauteur, ses poignées et son anneau aussi.
///
/// Serré contre un mur, elle s'arrête au mur ([`hauteur_montree`](glucose_core::store::pousser::hauteur_montree), 🐞 192 A) : la carte le
/// fait de même ([`CardLayout::dans_sa_place`]).
///
/// Sa lueur la lit ici. Elle lisait le document, et gardait pendant toute la saisie la hauteur
/// d'avant : dès qu'une ligne s'ajoutait, son arrondi, plus serré que celui du nœud, sortait
/// du contour blanc en haut à gauche (essai du 9/11 sous niri, fiche 100).
pub(crate) fn boite_montree(
    (typographie, math, mises_en_page): (&Typography, &MathRenderer, &MisesEnPage),
    ann: &glucose_core::types::Annotation,
    edition: Option<&TextEditSession>,
    murs: &[Rect],
) -> Option<Rect> {
    let glucose_core::types::Annotation::Text { text, .. } = ann else {
        return None;
    };
    let mut boite = ann.rect()?;
    let (corps, mode) = match edition.filter(|e| e.ann_id == ann.id()) {
        Some(e) => (e.buffer.as_str(), TextMode::Source),
        None => (text.as_str(), TextMode::Rendered),
    };
    let mesure = (typographie, math, mises_en_page);
    let besoin = hauteur_poussee(mesure, corps, boite.width, mode, boite.height);
    // Pas au-delà du premier mur (🐞 192 A) : ce qui dépasse défile dans la boîte.
    boite.height = glucose_core::store::pousser::hauteur_montree(boite, besoin, murs);
    Some(boite)
}

/// **La hauteur qu'un texte pousse** à `largeur`, jamais sous `plancher` : coupé comme on l'édite
/// en saisie (`Source`), comme on le lit sinon (`Rendered`). Le dessin ([`boite_montree`]) et le
/// document (POUSSER-145, `text_edit/poussee.rs`) la lisent ici : ils ne peuvent pas diverger.
pub(crate) fn hauteur_poussee(
    (typographie, math, mises_en_page): (&Typography, &MathRenderer, &MisesEnPage),
    texte: &str,
    largeur: f64,
    mode: TextMode,
    plancher: f64,
) -> f64 {
    let largeur = largeur as f32;
    let lignes = mises_en_page
        .de((typographie, math), texte, largeur, mode)
        .line_count();
    // Le plancher reste en f64 : passé par f32, il différerait de la hauteur écrite, et chaque
    // frappe récrirait la même hauteur.
    f64::from(CardLayout::text_card(largeur, 0.0, lignes).height).max(plancher)
}

impl crate::renderer::Renderer {
    /// **La carte du texte `ann` telle qu'elle se montre**, en unités monde : coupée comme on la
    /// lit, ou comme on l'écrit si `edition` la tient (MODE-1), dans sa place ([`dans_sa_place`]).
    /// Un post-it a la sienne ([`crate::renderer::note::serre`]). `None` si ce n'est ni l'un ni
    /// l'autre. Les gestes la lisent ici — la molette, l'étiquette, le clic
    /// dans le texte, la frappe — : ce qu'ils visent est ce que le dessin montre.
    ///
    /// [`dans_sa_place`]: CardLayout::dans_sa_place
    pub(crate) fn mise_en_place(
        &self,
        ann: &glucose_core::types::Annotation,
        edition: Option<&TextEditSession>,
    ) -> Option<CardLayout> {
        let glucose_core::types::Annotation::Text { text, .. } = ann else {
            let lus = (&self.typography, &self.defilement);
            return crate::renderer::note::serre::papier_montre(lus, ann, edition);
        };
        let boite = ann.rect()?;
        let (corps, mode) = match edition.filter(|e| e.ann_id == ann.id()) {
            Some(e) => (e.buffer.as_str(), TextMode::Source),
            None => (text.as_str(), TextMode::Rendered),
        };
        let largeur = boite.width as f32;
        let lignes = (self.mises_en_page)
            .de((&self.typography, &self.math), corps, largeur, mode)
            .line_count();
        let defile = self.defilement.de(ann.id(), boite);
        Some(CardLayout::text_card(largeur, boite.height as f32, lignes).dans_sa_place(defile))
    }
}

/// **Les seules lignes de la fenêtre**, pour la voie des formes (qui ne découpe pas) : une mise en
/// page dont la première ligne est la première montrée. Ce qui la lit — le corps, les passages, le
/// gris — les pose donc d'en haut, sans rien savoir du défilement. Entière, elle est rendue telle
/// quelle.
pub(crate) fn fenetree(
    texte: &super::TextLayout,
    f: Fenetre,
) -> std::borrow::Cow<'_, super::TextLayout> {
    if !f.coupee() {
        return std::borrow::Cow::Borrowed(texte);
    }
    let lignes = &texte.lines[f.premiere..f.premiere + f.visibles];
    let debut = lignes.first().map_or(0, |l| l.fragments.start);
    let fin = lignes.last().map_or(debut, |l| l.fragments.end);
    let lines = (lignes.iter().cloned())
        .map(|mut l| {
            l.fragments = l.fragments.start - debut..l.fragments.end - debut;
            l
        })
        .collect();
    std::borrow::Cow::Owned(super::TextLayout {
        lines,
        fragments: texte.fragments[debut..fin].to_vec(),
        numeros: texte.numeros,
    })
}

#[cfg(test)]
#[path = "defile_tests.rs"]
pub(crate) mod tests;
