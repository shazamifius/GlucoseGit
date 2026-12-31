//! **L'ARBRE DES MEMBRANES** (fiche 235 ; la « Hiérarchie » de PureRef, PUREREF § 2) : ce que
//! contient chaque membrane, en liste indentée. Une lecture : rien n'entre dans le document.
//!
//! L'ordre est celui de la lecture — de haut en bas, puis de gauche à droite — et celui d'une
//! membrane dans sa mère ; une flèche n'y figure pas (elle se lit sur le canevas).

use super::Store;
use crate::geometry::Rect;
use crate::types::{Annotation, Board, NomsDesPhotos};
use std::collections::HashMap;

/// Ce qu'une ligne de l'arbre est.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SorteDeLigne {
    Membrane,
    Texte,
    Image,
    Dossier,
}

/// Une ligne de l'arbre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LigneArbre {
    pub id: String,
    pub sorte: SorteDeLigne,
    /// 0 à la racine du tableau, 1 dans une membrane de la racine, etc.
    pub profondeur: usize,
    /// Le titre d'une membrane, la première phrase d'un texte, le nom d'une image.
    pub libelle: String,
    /// Une membrane qui contient au moins un nœud.
    pub contient: bool,
}

/// Une profondeur qu'aucun document sain n'atteint : elle arrête une boucle de membranes
/// (A dans B dans A), que le modèle n'interdit pas dans un fichier abîmé.
pub(super) const PROFONDEUR_MAX: usize = 32;

impl Store {
    /// **L'arbre du tableau** `tableau`, dans l'ordre de lecture ; vide si le tableau n'existe pas.
    pub fn arbre(&self, tableau: &str, noms: &NomsDesPhotos) -> Vec<LigneArbre> {
        let suite = self.suite_de_lecture(tableau, None);
        let ligne = |(k, n): (usize, &NoeudLu<'_>)| LigneArbre {
            id: n.id.to_string(),
            sorte: n.sorte,
            profondeur: n.profondeur,
            libelle: n.libelle(noms),
            contient: (suite.get(k + 1)).is_some_and(|s| s.profondeur > n.profondeur),
        };
        suite.iter().enumerate().map(ligne).collect()
    }

    /// **La suite de lecture** : les nœuds de ce tableau, un par un, dans l'ordre de l'arbre — ce
    /// qu'une membrane contient juste après elle. `dans` une membrane, son contenu seul.
    ///
    /// Un parcours du tableau et un tri, quel que soit le nombre de membranes, et aucun libellé :
    /// une touche tenue la relit à chaque répétition (fiche 538).
    pub fn suite_de_lecture<'a>(
        &'a self,
        tableau: &str,
        dans: Option<&'a str>,
    ) -> Vec<NoeudLu<'a>> {
        let mut suite = Vec::new();
        if let Some(board) = self.project.boards.iter().find(|b| b.id == tableau) {
            enfants_de(&mut par_mere(board), dans, 0, &mut suite);
        }
        suite
    }
}

/// **Un nœud de la suite de lecture** ([`Store::suite_de_lecture`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoeudLu<'a> {
    pub id: &'a str,
    pub sorte: SorteDeLigne,
    /// Sa boîte, à sa place vraie.
    pub boite: Rect,
    profondeur: usize,
    /// Ce qui le nomme, tel que le document le porte.
    ecrit: &'a str,
}

impl NoeudLu<'_> {
    fn libelle(&self, noms: &NomsDesPhotos) -> String {
        match self.sorte {
            SorteDeLigne::Texte => en_clair(self.ecrit),
            SorteDeLigne::Membrane => self.ecrit.trim().to_string(),
            SorteDeLigne::Image => noms.de_la_cle(self.ecrit).unwrap_or(self.ecrit).to_string(),
            SorteDeLigne::Dossier => self.ecrit.to_string(),
        }
    }
}

/// **La première phrase d'un texte, sans les marques du Markdown** : « # Titre » se lit « Titre »,
/// une puce ou du gras ne s'y voient pas. La liste n'a pas le dessin riche des nœuds.
fn en_clair(texte: &str) -> String {
    let ligne = texte
        .lines()
        .map(|l| l.trim_start_matches(['#', '*', '-', '>', ' ', '\t']))
        .find(|l| !l.trim().is_empty())
        .unwrap_or("");
    let propre = ligne.replace("**", "").replace("__", "").replace('`', "");
    crate::recherche::premiere_phrase(&propre)
        .unwrap_or_default()
        .to_string()
}

