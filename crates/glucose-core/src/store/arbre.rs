//! **L'ARBRE DES MEMBRANES** (fiche 235 ; la « Hiérarchie » de PureRef, PUREREF § 2) : ce que
//! contient chaque membrane, en liste indentée. Une lecture : rien n'entre dans le document.
//!
//! L'ordre est celui de la lecture — de haut en bas, puis de gauche à droite — et celui d'une
//! membrane dans sa mère ; une flèche n'y figure pas (elle se lit sur le canevas).

use super::Store;
use crate::types::{Annotation, Board};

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
const PROFONDEUR_MAX: usize = 32;

impl Store {
    /// **L'arbre du tableau** `tableau`, dans l'ordre de lecture ; vide si le tableau n'existe pas.
    pub fn arbre(&self, tableau: &str) -> Vec<LigneArbre> {
        let Some(board) = self.project.boards.iter().find(|b| b.id == tableau) else {
            return Vec::new();
        };
        let mut lignes = Vec::new();
        let mut vues = std::collections::HashSet::new();
        enfants_de(board, None, 0, &mut vues, &mut lignes);
        lignes
    }
}

struct Noeud {
    id: String,
    sorte: SorteDeLigne,
    haut: f64,
    gauche: f64,
    libelle: String,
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

/// Les nœuds que `mere` contient directement (la racine quand `None`), sans ordre.
fn noeuds_de(board: &Board, mere: Option<&str>) -> Vec<Noeud> {
    let mut noeuds: Vec<Noeud> = Vec::new();
    for a in board.annotations.iter().filter(|a| a.membrane_id() == mere) {
        let (sorte, libelle) = match a {
            Annotation::Membrane { text, .. } => (
                SorteDeLigne::Membrane,
                text.clone().unwrap_or_default().trim().to_string(),
            ),
            Annotation::Text { text, .. } | Annotation::Sticky { text, .. } => {
                (SorteDeLigne::Texte, en_clair(text))
            }
            Annotation::Arrow { .. } => continue,
        };
        let r = a.bounds();
        noeuds.push(Noeud {
            id: a.id().to_string(),
            sorte,
            haut: r.top,
            gauche: r.left,
            libelle,
        });
    }
    for i in board
        .images
        .iter()
        .filter(|i| i.membrane_id.as_deref() == mere)
    {
        let nom = i.src.as_deref().and_then(|s| s.rsplit(['/', '\\']).next());
        noeuds.push(Noeud {
            id: i.id.clone(),
            sorte: SorteDeLigne::Image,
            haut: i.rect().top,
            gauche: i.rect().left,
            libelle: nom.unwrap_or(i.id.as_str()).to_string(),
        });
    }
    if mere.is_none() {
        for d in &board.folders {
            noeuds.push(Noeud {
                id: d.id.clone(),
                sorte: SorteDeLigne::Dossier,
                haut: d.y,
                gauche: d.x,
                libelle: d.name.clone(),
            });
        }
    }
    noeuds
}

fn enfants_de(
    board: &Board,
    mere: Option<&str>,
    profondeur: usize,
    vues: &mut std::collections::HashSet<String>,
    lignes: &mut Vec<LigneArbre>,
) {
    let mut noeuds = noeuds_de(board, mere);
    noeuds.sort_by(|a, b| {
        a.haut
            .total_cmp(&b.haut)
            .then(a.gauche.total_cmp(&b.gauche))
            .then_with(|| a.id.cmp(&b.id))
    });
    for n in noeuds {
        let rang = lignes.len();
        let membrane = n.sorte == SorteDeLigne::Membrane;
        lignes.push(LigneArbre {
            id: n.id.clone(),
            sorte: n.sorte,
            profondeur,
            libelle: n.libelle,
            contient: false,
        });
        if membrane && profondeur < PROFONDEUR_MAX && vues.insert(n.id.clone()) {
            enfants_de(board, Some(&n.id), profondeur + 1, vues, lignes);
            lignes[rang].contient = lignes.len() > rang + 1;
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
        let l = s.arbre(&b);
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
        assert_eq!(ids(&s.arbre(&b)), vec![("a", 0), ("b", 1), ("t", 2)]);
    }

    #[test]
    fn une_boucle_de_membranes_ne_tourne_pas_sans_fin() {
        let (s, b) = store(vec![
            membrane("a", 0.0, 0.0, Some("b")),
            membrane("b", 10.0, 10.0, Some("a")),
        ]);
        // Aucune des deux n'est à la racine : l'arbre n'a rien à montrer, et il rend la main.
        assert!(s.arbre(&b).is_empty());
        // Une membrane qui se contient elle-même n'est lue qu'une fois.
        let (s, b) = store(vec![membrane("a", 0.0, 0.0, Some("a")), {
            texte_dans("t", 0.0, 0.0, None)
        }]);
        assert_eq!(ids(&s.arbre(&b)), vec![("t", 0)]);
    }

    #[test]
    fn une_image_se_nomme_par_son_fichier_et_une_fleche_n_y_est_pas() {
        let (mut s, b) = store(vec![Annotation::arrow("f", 0.0, 0.0, 5.0, 5.0)]);
        let mut im = BoardImage::new("img-1", 0.0, 0.0, 10.0, 10.0);
        im.src = Some("/home/x/chat.png".into());
        s.add_image(&b, im);
        let l = s.arbre(&b);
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
        assert_eq!(s.arbre(&b).len(), 2);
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
        assert!(s.arbre("nulle-part").is_empty());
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
        let l = s.arbre(&b);
        assert_eq!(l.len(), 3);
        assert!(l.iter().all(|x| !x.contient), "aucune ne contient : {l:?}");

        let mut chaine = vec![membrane("n0", 0.0, 0.0, None)];
        for k in 1..40 {
            let parent = format!("n{}", k - 1);
            chaine.push(membrane(&format!("n{k}"), 0.0, 0.0, Some(&parent)));
        }
        let (s, b) = store(chaine);
        let l = s.arbre(&b);
        let plus_profonde = l.iter().map(|x| x.profondeur).max().unwrap_or(0);
        assert_eq!(plus_profonde, PROFONDEUR_MAX);
        assert_eq!(l.len(), PROFONDEUR_MAX + 1);
    }
}
