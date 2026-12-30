//! **Ce qu'un agent fait au tableau** — lire, poser, écrire, relier, déplacer, retirer
//! (fiche 75).
//!
//! # Pourquoi dans le noyau
//!
//! Un agent — Protéo, Claude, n'importe quel programme qui parle MCP — agit sur le document
//! **comme une main de plus**. Ce qu'il a le droit de faire est une question sur le document,
//! pas sur la façon dont la demande arrive : le transport (la porte, le protocole) vit dans
//! l'application ; ce qu'un appel change vit ici, éprouvé sans écran.
//!
//! # AGENT-1 — un appel d'agent est un geste
//!
//! Tout ce qu'un appel écrit forme **une** entrée du journal ([`Store::geste_d_agent`]) : un
//! `Ctrl+Z` de l'utilisateur le défait d'un coup, l'histoire du fichier l'enregistre comme le
//! reste. Et l'appel est **atomique** : s'il échoue en route (un passage introuvable), le
//! document revient exactement à l'état d'avant — rien à moitié.
//!
//! # AGENT-2 — un agent ne touche jamais la sélection de l'utilisateur
//!
//! Poser un nœud le sélectionne, parce qu'un nœud qu'on vient de poser à la main est celui
//! qu'on veut écrire. Un agent qui travaille pendant qu'on travaille volerait la sélection à
//! chaque appel. La sélection est donc gardée autour du geste, et rendue — sans les nœuds que
//! l'agent a retirés.
//!
//! # AGENT-3 — un passage cité est, mot pour mot, dans le nœud
//!
//! Une flèche qui part d'une phrase ([`TextAnchor`], FLECHE-4) la désigne par sa place exacte.
//! L'agent la donne par son texte : il doit s'y trouver tel quel, sinon l'appel est refusé et
//! dit pourquoi. C'est la garantie qui rend le rapprochement vérifiable : ce que la flèche
//! surligne est ce que l'agent a lu.
//!
//! # AGENT-4 — poser un identifiant qui existe le met à jour
//!
//! Un appel répété — un agent qui retente après un délai dépassé — ne double rien : poser sous
//! un identifiant déjà porté par un nœud de même sorte le remplace. Le serveur MCP de tldraw
//! ne le garantit pas, et ses écritures retentées dupliquent les formes.

mod cadres;
mod decrit;
mod deplacer;
pub mod domaines;
mod place;
mod rattacher;
mod refus;
mod reperes;
mod repondre;
mod rester;
mod retirer;
mod verifier;

pub(crate) use decrit::decrire_le_tableau;
pub use decrit::{Decrit, Herite};
pub use deplacer::{Arrivee, Deplacement};
pub use domaines::{sigle_de, DomaineDecrit, Naissance, Voulu};
pub use place::{Maison, Place};
pub use refus::Refus;
pub use repondre::PlaceDeReponse;
pub use verifier::{Appartenance, Constat, TOLERANCE as TOLERANCE_DES_TRACES};

use super::Store;
use crate::geometry::Rect;
use crate::text_anchors::create_anchor;
use crate::types::{Annotation, ArrowPredicate, BoardImage, TextAnchor, TextSelection};
use decrit::texte_porte;
use rattacher::accueil;

/// L'écart entre deux nœuds qu'un agent pose l'un après l'autre : celui du rangement des zones,
/// pour qu'un tableau rempli par un agent se lise comme un tableau rangé par Glucose.
pub(super) const ECART: f64 = super::zones::ECART;

// La marge d'une membrane, une seule pour tous ses lecteurs (fiche 315).
use crate::membrane_space::MARGE_DE_MEMBRANE as MARGE;

/// La sorte d'un nœud, dans les mots qu'un agent lit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sorte {
    Texte,
    PostIt,
    Membrane,
    Fleche,
    Photo,
    /// **Un dossier** (MCP-DOSSIER-1, fiche 133) : un portail vers un tableau à lui ; son texte est
    /// son nom, et `ouvre` le tableau qu'il ouvre.
    Dossier,
}

