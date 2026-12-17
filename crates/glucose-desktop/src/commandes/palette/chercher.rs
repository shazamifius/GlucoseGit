//! **Chercher dans le document** (`Ctrl+F`, fiche 89) : la palette, dont les rangées sont les nœuds
//! que [`glucose_core::recherche::chercher`] trouve. Entrée y va : l'onglet qui le porte, le nœud
//! choisi, la caméra qui vole jusqu'à lui. `F3` va au résultat suivant sans rouvrir la palette, et
//! `Maj+F3` au précédent ; au doigt, « Chercher… » au menu du vide.
//!
//! # TROUVE-2 — aller à un résultat ne change pas le document
//!
//! On change d'onglet, on choisit le nœud, on vole : ni le journal ni le fichier n'en savent rien.
//! Un `Ctrl+Z` après une recherche défait le dernier geste, pas le voyage.

use super::Etat;
use crate::app::GlucoseApp;
use crate::interactions::temps::vu;
use crate::ui::question::{Precision, Rail, Reponse};
use glucose_core::recherche::{eclats, la_membrane, passage_du, Genre, Index, Trouve};
use glucose_core::store::agents::Sorte;
use glucose_core::text::plain_text;

/// Ce que la palette dit tant qu'on n'a rien écrit.
pub(super) const AIDE: &str =
    "Textes, post-it, membranes, photos, tableaux… Entrée y va ; F3 va au suivant.";

/// **Ce que la palette dit de ses résultats.**
pub(super) fn compte(etat: &Etat) -> String {
    match (etat.filtre.trim().is_empty(), etat.trouves.len()) {
        (true, _) => AIDE.to_string(),
        (false, 0) => format!("Aucun résultat pour « {} ».", etat.filtre.trim()),
        (false, 1) => "1 résultat. Entrée y va.".to_string(),
        (false, n) => format!("{n} résultats. Entrée va au premier en évidence ; F3 au suivant."),
    }
}

impl GlucoseApp {
    /// **Ce que cette recherche trouve dans le document tel qu'on le voit** — le passé, quand la
    /// Time Machine le montre (🐞 31 : on cherche des yeux) —, par l'index : refait si ce qu'on
    /// voit a changé depuis, gardé sinon.
    pub(crate) fn chercher_dans_le_document(&mut self, requete: &str) -> Vec<Trouve> {
        let store = vu(&self.store, &self.disque.voyage);
        let cle = (store.identite.clone(), store.version);
        let a_jour = matches!(&self.ui.index_de_recherche, Some((c, _)) if *c == cle);
        if !a_jour {
            let index = Index::du(&store.project);
            self.ui.index_de_recherche = Some((cle, index));
        }
        match &self.ui.index_de_recherche {
            Some((_, index)) => index.chercher(requete),
            None => Vec::new(),
        }
    }

    /// **Les rails de la page** (fiche 270) : pour chaque rangée montrée, ses membranes, avec la
    /// couleur de chacune ; un rail commence là où la rangée d'avant n'est pas dans la même
    /// membrane, et finit là où celle d'après n'y est plus.
    pub(super) fn poser_les_rails(
        &self,
        trouves: &[Trouve],
        debut: usize,
        precisions: &mut [(Reponse, Precision)],
    ) {
        let t = self.renderer.theme.text_muted;
        let repli = |c: f32| (c * 255.0).round() as u8;
        let repli = (repli(t.red()), repli(t.green()), repli(t.blue()));
        let couleur = |tableau: &str, id: &str| {
            let (propre, _) = la_membrane(&self.vu().project, tableau, id);
            propre
                .as_deref()
                .and_then(crate::renderer::parse_hex_rgb)
                .unwrap_or(repli)
        };
        let meme = |a: Option<&Trouve>, b: &Trouve, k: usize| {
            a.is_some_and(|a| a.tableau == b.tableau && a.membranes.get(k) == b.membranes.get(k))
        };
        for (reponse, precision) in precisions.iter_mut() {
            let Reponse::Choix(i) = reponse else { continue };
            let Some(t) = trouves.get(*i) else { continue };
            // Hors de la page, le voisin n'est pas montré : le rail s'arrête à son bord.
            let avant = i
                .checked_sub(1)
                .filter(|j| *j >= debut)
                .map(|j| &trouves[j]);
            let apres = trouves
                .get(*i + 1)
                .filter(|_| *i + 1 < debut + crate::persist::documents::MONTRES);
            // Son nom, une fois : à la première rangée de la page où sa membrane la plus proche paraît.
            if let Some(proche) = t
                .membranes
                .last()
                .filter(|m| Some(m.as_str()) != t.id.as_deref())
            {
                if !meme(avant, t, t.membranes.len() - 1) {
                    if let Some(nom) = self.nom_de_membrane(&t.tableau, proche) {
                        precision.texte = format!("« {nom} » · {}", precision.texte);
                    }
                }
            }
            precision.rails = t
                .membranes
                .iter()
                .enumerate()
                .map(|(k, m)| Rail {
                    couleur: couleur(&t.tableau, m),
                    commence: !meme(avant, t, k),
                    finit: !meme(apres, t, k),
                    vide: false,
                })
                .collect();
        }
        // Toutes les rangées réservent la même largeur : les noms s'alignent d'une rangée à l'autre.
        let profondeur = (precisions.iter())
            .map(|p| p.1.rails.len())
            .max()
            .unwrap_or(0);
        for (_, precision) in precisions.iter_mut() {
            precision.rails.resize(
                profondeur,
                Rail {
                    couleur: repli,
                    commence: false,
                    finit: false,
                    vide: true,
                },
            );
        }
    }

