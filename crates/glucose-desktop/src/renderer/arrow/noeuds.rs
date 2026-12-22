//! **Ce qu'une flèche demande au rendu** (FLECHE-4) : la boîte d'un nœud, retrouvée par
//! l'index, et la hauteur d'un passage de texte, mesurée par la vraie mise en page de la carte.
//!
//! Le dessin, les poignées et le clic passent tous par lui : une flèche ancrée au second
//! « bonjours » d'une carte part de ce mot, et se vise là où elle part (loi L4). Et il dit à
//! une flèche ce qu'elle doit contourner (FLECHE-5) : ce que l'index trouve le long de son
//! chemin, retenu d'une lecture à l'autre.

use super::Itineraires;
use crate::renderer::card::defile::{Defilement, Fenetre};
use crate::renderer::card::{card_text_layout, text_box, TEXT_ORIGIN};
use crate::renderer::math::MathRenderer;
use crate::renderer::richtext::{TextLayout, TextMode};
use crate::typography::Typography;
use glucose_core::arrow::{barre_le_chemin, obstacle, Itineraire, Noeuds};
use glucose_core::geometry::Rect;
use glucose_core::membrane_reduite::CarteDesReductions;
use glucose_core::quadtree::{noeud_par_id, noeud_vu, Noeud, SpatialHash, SuiviDuGeste};
use glucose_core::text_anchors::resolve_anchors;
use glucose_core::types::{Annotation, Board, TextAnchor};

/// **Ce qu'il faut au rendu pour qu'une flèche contourne** (FLECHE-5) : les itinéraires déjà
/// cherchés pour l'état présent du document, et le geste en cours — l'index décrit le document
/// publié, un glisser l'a déjà changé (GESTE-1).
#[derive(Clone, Copy)]
pub struct Contournement<'a> {
    pub itineraires: &'a Itineraires,
    pub geste: &'a SuiviDuGeste,
    /// **La boîte du texte qu'on écrit** (FLECHE-EDITION) : il grandit à chaque ligne, et le
    /// document ne l'apprend qu'à la fin de la saisie. Ses flèches partent du bord qu'on voit
    /// ([`crate::renderer::card::boite_montree`]), pas de l'ancien — demande du 23/11.
    pub vivante: Option<&'a (String, Rect)>,
    /// Les membranes minimisées, et le cadre où cette flèche se dessine (fiche 278) : ses bouts
    /// et ses obstacles s'y lisent là où ils se voient.
    pub bouts: Option<VueDesBouts<'a>>,
    /// **De quoi mesurer un texte** (🐞 201).
    pub mesure: MesureDesTextes<'a>,
}

/// **Ce qu'il faut pour savoir la boîte qu'un texte montre** (🐞 201, fiche 440) : ses polices,
/// sa mise en page retenue, et son défilement — les murs que le dessin lit, la ligne qu'il montre.
#[derive(Clone, Copy)]
pub struct MesureDesTextes<'a> {
    pub polices: (
        &'a Typography,
        &'a MathRenderer,
        &'a crate::renderer::card::MisesEnPage,
    ),
    pub defilement: &'a Defilement,
}

/// **Le cadre d'une flèche** : le monde (`cadre` vide) ou le contenu d'une minimisée.
#[derive(Clone, Copy)]
pub struct VueDesBouts<'a> {
    pub carte: &'a CarteDesReductions,
    pub cadre: Option<u32>,
}

impl<'a> Contournement<'a> {
    /// Le même, lu depuis le contenu de la réduction `cadre`.
    pub fn dans_le_cadre(self, cadre: u32) -> Self {
        let bouts = (self.bouts).map(|b| VueDesBouts {
            cadre: Some(cadre),
            ..b
        });
        Self { bouts, ..self }
    }
}

impl crate::renderer::Renderer {
    /// **Pose la boîte du texte qu'on écrit** (FLECHE-EDITION), avant chaque image : celle que
    /// sa carte montre, que les flèches liront ([`Contournement::vivante`]). Rien hors saisie.
    pub fn poser_la_boite_vivante(
        &mut self,
        store: &glucose_core::store::Store,
        edition: Option<&crate::renderer::TextEditSession>,
    ) {
        let mesure = (&self.typography, &self.math, &self.mises_en_page);
        let projet = &store.project;
        self.boite_vivante = edition.and_then(|e| {
            let ann = projet.annotation(&projet.active_board_id, &e.ann_id)?;
            let boite =
                crate::renderer::card::boite_montree(mesure, ann, Some(e), self.defilement.murs())?;
            Some((e.ann_id.clone(), boite))
        });
    }
}