impl Sorte {
    pub fn nom(self) -> &'static str {
        match self {
            Self::Texte => "texte",
            Self::PostIt => "post_it",
            Self::Membrane => "membrane",
            Self::Fleche => "fleche",
            Self::Photo => "photo",
            Self::Dossier => "dossier",
        }
    }

    fn de(a: &Annotation) -> Self {
        match a {
            Annotation::Text { .. } => Self::Texte,
            Annotation::Sticky { .. } => Self::PostIt,
            Annotation::Membrane { .. } => Self::Membrane,
            Annotation::Arrow { .. } => Self::Fleche,
        }
    }
}

/// **Une flèche qu'un agent tend** entre deux nœuds, et les passages qu'elle désigne.
#[derive(Debug, Clone, Copy, Default)]
pub struct Lien<'a> {
    pub id: &'a str,
    pub source: &'a str,
    pub cible: &'a str,
    pub passage_source: Option<&'a str>,
    pub passage_cible: Option<&'a str>,
    pub relation: Option<ArrowPredicate>,
    pub texte: Option<&'a str>,
}

impl Store {
    /// **Un appel d'agent, en un geste** (AGENT-1, AGENT-2) : tout ce que `f` écrit forme une
    /// entrée du journal, ou rien du tout si `f` refuse ; la sélection de l'utilisateur est la
    /// même après, moins ce qui a disparu.
    ///
    /// Refusé pendant un geste de l'utilisateur : ce que l'agent écrirait entrerait dans son
    /// geste à lui, et son `Ctrl+Z` défairait les deux.
    pub fn geste_d_agent<R>(
        &mut self,
        f: impl FnOnce(&mut Store) -> Result<R, Refus>,
    ) -> Result<R, Refus> {
        if self.in_live_edit() {
            return Err(Refus::GesteEnCours);
        }
        let selection = (
            self.selected_image_ids.clone(),
            self.selected_annotation_ids.clone(),
            self.selected_folder_ids.clone(),
        );
        self.begin_live_edit();
        let resultat = f(self);
        if resultat.is_ok() {
            self.end_live_edit();
        } else {
            self.cancel_live_edit();
        }
        let (images, annotations, dossiers) = selection;
        self.selected_image_ids = images.into_iter().filter(|i| self.id_exists(i)).collect();
        self.selected_annotation_ids = annotations
            .into_iter()
            .filter(|a| self.id_exists(a))
            .collect();
        self.selected_folder_ids = dossiers.into_iter().filter(|d| self.id_exists(d)).collect();
        resultat
    }

    /// **Ouvre un tableau pour un agent** : l'onglet qui porte ce nom, ou un neuf s'il n'y en a
    /// pas — en un geste, sans changer celui que l'utilisateur regarde. Rend son identifiant, et
    /// s'il vient d'être créé. Le même nom rend le même onglet (AGENT-4) : un agent qui range son
    /// carnet n'en ouvre pas un par appel.
    pub fn ouvrir_un_tableau_pour_un_agent(&mut self, nom: &str) -> Result<(String, bool), Refus> {
        if let Some((id, _, _)) = self.onglets().find(|(_, n, _)| *n == nom) {
            return Ok((id.to_string(), false));
        }
        let id = self.geste_d_agent(|s| Ok(s.add_board(nom)))?;
        Ok((id, true))
    }