    /// Le titre d'une membrane, en texte simple.
    fn nom_de_membrane(&self, tableau: &str, id: &str) -> Option<String> {
        let titre = la_membrane(&self.vu().project, tableau, id).1?;
        Some(plain_text(&titre).trim().to_string()).filter(|n| !n.is_empty())
    }

    /// **Une rangée de la recherche** : la phrase trouvée telle qu'on la lit (sans les signes du
    /// Markdown), et sa précision — ce qu'est le nœud, son onglet quand le document
    /// en a plusieurs, et où les mots cherchés s'y lisent (fiche 196).
    pub(super) fn dire_le_trouve(&self, t: &Trouve, requete: &str) -> (String, Precision) {
        let store = self.vu();
        let passage = plain_text(&passage_du(&store.project, t, requete));
        let phrase = passage.trim().to_string();
        let genre = t.genre.nom();
        // L'onglet qui le porte : un tableau rangé dans un dossier se dit par son onglet racine.
        let plusieurs = store.onglets().nth(1).is_some();
        let texte = match store.nom_de_l_onglet(&t.tableau) {
            Some(nom) if plusieurs && t.genre != Genre::Tableau => format!("{genre}, {nom}"),
            _ => genre.to_string(),
        };
        let eclats = eclats(&phrase, requete);
        let precision = Precision {
            texte,
            introuvable: false,
            eclats,
            rails: Vec::new(),
        };
        (phrase, precision)
    }

    /// **Va à ce résultat**, et s'en souvient pour `F3` (TROUVE-2).
    pub(crate) fn aller_au_resultat(&mut self, requete: &str, trouves: &[Trouve], rang: usize) {
        let Some(t) = trouves.get(rang) else {
            return;
        };
        self.ui.derniere_recherche = Some((requete.to_string(), rang));
        // Son tableau, même rangé dans un dossier : la pile des dossiers se refait. Un tableau qui
        // n'existe plus n'emmène nulle part.
        if self.store.project.active_board_id != t.tableau
            && self
                .store
                .try_set_active_board_id(t.tableau.clone())
                .is_err()
        {
            return;
        }
        // L'onglet a pu changer, la sélection va changer : l'image suivante les montre.
        self.sonder();
        let Some(id) = &t.id else {
            return;
        };
        // Dans le passé, on y va des yeux : la sélection est celle du présent, qu'on ne voit pas.
        if self.disque.voyage.is_some() {
            self.voler_vers_le_noeud(id);
            return;
        }
        self.store.clear_selection();
        match t.genre {
            Genre::Noeud(Sorte::Photo) => self.store.select_image(id.clone(), false),
            Genre::Dossier => self.store.select_folder(id.clone(), false),
            _ => self.store.select_annotation(id.clone(), false),
        }
        self.voler_vers_le_noeud(id);
    }

    /// **Le résultat suivant (`pas` = 1) ou précédent (-1)** de la dernière recherche, cherchée à
    /// nouveau dans le document tel qu'il est. Sans recherche, ou plus rien à trouver : la palette
    /// s'ouvre.
    pub(crate) fn resultat_voisin(&mut self, pas: isize) {
        let Some((requete, rang)) = self.ui.derniere_recherche.clone() else {
            self.ouvrir_la_palette(super::But::Chercher);
            return;
        };
        let trouves = self.chercher_dans_le_document(&requete);
        if trouves.is_empty() {
            self.ouvrir_la_palette(super::But::Chercher);
            return;
        }
        let n = trouves.len() as isize;
        let suivant = (rang as isize + pas).rem_euclid(n) as usize;
        self.aller_au_resultat(&requete, &trouves, suivant);
    }
}

#[cfg(test)]
mod tests;
