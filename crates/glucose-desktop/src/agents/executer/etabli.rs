//! **L'établi d'un agent** (fiche 554) : tout ce que ses outils ont sous la main, et rien d'autre.
//!
//! Les outils étaient écrits sur l'application, qui tient aussi la fenêtre, le disque et les autres
//! fichiers : ce qu'ils touchaient ne se voyait qu'en les lisant. Ici, un document, de quoi mesurer un
//! texte, et ce que l'appel a le droit de savoir du reste, déjà choisi par celui qui dresse l'établi.
//! C'est le compilateur qui dit ce qu'un outil peut atteindre.
//!
//! Ce qui demande la machine reste à l'application ([`super`]) : l'histoire, qui se relit du
//! fichier ; la capture d'une page, qui se lit du disque ; la relève des autres documents.

use super::Args;
use crate::agents::json::Json;
use crate::agents::montrees::A_MESURER;
use crate::renderer::card::MisesEnPage;
use crate::renderer::math::MathRenderer;
use crate::renderer::sens::SensDesTextes;
use crate::typography::Typography;
use glucose_core::geometry::Rect;
use glucose_core::persist::histoire::Auteur;
use glucose_core::recensement::Recensement;
use glucose_core::recherche::{Index, Trouve};
use glucose_core::store::agents::{Maison, Place, Refus};
use glucose_core::store::pousser::{hauteur_de_page, LARGEUR_DE_LECTURE};
use glucose_core::store::Store;
use glucose_core::types::{Annotation, DEFAULT_TEXT_CARD_WIDTH};

/// Ce que l'écran montre du document.
#[derive(Clone, Copy)]
pub(super) struct Ecran {
    /// La partie du canevas qu'on y voit, en unités du monde.
    pub(super) visible: Rect,
    /// Sa largeur sur sa hauteur utile : la forme que prend une membrane disposée.
    pub(super) proportion: f64,
}

/// **Ce sur quoi travaille un outil.**
pub(super) struct Etabli<'a> {
    pub(super) store: &'a mut Store,
    /// La membrane où se pose ce dont l'appel ne dit pas où ; aucune, c'est le tableau.
    pub(super) chez: Option<&'a str>,
    /// De quoi mesurer un texte.
    pub(super) polices: (&'a Typography, &'a MathRenderer, &'a MisesEnPage),
    pub(super) ecran: Ecran,
    /// L'identité de ce document, telle que l'appel la lit.
    pub(super) document: String,
    /// Le chemin de ce document, tel que l'appel le lit.
    pub(super) fichier: String,
    /// Ce que l'IA de Glucose dit des textes.
    pub(super) sens: &'a SensDesTextes,
    /// Ce que l'appel voit des autres fichiers.
    pub(super) connus: &'a Recensement,
    /// L'index de `Ctrl+F`, s'il est tenu ; sans lui, une recherche lit le document.
    pub(super) index: Option<&'a Index>,
}

impl<'a> Etabli<'a> {
    /// **Joue cet outil**, ou dit qu'il n'existe pas.
    pub(super) fn executer(
        &mut self,
        nom: &str,
        board: &str,
        a: &Args<'_>,
    ) -> Result<Json, String> {
        match nom {
            "glucose_lire" => self.agent_lire(board, a),
            "glucose_renommer" => self.agent_renommer(board, a),
            "glucose_ranger" => self.agent_ranger(board, a),
            "glucose_poser_texte" => self.agent_poser_texte(board, a),
            "glucose_poser_membrane" => self.agent_poser_membrane(board, a),
            "glucose_ecrire" => self.agent_ecrire(board, a),
            "glucose_relier" => self.agent_relier(board, a),
            "glucose_repondre" => self.agent_repondre(board, a),
            "glucose_deplacer" => self.agent_deplacer(board, a),
            "glucose_retirer" => self.agent_retirer(board, a),
            "glucose_ouvrir_tableau" => self.agent_ouvrir_tableau(a),
            "glucose_poser_domaine" => self.agent_poser_domaine(board, a),
            "glucose_chercher" => self.agent_chercher(a),
            "glucose_disposer" => self.agent_disposer(board, a),
            "glucose_grouper" => self.agent_grouper(board, a),
            "glucose_dater" => self.agent_dater(board, a),
            "glucose_verifier" => self.agent_verifier(board),
            _ => Err(format!("Glucose n'a pas d'outil « {nom} »")),
        }
    }

    /// Qui lit : la main de cet appel. Ce qu'elle a écrit elle-même ne se marque pas pour elle.
    pub(super) fn lecteur(&self) -> Option<Auteur> {
        Auteur::d_une_main(&self.store.journal.main)
    }

    /// Ce que ces mots trouvent dans tout le document.
    pub(super) fn trouver(&self, requete: &str) -> Vec<Trouve> {
        let mut trouves = match self.index {
            Some(index) => index.chercher(requete),
            None => {
                let mut index = Index::default();
                index.rejoindre(self.store);
                index.chercher(requete)
            }
        };
        // Son tableau porte le titre de sa membrane : il n'est pas un résultat de plus.
        trouves.retain(|t| self.chez.is_none() || t.id.is_some());
        trouves
    }

    /// **Ce que l'utilisateur désigne** : les nœuds qu'il a sélectionnés sur le tableau qu'il
    /// regarde, ses dossiers compris (vu au pilote le 30/11 : ils manquaient) — quand il écrit « ça » à l'agent, c'est cela. Rien sur un autre tableau : sa
    /// sélection n'y est pas. L'agent la lit, il n'y touche jamais (AGENT-2).
    pub(super) fn ce_qu_il_designe(&self, board: &str) -> Json {
        if board != self.store.project.active_board_id {
            return Json::Liste(Vec::new());
        }
        let s = &self.store;
        Json::Liste(
            s.selected_image_ids
                .iter()
                .chain(&s.selected_annotation_ids)
                .chain(&s.selected_folder_ids)
                .map(|id| Json::from(id.as_str()))
                .collect(),
        )
    }