    /// **Le tableau tel qu'un agent le lit** : chaque photo et chaque annotation, avec sa boîte
    /// et son texte.
    pub fn decrire_pour_un_agent(&self, board_id: &str) -> Result<Vec<Decrit>, Refus> {
        let board = self
            .project
            .boards
            .iter()
            .find(|b| b.id == board_id)
            .ok_or_else(|| Refus::TableauInconnu(board_id.to_string()))?;
        let mut decrits = decrit::decrire_le_tableau(board, &self.project.domains);
        // Un texte se dit tel qu'on le voit (🐞 203) : sa hauteur montrée, posée par le bureau.
        let cadres = cadres::Cadres::de(board);
        for d in &mut decrits {
            match d.sorte {
                Sorte::Texte => d.boite = self.telle_que_montree(&d.id, d.boite),
                Sorte::Membrane => d.minimisee = cadres.reduit(&d.id),
                _ => {}
            }
        }
        Ok(decrits)
    }

    /// **Pose une annotation `dans` cette membrane** — ou là où sa naissance la met (MEMB-1) —, ou
    /// met à jour celle qui porte déjà son identifiant (AGENT-4). Ce que l'agent nomme l'emporte
    /// sur la géométrie (MEMB-8).
    pub fn poser_pour_un_agent(
        &mut self,
        board_id: &str,
        ann: Annotation,
        dans: Option<&str>,
    ) -> Result<(), Refus> {
        let id = ann.id().to_string();
        self.poser_une_annotation(board_id, ann, dans)?;
        self.rattacher(board_id, &id, dans)
    }

    /// La pose elle-même. Une mise à jour garde l'appartenance du nœud, et écrit son texte par
    /// [`Store::ecrire_le_texte`] : les flèches ancrées à un passage le suivent.
    fn poser_une_annotation(
        &mut self,
        board_id: &str,
        ann: Annotation,
        dans: Option<&str>,
    ) -> Result<(), Refus> {
        self.tableau_existe(board_id)?;
        let id = ann.id().to_string();
        let Some(ancienne) = self.project.annotation(board_id, &id).cloned() else {
            self.identifiant_libre(board_id, &id)?;
            self.faire_naitre_l_annotation(board_id, ann, accueil(dans));
            return Ok(());
        };
        if Sorte::de(&ancienne) != Sorte::de(&ann) {
            let est = Sorte::de(&ancienne).nom();
            return Err(Refus::AutreSorte { id, est });
        }
        // Le texte s'écrit d'abord, par la porte qui fait suivre les ancres des flèches ; le
        // reste du nœud est ensuite remplacé, son texte étant déjà le bon.
        if let Some(texte) = texte_porte(&ann) {
            self.ecrire_le_texte(board_id, &id, &texte);
        }
        let membrane = ancienne.membrane_id().map(str::to_string);
        self.update_annotation(board_id, &id, |a| {
            *a = ann;
            a.set_membrane_id(membrane);
            // Les domaines que l'humain y a mis restent (fiche 88) : le nœud neuf n'en dit rien.
            *a.domains_mut() = ancienne.domains().to_vec();
        });
        Ok(())
    }

    /// **Pose une photo `dans` cette membrane** — ou là où sa naissance la met —, ou met à jour
    /// celle qui porte déjà son identifiant (AGENT-4) ; ce que l'agent nomme l'emporte (MEMB-8).
    pub fn poser_une_photo_pour_un_agent(
        &mut self,
        board_id: &str,
        img: BoardImage,
        dans: Option<&str>,
    ) -> Result<(), Refus> {
        self.tableau_existe(board_id)?;
        let id = img.id.clone();
        if self.image(board_id, &id).is_none() {
            self.identifiant_libre(board_id, &id)?;
            self.faire_naitre_l_image(board_id, img, accueil(dans));
        } else {
            self.update_image(board_id, &id, |i| {
                let (membrane, domaines) = (i.membrane_id.take(), std::mem::take(&mut i.domains));
                *i = img;
                i.membrane_id = membrane;
                i.domains = domaines;
            });
        }
        self.rattacher(board_id, &id, dans)
    }

