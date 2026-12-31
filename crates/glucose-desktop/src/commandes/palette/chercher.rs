//! **Chercher dans le document** (`Ctrl+F`, fiche 89) : la palette, dont les rangées sont les nœuds
//! que [`glucose_core::recherche::chercher`] trouve. Entrée y va : l'onglet qui le porte, le nœud
//! choisi, la caméra qui vole jusqu'à lui. `F3` va au résultat suivant sans rouvrir la palette, et
//! `Maj+F3` au précédent ; au doigt, « Chercher… » au menu du vide. Ce qui ne répond qu'à peu près vient sous les résultats
//! exacts, sous son titre (fiche 688).
//!
//! # Les fonctions aussi (fiche 666)
//!
//! Qui cherche « recadrer » ne sait pas qu'il y a deux fenêtres. Sous les textes, la recherche nomme donc les fonctions dont un
//! mot commence par ce qu'on écrit. **Sous** les textes : `Ctrl+F`, un mot, Entrée va toujours au premier texte.
//!
//! # TROUVE-2 — aller à un résultat ne change pas le document
//!
//! On change d'onglet, on choisit le nœud, on vole : ni le journal ni le fichier n'en savent rien.
//! Un `Ctrl+Z` après une recherche défait le dernier geste, pas le voyage.

use super::{rang_de, trouvees_pour, But, Etat};
use crate::app::GlucoseApp;
use crate::commandes::dire::{majuscule, selon_la_main};
use crate::commandes::Commande;
use crate::interactions::temps::vu;
use crate::ui::question::{Famille, Precision, Reponse};
use glucose_core::recherche::{eclats, passage_du, Genre, Index, Trouve};
use glucose_core::store::agents::Sorte;
use glucose_core::text::plain_text;
use std::time::{Duration, Instant};

pub(super) mod rails;

/// Ce que l'index lit d'un coup, à chaque image : le reste de ses dix millisecondes est au dessin.
const UN_MORCEAU: Duration = Duration::from_millis(5);

/// **L'index de la recherche, et ce qu'il lit** : le document, et sa version.
#[derive(Default)]
pub struct IndexTenu {
    de: (String, u64),
    index: Index,
    /// Il est lu en entier : on peut y chercher.
    lu: bool,
}

impl IndexTenu {
    /// L'index, s'il est lu en entier.
    pub fn lu(&self) -> Option<&Index> {
        self.lu.then_some(&self.index)
    }
}

/// **La dernière rangée allume tous les résultats** (ALLUME-1) ; `Maj+Entrée` aussi.
pub(super) const TOUS_LES_ALLUMER: Reponse = Reponse::Oui;

/// **Combien de résultats s'allumeraient** : ceux qui portent les mots à la lettre, dès qu'il y en a deux —
/// un seul, Entrée y va.
pub(super) fn a_allumer(etat: &Etat) -> Option<usize> {
    if etat.but != super::But::Chercher {
        return None;
    }
    let exacts = etat.trouves.iter().take_while(|t| !t.a_peu_pres());
    Some(exacts.filter(|t| s_allume(t)).count()).filter(|n| *n > 1)
}

/// La rangée elle-même.
pub(super) fn rangee_a_allumer(etat: &Etat) -> Option<(String, Reponse)> {
    let touche = selon_la_main("   Maj+Entrée", "");
    a_allumer(etat).map(|n| (format!("Allumer les {n}{touche}"), TOUS_LES_ALLUMER))
}

/// Un nœud s'allume ; un tableau et un dossier, trouvés par leur nom, n'ont rien qui pâlisse.
pub(crate) fn s_allume(t: &Trouve) -> bool {
    matches!(t.genre, Genre::Noeud(_))
}

/// Ce que la palette dit tant qu'on n'a rien écrit.
pub(super) const AIDE: &str = selon_la_main(
    "Textes, post-it, membranes, photos, tableaux… Entrée y va ; F3 va au suivant.",
    "Textes, post-it, membranes, photos, tableaux… Touche un résultat pour y aller.",
);