    /// **Où poser ce nœud** : dans la membrane que l'appel nomme ; un nœud neuf dont il ne dit rien va
    /// chez cette IA, si elle n'a qu'une membrane.
    pub(super) fn maison<'b>(&self, a: &Args<'b>, neuf: bool) -> Option<&'b str>
    where
        'a: 'b,
    {
        a.texte("dans").or(self.chez.filter(|_| neuf))
    }

    /// Un identifiant donné par l'agent — que le compteur retient, pour ne jamais le refaire
    /// (ID-1) —, ou un neuf.
    pub(super) fn id_d_agent(&mut self, a: &Args<'_>, prefixe: &str) -> String {
        let Some(id) = a.texte("id") else {
            return self.store.generate_id(prefixe);
        };
        self.store.retenir_l_id(id);
        id.to_string()
    }

    /// La boîte d'un nœud qui existe déjà — pour qu'une mise à jour sans position le laisse où
    /// il est.
    pub(super) fn boite_existante(&self, board: &str, id: &str) -> Option<Rect> {
        self.store
            .project
            .annotation(board, id)
            .map(Annotation::bounds)
    }

    /// La boîte de ce texte, s'il est plus long que sa page et y défile.
    pub(super) fn page_qui_defile(&self, board: &str, id: &str) -> Result<Option<Rect>, String> {
        let noeud = self.store.project.annotation(board, id);
        let (Some(Annotation::Text { text, .. }), Some(boite)) =
            (noeud, self.boite_existante(board, id))
        else {
            return Ok(None);
        };
        let entier = self.mesurer(text, boite.width)?;
        let page = glucose_core::store::pousser::plafond_de_page(boite);
        Ok((entier > page).then_some(boite))
    }

    /// **La hauteur que ce texte demande à cette largeur.** Refuse quand un fil doit la mesurer
    /// (🐞 481) : l'outil s'arrête là, avant son geste, et se rejouera.
    pub(super) fn mesurer(&self, texte: &str, largeur: f64) -> Result<f64, String> {
        let (typo, math, memoire) = self.polices;
        (memoire.hauteur((typo, math), texte, largeur)).ok_or_else(|| A_MESURER.into())
    }

    /// **La largeur d'un texte dont l'IA n'en dit aucune** : celle de toute note, ou celle d'un texte qui se lit s'il y
    /// dépassait une page. Des textes de 14 000 de haut sont nés de la première (30/12).
    pub(super) fn largeur_lisible(&self, texte: &str) -> Result<f64, String> {
        let page = hauteur_de_page(DEFAULT_TEXT_CARD_WIDTH);
        Ok(match self.mesurer(texte, DEFAULT_TEXT_CARD_WIDTH)? > page {
            true => LARGEUR_DE_LECTURE,
            false => DEFAULT_TEXT_CARD_WIDTH,
        })
    }
}

/// La position que l'agent demande, s'il en donne une.
pub(super) fn demandee(a: &Args<'_>) -> Result<Option<(f64, f64)>, String> {
    Ok(a.coordonnee("x")?.zip(a.coordonnee("y")?))
}

/// **La place d'un nœud qu'un agent pose** (PLACE-1, fiche 185) : la position demandée — sans
/// elle, la place d'un nœud neuf (sous le contenu de `dans`, ou à droite du tableau) —, glissée à
/// la place libre la plus proche ([`Store::place_libre`]). Un nœud qui existe déjà et dont on ne
/// donne pas la position reste où il est : seul son contenu change.
pub(super) fn placer(
    s: &Store,
    board: &str,
    (demandee, avant): (Option<(f64, f64)>, Option<Rect>),
    (l, h): (f64, f64),
    (dans, titree): (Option<&str>, bool),
    bougent: &[&str],
) -> Result<Place, Refus> {
    // Sa boîte vue (🐞 93, 94) : la place se cherche sur ce que l'œil verra, titre compris ; le
    // coin rendu est celui de sa boîte, `titre` plus bas.
    let titre = glucose_core::membrane_titre::vue(Rect::new(0.0, 0.0, l, h), titree).height - h;
    // Redire à un nœud la place qu'il a, c'est l'y laisser (🐞 375).
    let ici = |place: &(f64, f64)| avant.is_some_and(|b| b.est_en(*place));
    let (x, y) = match (demandee.filter(|p| !ici(p)), avant) {
        (Some(p), _) => p,
        (None, Some(b)) => {
            return Ok(Place {
                x: b.left,
                y: b.top,
                libre: true,
            })
        }
        (None, None) => {
            let (x, y) = s.place_pour_un_agent(board, dans)?;
            (x, y + titre)
        }
    };
    // Dedans, la même loi que la main (fiche 315) : à gauche et en haut, le nœud glisse dans la
    // marge de la membrane — ce que l'œil en voit, titre compris (🐞 93) ; elle ne grandit que
    // vers la droite et le bas.
    let (dx, dy) = dans.map_or((0.0, 0.0), |m| {
        let vue = glucose_core::membrane_titre::vue(Rect::new(x, y, l, h), titree);
        s.dans_la_marge(board, m, vue)
    });
    let vue = Rect::new(x + dx, y + dy - titre, l, h + titre);
    let maison = dans.map_or(Maison::OuIlTombe, Maison::Dite);
    let p = s.place_libre(board, vue, maison, bougent)?;
    Ok(Place {
        y: p.y + titre,
        ..p
    })
}