    /// **Écrit le texte d'un nœud** : le remplace, ou l'allonge — un document qu'un agent
    /// remplit au fil de sa recherche.
    pub fn ecrire_pour_un_agent(
        &mut self,
        board_id: &str,
        id: &str,
        texte: &str,
        ajouter: bool,
    ) -> Result<(), Refus> {
        let ancien = self.texte_du_noeud(board_id, id)?;
        let nouveau = if ajouter {
            format!("{ancien}{texte}")
        } else {
            texte.to_string()
        };
        self.ecrire_le_texte(board_id, id, &nouveau);
        Ok(())
    }

    /// **Change un passage d'un nœud, et rien d'autre** : ces mots-là, présents une seule fois, deviennent `texte`. Absents, ou
    /// présents deux fois, rien ne s'écrit : un numéro de ligne, lui, aurait visé à côté si un autre avait écrit entre-temps.
    pub fn remplacer_pour_un_agent(
        &mut self,
        board_id: &str,
        id: &str,
        passage: &str,
        texte: &str,
    ) -> Result<(), Refus> {
        let ancien = self.texte_du_noeud(board_id, id)?;
        let places: Vec<usize> = (ancien.char_indices())
            .filter(|(i, _)| !passage.is_empty() && ancien[*i..].starts_with(passage))
            .map(|(i, _)| i)
            .collect();
        let (noeud, passage_dit) = (id.to_string(), passage.to_string());
        let debut = match places[..] {
            [une] => une,
            [] => {
                return Err(Refus::PassageAbsent {
                    noeud,
                    passage: passage_dit,
                })
            }
            _ => {
                return Err(Refus::PassageRepete {
                    noeud,
                    fois: places.len(),
                })
            }
        };
        let fin = debut + passage.len();
        let nouveau = format!("{}{texte}{}", &ancien[..debut], &ancien[fin..]);
        self.ecrire_le_texte(board_id, id, &nouveau);
        Ok(())
    }

    /// **Tend une flèche** de `source` à `cible`, partie du passage cité de l'une et arrivée à
    /// celui de l'autre (AGENT-3) ; ou met à jour celle qui porte déjà cet identifiant, ou
    /// celle qui relie déjà ces bouts pour dire la même chose. Rend l'identifiant de la flèche.
    pub fn relier_pour_un_agent(
        &mut self,
        board_id: &str,
        lien: Lien<'_>,
    ) -> Result<String, Refus> {
        if lien.source == lien.cible {
            return Err(Refus::SurSoiMeme(lien.source.to_string()));
        }
        let (depart, arrivee) = (
            self.boite_d_un_noeud(board_id, lien.source)?,
            self.boite_d_un_noeud(board_id, lien.cible)?,
        );
        let source_sel = self.passage(board_id, lien.source, lien.passage_source)?;
        let cible_sel = self.passage(board_id, lien.cible, lien.passage_cible)?;
        let (d, a) = (depart.center(), arrivee.center());
        let mut fleche = Annotation::arrow(lien.id, d.x, d.y, a.x, a.y);
        if let Annotation::Arrow {
            source_id,
            target_id,
            source_text_sel,
            target_text_sel,
            predicate,
            text,
            ..
        } = &mut fleche
        {
            *source_id = Some(lien.source.to_string());
            *target_id = Some(lien.cible.to_string());
            *source_text_sel = source_sel;
            *target_text_sel = cible_sel;
            *predicate = lien.relation;
            *text = lien.texte.map(str::to_string);
        }
        // Ces bouts déjà reliés pour dire la même chose : l'agent reprend cette flèche plutôt que
        // d'en cacher une seconde dessous (fiche 149 § 2) — ce qu'il dit de neuf s'y écrit.
        if let Some(id) = crate::arrow::a_reprendre(self.annotations_du_tableau(board_id), &fleche)
        {
            let id = id.to_string();
            self.update_annotation(board_id, &id, |a| {
                if let Annotation::Arrow {
                    predicate, text, ..
                } = a
                {
                    *predicate = lien.relation.or(*predicate);
                    *text = lien.texte.map(str::to_string).or(text.take());
                }
            });
            return Ok(id);
        }
        self.poser_pour_un_agent(board_id, fleche, None)?;
        Ok(lien.id.to_string())
    }