/// Les nœuds d'un tableau, par la membrane qui les contient — la racine quand `None` —, sans ordre.
type ParMere<'a> = HashMap<Option<&'a str>, Vec<NoeudLu<'a>>>;

fn par_mere(board: &Board) -> ParMere<'_> {
    let lu = |id, sorte, boite, ecrit| NoeudLu {
        id,
        sorte,
        boite,
        profondeur: 0,
        ecrit,
    };
    let annotations = board.annotations.iter().filter_map(|a| {
        let (sorte, ecrit) = match a {
            Annotation::Membrane { text, .. } => {
                (SorteDeLigne::Membrane, text.as_deref().unwrap_or_default())
            }
            Annotation::Text { text, .. } | Annotation::Sticky { text, .. } => {
                (SorteDeLigne::Texte, text.as_str())
            }
            Annotation::Arrow { .. } => return None,
        };
        Some((a.membrane_id(), lu(a.id(), sorte, a.bounds(), ecrit)))
    });
    let images = board.images.iter().map(|i| {
        let ecrit = i.src.as_deref().unwrap_or(i.id.as_str());
        let n = lu(i.id.as_str(), SorteDeLigne::Image, i.rect(), ecrit);
        (i.membrane_id.as_deref(), n)
    });
    let dossiers = board.folders.iter().map(|d| {
        let n = lu(
            d.id.as_str(),
            SorteDeLigne::Dossier,
            d.rect(),
            d.name.as_str(),
        );
        (None, n)
    });
    let mut par_mere = ParMere::new();
    for (mere, n) in annotations.chain(images).chain(dossiers) {
        par_mere.entry(mere).or_default().push(n);
    }
    par_mere
}