/// Le tableau tel que le rendu le connaît : ses nœuds, son index, ses polices.
#[derive(Clone, Copy)]
pub(crate) struct NoeudsDuRendu<'a> {
    pub board: &'a Board,
    /// L'index spatial synchronisé sur ce tableau, s'il y en a un : sans lui, les nœuds se
    /// cherchent dans le tableau.
    pub index: Option<&'a SpatialHash>,
    pub typographie: &'a Typography,
    pub math: &'a MathRenderer,
    /// De quoi retenir les itinéraires et voir le geste en cours ; sans, chaque lecture d'un
    /// tracé cherche le sien dans l'index tel qu'il est.
    pub contournement: Option<Contournement<'a>>,
    /// Les annotations qui se voient ailleurs que dans le document (glissade, 🐞 57) : leurs
    /// extrémités et leurs obstacles se lisent à la place vue. Vide : tout est à sa place vraie.
    pub vues: &'a [(u32, glucose_core::quadtree::Vu)],
}

impl NoeudsDuRendu<'_> {
    /// La boîte que montre le texte `id` s'il est celui qu'on écrit (FLECHE-EDITION).
    fn vivante(&self, id: &str) -> Option<Rect> {
        let (qui, boite) = self.contournement?.vivante?;
        (qui == id).then_some(*boite)
    }

    /// L'annotation `id`, par l'index quand on l'a.
    fn annotation(&self, id: &str) -> Option<&Annotation> {
        let par_l_index = self
            .index
            .and_then(|i| noeud_vu(self.board, self.vues, i.rang_de(id)?))
            .and_then(|n| match n {
                Noeud::Annotation(a) if a.id() == id => Some(a),
                _ => None,
            });
        par_l_index.or_else(|| self.board.annotations.iter().find(|a| a.id() == id))
    }

    /// **La boîte de ce nœud s'il est un bloc** — une carte, une note, une photo, un dossier : ce
    /// qu'une flèche contourne ([`obstacle`]). Rien pour une membrane, une région qu'on habite
    /// plutôt qu'une chose qu'on approche (LIEN-4, fiche 103 § 3).
    pub(crate) fn bloc(&self, id: &str) -> Option<Rect> {
        let par_l_index = self
            .index
            .and_then(|i| noeud_vu(self.board, self.vues, i.rang_de(id)?))
            .filter(|n| n.id() == id);
        let noeud = par_l_index.or_else(|| noeud_par_id(self.board, id))?;
        Some(self.telle_que_montree(noeud, obstacle(noeud)?))
    }

    /// **La boîte de ce nœud, à la hauteur qu'il montre** (🐞 201) : une flèche s'accroche au bord
    /// qu'on voit, et contourne ce qu'on voit. Seul un texte en montre une autre que `boite`.
    fn telle_que_montree(&self, noeud: Noeud<'_>, boite: Rect) -> Rect {
        match noeud {
            Noeud::Annotation(a) => self.boite_montree(a).unwrap_or(boite),
            _ => boite,
        }
    }
}

/// La ligne visuelle qui porte l'octet `b` : la dernière qui commence avant lui. Le début
/// d'une ligne repliée est sur cette ligne, pas sur celle d'avant.
fn ligne_qui_porte(mise_en_page: &TextLayout, b: usize) -> usize {
    mise_en_page
        .lines
        .iter()
        .rposition(|l| l.start <= b)
        .unwrap_or(0)
}