    /// **Où poser le prochain nœud** : sous le contenu de la membrane `dans`, ou à droite de
    /// tout le tableau — pour qu'un agent qui ne dit pas où poser n'empile jamais un nœud sur
    /// un autre. Mesurée sur ce que l'œil voit (🐞 94) : c'est le coin de la **boîte vue** du
    /// nœud à poser, titre compris, qu'elle rend.
    pub fn place_pour_un_agent(
        &self,
        board_id: &str,
        dans: Option<&str>,
    ) -> Result<(f64, f64), Refus> {
        let reperes = self.reperes(board_id)?;
        let Some(m) = dans else {
            // Ce qu'une minimisée porte se voit dans sa boîte : sa place à lui n'en prend aucune dans le monde.
            let cadres = self.cadres(board_id)?;
            let tout = reperes
                .iter()
                .filter(|d| cadres.du_noeud(d.id).is_none())
                .map(|d| d.vue())
                .reduce(|a, b| a.union(b));
            return Ok(tout.map_or((0.0, 0.0), |b| (b.right() + ECART, b.top)));
        };
        let cadre = self.boite_d_un_noeud(board_id, m)?;
        let contenu = reperes
            .iter()
            .filter(|d| d.membrane == Some(m))
            .map(|d| d.boite)
            .reduce(|a, b| a.union(b));
        Ok(match contenu {
            Some(c) => (c.left, c.bottom() + ECART),
            // La marge de la membrane, une seule (fiche 315) : le titre se dessine au-dessus.
            None => (cadre.left + MARGE, cadre.top + MARGE),
        })
    }

    /// **La membrane grandit pour contenir `boite`**, avec la marge de ses bords — à faire
    /// *avant* d'y poser un nœud : il lui appartient alors dès sa naissance (MEMB-1).
    ///
    /// **MEMB-7 — et celle qui la contient grandit à son tour** (fiche 90), jusqu'à la première qui
    /// n'a pas à bouger. Sans elle, une membrane grandie débordait de la sienne : le nœud posé
    /// ensuite « sous le contenu » tombait dans la boîte d'une autre, et l'article « Eau » de
    /// Wikipédia, posé par les commandes, s'emboîtait sur huit niveaux au lieu de trois.
    pub fn agrandir_la_membrane_pour(
        &mut self,
        board_id: &str,
        membrane: &str,
        boite: Rect,
    ) -> Result<(), Refus> {
        self.boite_d_un_noeud(board_id, membrane)?;
        self.faire_grandir(board_id, membrane, boite);
        Ok(())
    }

    /// **La membrane grandit, et ses parentes avec** — sans refus : celle qui manque, en haut de
    /// la chaîne, n'est pas un contenant (une appartenance perdue), la chaîne s'arrête là. Seule
    /// la membrane demandée peut manquer pour de bon ([`Self::agrandir_la_membrane_pour`]) ; le
    /// groupement et le rangement la tiennent déjà.
    pub(crate) fn faire_grandir(&mut self, board_id: &str, membrane: &str, boite: Rect) {
        let (mut membrane, mut boite) = (membrane.to_string(), boite);
        // Un cycle de membranes ne doit pas exister ; s'il existait, il ne grandirait pas sans fin.
        let mut vues: Vec<String> = Vec::new();
        while !vues.contains(&membrane) {
            let Ok(cadre) = self.boite_d_un_noeud(board_id, &membrane) else {
                return;
            };
            // Une minimisée garde sa taille : c'est son contenu qui rapetisse (MEMB-1).
            if self.est_minimisee(board_id, &membrane) {
                return;
            }
            // La loi du cadre, une seule (GROUPER-1) : un écart autour, un titre au-dessus.
            let neuf = cadre.union(Self::cadre_autour(boite));
            if neuf == cadre {
                return;
            }
            self.update_annotation(board_id, &membrane, |a| {
                if let Annotation::Membrane {
                    x,
                    y,
                    width,
                    height,
                    ..
                } = a
                {
                    (*x, *y, *width, *height) = (neuf.left, neuf.top, neuf.width, neuf.height);
                }
            });
            let parente = self
                .project
                .annotation(board_id, &membrane)
                .and_then(Annotation::membrane_id)
                .map(str::to_string);
            vues.push(membrane);
            let Some(parente) = parente else {
                return;
            };
            (membrane, boite) = (parente, neuf);
        }
    }