/// Pose à la suite ce que `mere` contient, chaque membrane suivie de son contenu. Le contenu d'une
/// membrane **se prend** : une boucle, ou deux membranes de même nom, ne le lisent qu'une fois.
fn enfants_de<'a>(
    par_mere: &mut ParMere<'a>,
    mere: Option<&'a str>,
    profondeur: usize,
    suite: &mut Vec<NoeudLu<'a>>,
) {
    let Some(mut noeuds) = par_mere.remove(&mere) else {
        return;
    };
    noeuds.sort_by(|a, b| {
        (a.boite.top.total_cmp(&b.boite.top))
            .then(a.boite.left.total_cmp(&b.boite.left))
            .then_with(|| a.id.cmp(b.id))
    });
    for n in noeuds {
        suite.push(NoeudLu { profondeur, ..n });
        if n.sorte == SorteDeLigne::Membrane && profondeur < PROFONDEUR_MAX {
            enfants_de(par_mere, Some(n.id), profondeur + 1, suite);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::BoardImage;

    fn membrane(id: &str, x: f64, y: f64, dans: Option<&str>) -> Annotation {
        Annotation::Membrane {
            id: id.into(),
            x,
            y,
            width: 400.0,
            height: 400.0,
            color: None,
            text: Some(format!("titre {id}")),
            mode: Default::default(),
            curtains: Vec::new(),
            membrane_id: dans.map(Into::into),
            domains: Vec::new(),
            mirror_of: None,
            temporal_anchor: None,
            reserve: Default::default(),
        }
    }

    fn texte_dans(id: &str, x: f64, y: f64, dans: Option<&str>) -> Annotation {
        let mut a = Annotation::text(id, x, y, format!("Phrase {id}. Suite."));
        if let Annotation::Text { membrane_id, .. } = &mut a {
            *membrane_id = dans.map(Into::into);
        }
        a
    }

    fn store(annotations: Vec<Annotation>) -> (Store, String) {
        let mut s = Store::new("arbre");
        let b = s.project.active_board_id.clone();
        let board = s.project.boards.iter_mut().find(|x| x.id == b).unwrap();
        board.annotations = annotations;
        (s, b)
    }

    fn ids(l: &[LigneArbre]) -> Vec<(&str, usize)> {
        l.iter().map(|x| (x.id.as_str(), x.profondeur)).collect()
    }

    #[test]
    fn le_contenu_suit_sa_membrane_dans_l_ordre_de_lecture() {
        let (s, b) = store(vec![
            texte_dans("t-bas", 0.0, 900.0, None),
            texte_dans("t-dedans-droite", 300.0, 10.0, Some("m")),
            membrane("m", 0.0, 500.0, None),
            texte_dans("t-dedans-gauche", 10.0, 10.0, Some("m")),
            texte_dans("t-haut", 0.0, 0.0, None),
        ]);
        let l = s.arbre(&b, &Default::default());
        assert_eq!(
            ids(&l),
            vec![
                ("t-haut", 0),
                ("m", 0),
                ("t-dedans-gauche", 1),
                ("t-dedans-droite", 1),
                ("t-bas", 0),
            ]
        );
        assert!(l[1].contient && !l[0].contient);
        assert_eq!(l[0].libelle, "Phrase t-haut.");
        assert_eq!(l[1].libelle, "titre m");
    }

    #[test]
    fn une_membrane_dans_une_membrane_s_indente_encore() {
        let (s, b) = store(vec![
            membrane("a", 0.0, 0.0, None),
            membrane("b", 10.0, 10.0, Some("a")),
            texte_dans("t", 20.0, 20.0, Some("b")),
        ]);
        assert_eq!(
            ids(&s.arbre(&b, &Default::default())),
            vec![("a", 0), ("b", 1), ("t", 2)]
        );
    }

    #[test]
    fn une_boucle_de_membranes_ne_tourne_pas_sans_fin() {
        let (s, b) = store(vec![
            membrane("a", 0.0, 0.0, Some("b")),
            membrane("b", 10.0, 10.0, Some("a")),
        ]);
        // Aucune des deux n'est à la racine : l'arbre n'a rien à montrer, et il rend la main.
        assert!(s.arbre(&b, &Default::default()).is_empty());
        // Une membrane qui se contient elle-même n'est lue qu'une fois.
        let (s, b) = store(vec![membrane("a", 0.0, 0.0, Some("a")), {
            texte_dans("t", 0.0, 0.0, None)
        }]);
        assert_eq!(ids(&s.arbre(&b, &Default::default())), vec![("t", 0)]);
    }

    #[test]
    fn une_image_se_nomme_par_son_fichier_et_une_fleche_n_y_est_pas() {
        let (mut s, b) = store(vec![Annotation::arrow("f", 0.0, 0.0, 5.0, 5.0)]);
        let mut im = BoardImage::new("img-1", 0.0, 0.0, 10.0, 10.0);
        im.src = Some("/home/x/chat.png".into());
        s.add_image(&b, im);
        let l = s.arbre(&b, &Default::default());
        assert_eq!(ids(&l), vec![("img-1", 0)]);
        assert_eq!(l[0].libelle, "chat.png");
        assert_eq!(l[0].sorte, SorteDeLigne::Image);
    }

    #[test]
    fn deux_noeuds_de_meme_nom_ne_font_pas_tourner_la_lecture() {
        // Un fichier abîmé peut porter deux nœuds de même identifiant, dont l'un est dans l'autre.
        let (s, b) = store(vec![
            membrane("a", 0.0, 0.0, None),
            membrane("a", 10.0, 10.0, Some("a")),
        ]);
        assert_eq!(s.arbre(&b, &Default::default()).len(), 2);
    }

    #[test]
    fn le_markdown_d_un_texte_se_lit_en_clair() {
        assert_eq!(en_clair("# Premier texte. Suite"), "Premier texte.");
        assert_eq!(en_clair("\n\n- **gras** et `code`. Fin"), "gras et code.");
        assert_eq!(en_clair("   \n"), "");
    }

    #[test]
    fn un_tableau_inconnu_n_a_pas_d_arbre() {
        let (s, _) = store(vec![]);
        assert!(s.arbre("nulle-part", &Default::default()).is_empty());
    }

    /// **Une membrane vide ne « contient » rien**, où qu'elle soit dans la liste ; et la descente
    /// s'arrête à la profondeur maximale : la plus profonde ligne montrée est à `PROFONDEUR_MAX`.
    #[test]
    fn une_membrane_vide_ne_contient_rien_et_la_descente_a_une_borne() {
        let (s, b) = store(vec![
            membrane("vide-0", 0.0, 0.0, None),
            texte_dans("t", 0.0, 100.0, None),
            membrane("vide-2", 0.0, 200.0, None),
        ]);
        let l = s.arbre(&b, &Default::default());
        assert_eq!(l.len(), 3);
        assert!(l.iter().all(|x| !x.contient), "aucune ne contient : {l:?}");

        let mut chaine = vec![membrane("n0", 0.0, 0.0, None)];
        for k in 1..40 {
            let parent = format!("n{}", k - 1);
            chaine.push(membrane(&format!("n{k}"), 0.0, 0.0, Some(&parent)));
        }
        let (s, b) = store(chaine);
        let l = s.arbre(&b, &Default::default());
        let plus_profonde = l.iter().map(|x| x.profondeur).max().unwrap_or(0);
        assert_eq!(plus_profonde, PROFONDEUR_MAX);
        assert_eq!(l.len(), PROFONDEUR_MAX + 1);
    }
}