impl Noeuds for NoeudsDuRendu<'_> {
    fn boite_montree(&self, texte: &Annotation) -> Option<Rect> {
        if !matches!(texte, Annotation::Text { .. }) {
            return None;
        }
        let mesure = self.contournement?.mesure;
        self.vivante(texte.id())
            .or_else(|| mesure.defilement.boite_montree(mesure.polices, texte))
    }

    fn depassent_jusqu_a(&self, (wx, wy): (f64, f64), sortie: &mut Vec<u32>) {
        let Some(index) = self.index.filter(|_| self.contournement.is_some()) else {
            return;
        };
        // Ceux qu'on voit seulement : la colonne du point, du haut de la vue jusqu'à lui.
        let haut = self.board.viewport.vers_le_monde((0.0, 0.0)).1.min(wy);
        let mut colonne = Vec::new();
        index.query_rect_ranks_into(wx, haut, wx, wy, 0.0, &mut colonne);
        for rang in colonne {
            let Some(Noeud::Annotation(texte)) = noeud_vu(self.board, self.vues, rang) else {
                continue;
            };
            let au_dessus = texte.rect().is_some_and(|r| r.bottom() < wy);
            let montree = au_dessus.then(|| self.boite_montree(texte)).flatten();
            if montree.is_some_and(|b| b.contains_point(glucose_core::geometry::Point::new(wx, wy)))
            {
                sortie.push(rang);
            }
        }
    }

    fn pastille(&self, fleche: &Annotation, milieu: (f64, f64)) -> Option<Rect> {
        crate::renderer::arrow_label::pastille_au_monde(self.typographie, fleche, milieu)
    }

    /// Rangées avec la mémoire des itinéraires ; sans elle, chaque lecture balaierait le
    /// tableau entier : les flèches restent alors droites.
    fn paralleles(&self, fleche: &Annotation) -> Option<(usize, usize)> {
        self.contournement?
            .itineraires
            .paralleles(self.board, fleche.id())
    }

    fn boite(&self, id: &str) -> Option<Rect> {
        let boite = self.vivante(id).or_else(|| {
            let noeud = (self.index)
                .and_then(|i| noeud_vu(self.board, self.vues, i.rang_de(id)?))
                .filter(|n| n.id() == id)
                .or_else(|| noeud_par_id(self.board, id))?;
            Some(self.telle_que_montree(noeud, noeud.rect()?))
        })?;
        Some(match self.contournement.and_then(|c| c.bouts) {
            Some(v) => v.carte.vue_depuis(v.cadre, id, boite),
            None => boite,
        })
    }

    /// Le milieu des lignes que le passage occupe, depuis le haut de la carte — la moyenne de
    /// leurs hauts et de leurs bas quand il y a plusieurs ancres, comme Tauri
    /// (`findTextSelPosition`). Une carte de texte seulement : c'est la seule qu'on met en page
    /// ici ; les autres nœuds sont visés par leur milieu.
    fn hauteur_du_passage(&self, id: &str, ancres: &[TextAnchor]) -> Option<f64> {
        let ann = self.annotation(id)?;
        let Annotation::Text { text, .. } = ann else {
            return None;
        };
        let plages = resolve_anchors(text, ancres);
        if plages.is_empty() {
            return None;
        }
        let (largeur, _) = ann.size()?;
        let largeur = largeur as f32;
        let mise_en_page = card_text_layout(
            self.typographie,
            self.math,
            text,
            largeur,
            TextMode::Rendered,
        );
        let ligne = f64::from(text_box(largeur).line_height);
        // Serré contre un mur, le texte défile : la flèche vise la ligne là où elle se voit, ou le
        // bord par lequel elle est sortie (🐞 201).
        let lignes = mise_en_page.line_count();
        let fenetre = match self.contournement {
            Some(c) => (c.mesure.defilement).fenetre(ann.id(), ann.rect()?, lignes),
            None => Fenetre::entiere(lignes),
        };
        let vue = |rang: usize| {
            let bas = fenetre.premiere + fenetre.visibles;
            (rang.clamp(fenetre.premiere, bas) - fenetre.premiere) as f64
        };
        let (haut, bas) = plages.iter().fold((0.0, 0.0), |(haut, bas), p| {
            let premiere = ligne_qui_porte(&mise_en_page, p.start);
            let derniere = ligne_qui_porte(&mise_en_page, p.end.saturating_sub(1).max(p.start));
            (
                haut + vue(premiere) * ligne,
                bas + vue(derniere + 1) * ligne,
            )
        });
        let n = plages.len() as f64;
        Some(f64::from(TEXT_ORIGIN.1) + (haut + bas) / (2.0 * n))
    }

    /// Ce que l'index range dans la zone et qu'une flèche contourne.
    /// Sans index, rien : la flèche va droit.
    fn obstacles(&self, zone: Rect, sortie: &mut Vec<Rect>) {
        let Some(index) = self.index else {
            return;
        };
        let mut rangs = Vec::new();
        let (x1, y1) = (zone.right(), zone.bottom());
        index.query_rect_ranks_into(zone.left, zone.top, x1, y1, 0.0, &mut rangs);
        if let Some(c) = self.contournement {
            c.geste.au_present(&mut rangs, self.board);
        }
        let dans_la_zone = |b: &Rect| {
            b.left <= x1 && zone.left <= b.right() && b.top <= y1 && zone.top <= b.bottom()
        };
        // Ce qui se dessine dans un autre cadre n'est pas là où l'index le range (fiche 278).
        let ailleurs = |rang: u32| {
            (self.contournement.and_then(|c| c.bouts))
                .is_some_and(|v| v.carte.cadre_du_rang(rang) != v.cadre)
        };
        for rang in rangs.into_iter().filter(|&r| !ailleurs(r)) {
            let Some(noeud) = noeud_vu(self.board, self.vues, rang) else {
                continue;
            };
            let boite = barre_le_chemin(noeud).map(|b| self.telle_que_montree(noeud, b));
            if let Some(boite) = boite.filter(dans_la_zone) {
                // Ce qu'un itinéraire a lu décide de ce qui l'oublie pendant un geste.
                if let Some(c) = self.contournement {
                    c.itineraires.noter(rang);
                }
                sortie.push(boite);
            }
        }
    }

    fn itineraire(
        &self,
        cle: &Itineraire<'_>,
        calcul: &mut dyn FnMut() -> Vec<(f64, f64)>,
    ) -> Vec<(f64, f64)> {
        match self.contournement {
            Some(c) => (c.itineraires).retenu(c.bouts.and_then(|b| b.cadre), cle, calcul),
            None => calcul(),
        }
    }
}