const Y_ALLER: &str = selon_la_main(
    "Entrée va au premier en évidence ; F3 au suivant.",
    "Touche celui où aller.",
);

/// Combien de fonctions la recherche nomme : elles aident, elles ne prennent pas la place des textes. La palette les a toutes.
const FONCTIONS: usize = 3;
/// La rangée qui mène à la palette, tant qu'on n'a rien écrit.
const TOUTES: &str = "Toutes les fonctions…";

/// La même chose sans une touche à presser : la bande étroite de l'interface neuve se prend au doigt (fiche 708).
pub(super) fn compte_au_doigt(etat: &Etat) -> String {
    let vide = etat.filtre.trim().is_empty();
    match etat.trouves.len() {
        _ if vide => "Tes textes, tes photos, et ce que Glucose sait faire.".to_string(),
        1 => "1 résultat".to_string(),
        n if n > 1 => format!("{n} résultats"),
        _ => compte(etat),
    }
}

/// **Ce que la palette dit de ses résultats.**
pub(super) fn compte(etat: &Etat) -> String {
    match (etat.filtre.trim().is_empty(), etat.trouves.len()) {
        (true, _) => AIDE.to_string(),
        (false, 0) if !etat.fonctions.is_empty() => {
            format!(
                "Aucun texte ne dit « {} » ; Glucose, lui, sait faire :",
                etat.filtre.trim()
            )
        }
        (false, 0) if etat.lit => "Je lis le document…".into(),
        (false, 0) => format!("Aucun résultat pour « {} ».", etat.filtre.trim()),
        (false, 1) => selon_la_main(
            "1 résultat. Entrée y va.",
            "1 résultat. Touche-le pour y aller.",
        )
        .into(),
        (false, n) => format!("{n} résultats. {Y_ALLER}"),
    }
}

/// Le nom d'une IA tel qu'une personne le lit : une commande n'a pas de nom, et celui d'un programme est un mot de machine.
fn nom_d_une_ia(nom: &str) -> &str {
    match nom {
        crate::agents::LE_TERMINAL => "Une IA",
        "claude-code" => "Claude Code",
        _ => nom,
    }
}

impl GlucoseApp {
    /// **Ce que cette recherche trouve dans le document tel qu'on le voit** — le passé, quand la
    /// Time Machine le montre (🐞 31 : on cherche des yeux) —, par l'index : refait si ce qu'on
    /// voit a changé depuis, gardé sinon.
    pub(crate) fn chercher_dans_le_document(&mut self, requete: &str) -> Vec<Trouve> {
        self.tenir_l_index_de_recherche();
        self.ui.index_de_recherche.index.chercher(requete)
    }

    /// **Les fonctions que ces mots nomment**, parmi celles qui s'appliquent maintenant : un de leurs mots commence par eux. Une
    /// lettre seule ne nomme rien ; rien d'écrit, le chemin de la palette.
    pub(super) fn fonctions_a_dire(&self, requete: &str) -> Vec<Commande> {
        let mot = requete.trim();
        if mot.is_empty() {
            return vec![Commande::Palette];
        }
        if mot.chars().count() < 2 {
            return Vec::new();
        }
        let mut v = trouvees_pour(mot, But::Lancer, &|c| self.s_applique(c));
        v.retain(|c| {
            let rang = rang_de(mot, &c.nom(), &c.id());
            *c != Commande::Chercher && rang.is_some_and(|r| r < 2)
        });
        v.truncate(FONCTIONS);
        v
    }

    /// Leurs rangées, sous les textes : le nom, la touche, et « Fonction ».
    pub(super) fn poser_les_fonctions(
        &self,
        etat: &Etat,
        rangees: &mut Vec<(String, Reponse)>,
        precisions: &mut Vec<(Reponse, Precision)>,
    ) {
        for (i, &c) in etat.fonctions.iter().enumerate() {
            let reponse = Reponse::De(Famille::Fonction, i);
            if c == Commande::Palette {
                rangees.push((TOUTES.into(), reponse));
                continue;
            }
            let nom = self.libelle(c);
            let precision = Precision {
                texte: "Fonction".into(),
                introuvable: false,
                eclats: eclats(&nom, &etat.filtre),
                rails: Vec::new(),
                groupe: None,
                dessous: self.ui.neuve.is_some(),
                tuile: None,
            };
            rangees.push((nom, reponse));
            precisions.push((reponse, precision));
        }
    }