    /// Un identifiant neuf ne doit être porté par rien d'autre, sur aucun tableau.
    fn identifiant_libre(&self, board_id: &str, id: &str) -> Result<(), Refus> {
        if let Some(a) = self.project.annotation(board_id, id) {
            let est = Sorte::de(a).nom();
            return Err(Refus::AutreSorte {
                id: id.to_string(),
                est,
            });
        }
        if self.image(board_id, id).is_some() {
            let est = Sorte::Photo.nom();
            return Err(Refus::AutreSorte {
                id: id.to_string(),
                est,
            });
        }
        if self.id_exists(id) {
            return Err(Refus::Pris(id.to_string()));
        }
        Ok(())
    }

    pub(super) fn tableau_existe(&self, board_id: &str) -> Result<(), Refus> {
        self.project
            .boards
            .iter()
            .any(|b| b.id == board_id)
            .then_some(())
            .ok_or_else(|| Refus::TableauInconnu(board_id.to_string()))
    }

    pub fn boite_d_un_noeud(&self, board_id: &str, id: &str) -> Result<Rect, Refus> {
        if let Some(i) = self.image(board_id, id) {
            return Ok(i.rect());
        }
        self.tableau_existe(board_id)?;
        self.project
            .annotation(board_id, id)
            .map(|a| self.telle_que_montree(id, a.bounds()))
            .ok_or_else(|| Refus::NoeudInconnu(id.to_string()))
    }

    /// La boîte `ecrite` du nœud `id`, à la hauteur qu'il montre (🐞 203).
    fn telle_que_montree(&self, id: &str, ecrite: Rect) -> Rect {
        let height = *self.hauteurs_montrees.get(id).unwrap_or(&ecrite.height);
        Rect { height, ..ecrite }
    }

    fn texte_du_noeud(&self, board_id: &str, id: &str) -> Result<String, Refus> {
        self.tableau_existe(board_id)?;
        match self.project.annotation(board_id, id) {
            Some(a) => Ok(a.own_text().unwrap_or_default()),
            None if self.id_exists(id) => Err(Refus::AutreSorte {
                id: id.to_string(),
                est: "photo",
            }),
            None => Err(Refus::NoeudInconnu(id.to_string())),
        }
    }

    /// Le passage cité, en ancre — ou rien s'il n'y en a pas (AGENT-3).
    fn passage(
        &self,
        board_id: &str,
        id: &str,
        cite: Option<&str>,
    ) -> Result<Option<TextSelection>, Refus> {
        let Some(cite) = cite.filter(|c| !c.trim().is_empty()) else {
            return Ok(None);
        };
        let texte = self.texte_du_noeud(board_id, id)?;
        let ancre: Option<TextAnchor> = texte
            .find(cite)
            .and_then(|debut| create_anchor(&texte, debut, debut + cite.len()));
        let ancre = ancre.ok_or_else(|| Refus::PassageAbsent {
            noeud: id.to_string(),
            passage: cite.to_string(),
        })?;
        Ok(Some(TextSelection::Anchors(vec![ancre])))
    }
}

#[cfg(test)]
mod passage_tests;
#[cfg(test)]
mod singe_tests;
#[cfg(test)]
mod tests;