    /// Refait l'index d'un coup si ce qu'on voit a changé depuis : dans le même document, il ne relit que les textes changés.
    pub(crate) fn tenir_l_index_de_recherche(&mut self) {
        self.avancer_l_index(|| true);
    }

    /// **Un morceau de l'index**, le temps d'une image : la palette s'ouvre et s'écrit pendant qu'un grand document se lit. Vrai :
    /// il est lu.
    pub(crate) fn lire_un_morceau(&mut self) -> bool {
        let depart = Instant::now();
        self.avancer_l_index(|| depart.elapsed() < UN_MORCEAU)
    }

    fn avancer_l_index(&mut self, encore: impl FnMut() -> bool) -> bool {
        let store = vu(&self.store, &self.disque.voyage);
        let cle = (store.identite.clone(), store.version);
        let tenu = &mut self.ui.index_de_recherche;
        if tenu.de.0 != cle.0 {
            *tenu = IndexTenu::default();
        }
        if tenu.de != cle {
            tenu.index.recommencer();
            (tenu.de, tenu.lu) = (cle, false);
        }
        tenu.lu = tenu.lu || tenu.index.avancer(store, encore);
        tenu.lu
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
        let neuve = self.ui.neuve.is_some();
        let texte = match store.nom_de_l_onglet(&t.tableau) {
            _ if neuve => self.qui_et_quand(t),
            Some(nom) if plusieurs && t.genre != Genre::Tableau => format!("{genre}, {nom}"),
            _ => genre.to_string(),
        };
        let eclats = t.eclats(&phrase, requete);
        let precision = Precision {
            texte,
            introuvable: false,
            eclats,
            rails: Vec::new(),
            groupe: None,
            dessous: neuve,
            tuile: None,
        };
        (phrase, precision)
    }

    /// **Qui l'a écrit, et quand** (fiche 708), sous la phrase ; ce qu'est le nœud s'il n'est pas un texte, et son tableau si ce
    /// n'est pas celui qu'on regarde.
    fn qui_et_quand(&self, t: &Trouve) -> String {
        let store = self.vu();
        let mut dits = Vec::new();
        if t.genre != Genre::Noeud(Sorte::Texte) {
            dits.push(majuscule(t.genre.nom()));
        }
        let mains = store.journal.provenances.get(&t.tableau);
        let p = (t.id.as_ref()).and_then(|id| mains?.get(id));
        if let Some(p) = p {
            let qui = match p.derniere_main() {
                Some(a) if a.agent => nom_d_une_ia(&a.nom),
                Some(a) if !self.est_moi(a) => a.nom.as_str(),
                _ => "Toi",
            };
            let maintenant = crate::boite_noire::sondes::maintenant_ms() as i64;
            let quand = crate::dock::temps::il_y_a(maintenant, p.le);
            dits.push(format!("{qui}, {quand}"));
        }
        if let Some(nom) = store.nom_de_l_onglet(&t.tableau) {
            let ailleurs = t.tableau != store.active_board_id() && t.genre != Genre::Tableau;
            dits.extend(ailleurs.then(|| format!("dans « {nom} »")));
        }
        dits.join(" · ")
    }

    /// **Va à ce résultat**, et s'en souvient pour `F3` (TROUVE-2).
    pub(crate) fn aller_au_resultat(&mut self, requete: &str, trouves: &[Trouve], rang: usize) {
        let Some(t) = trouves.get(rang) else {
            return;
        };
        self.ui.derniere_recherche = Some((requete.to_string(), rang));
        // Son tableau, même rangé dans un dossier : la pile des dossiers se refait. Un tableau qui
        // n'existe plus n'emmène nulle part.
        if self.vu().active_board_id() != t.tableau && !self.regarder_le_tableau(&t.tableau) {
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
