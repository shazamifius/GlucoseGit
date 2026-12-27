//! **Ce document vient-il de cette salle ?** (🐞 270, fiche 530) — demandé quand rien d'autre ne le dit : un souvenir écrit
//! par une version d'avant ne porte que le nom du fichier, et un nom se reprend.

use super::super::journal::fusion_projet::rebatir;
use super::super::journal::par_propriete::Lecture;
use super::super::Store;
use super::CeQueLaSalleGarde;
use crate::types::Project;
use std::collections::HashMap;

/// Le nœud que Glucose pose lui-même dans tout document neuf : il ne distingue personne.
pub const BIENVENUE: &str = "welcome-card";

impl Store {
    /// **La plus grande part de ce que les deux portent est la même** : même nom, même contenu, même place en largeur. Un
    /// seul nœud commun ne prouve rien : chaque document compte les siens depuis un, et deux petits documents commencent
    /// volontiers par « Titre ». Comparé à la salle à `retenu`, puis à la salle d'aujourd'hui : un fichier qui y a vécu longtemps
    /// ressemble à l'une ou à l'autre.
    ///
    /// **Dans le doute, non** : une salle vide, ou un document dont la moitié a changé loin d'elle, ne se reconnaît
    /// pas — redonner un code coûte moins que montrer un document privé.
    pub fn vient_de_cette_salle(
        &self,
        salle: &CeQueLaSalleGarde,
        (retenu, lecture): (u64, Lecture),
    ) -> bool {
        let ici = ce_qui_se_reconnait(&self.project);
        [retenu, salle.n].into_iter().any(|n| {
            let la_bas = rebatir(salle.base, salle.gestes, n, lecture);
            surtout_les_memes(&ici, &ce_qui_se_reconnait(&la_bas))
        })
    }
}

/// Un nœud, par son tableau et son nom ; ce qu'il dit ou montre, et son bord gauche.
type Reconnaissables<'a> = HashMap<(&'a str, &'a str), (String, f64)>;

/// Les textes et les images d'un document. Ni la hauteur ni la ligne : chaque Glucose remesure les textes qu'il ouvre, et
/// ceux d'en dessous descendent.
fn ce_qui_se_reconnait(p: &Project) -> Reconnaissables<'_> {
    let mut lus = HashMap::new();
    for t in &p.boards {
        for a in t.annotations.iter().filter(|a| a.id() != BIENVENUE) {
            if let Some(texte) = a.own_text().filter(|t| !t.trim().is_empty()) {
                lus.insert((t.id.as_str(), a.id()), (texte, a.x()));
            }
        }
        for i in &t.images {
            if let Some(src) = &i.src {
                lus.insert((t.id.as_str(), i.id.as_str()), (src.clone(), i.x));
            }
        }
    }
    lus
}

fn surtout_les_memes(ici: &Reconnaissables, la_bas: &Reconnaissables) -> bool {
    let partages = la_bas.keys().filter(|k| ici.contains_key(*k)).count();
    let memes = (la_bas.iter()).filter(|(k, v)| ici.get(*k) == Some(v));
    memes.count() * 2 > ici.len() + la_bas.len() - partages
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::journal::partage::GestePartage;
    use crate::store::participation::Envoi;
    use crate::types::Annotation;

    /// Un document : le nom, le bord gauche et le texte de chaque nœud.
    fn document(textes: &[(&str, f64, &str)]) -> Store {
        let mut store = Store::new("un document");
        let t = store.project.active_board_id.clone();
        for (id, x, texte) in textes {
            store.add_annotation(&t, Annotation::text(*id, *x, 0.0, *texte));
        }
        store
    }

    fn vient(ici: &Store, la_salle: &Store) -> bool {
        let salle = CeQueLaSalleGarde {
            base: &la_salle.project,
            gestes: &[],
            n: 1,
            manquees: &[],
            deja: &[],
            miennes: &[],
        };
        ici.vient_de_cette_salle(&salle, (1, Lecture::ParChamp))
    }

    #[test]
    fn appartient_270_le_document_de_la_salle_y_revient_change_loin_d_elle() {
        let la_salle = document(&[
            (BIENVENUE, 0.0, "bonjour"),
            ("text-2", 0.0, "à deux"),
            ("text-3", 5.0, "b"),
            ("text-4", 9.0, "c"),
        ]);
        let le_meme = document(&[
            ("text-2", 0.0, "changé ici"),
            ("text-3", 5.0, "b"),
            ("text-4", 9.0, "c"),
            ("text-5", 0.0, "neuf"),
        ]);
        assert!(
            !vient(&le_meme, &la_salle),
            "deux sur quatre : la moitié ne suffit pas"
        );
        let moins = document(&[
            ("text-2", 0.0, "à deux"),
            ("text-3", 5.0, "b"),
            ("text-4", 9.0, "changé ici"),
        ]);
        assert!(vient(&moins, &la_salle), "deux sur trois");
    }

    #[test]
    fn appartient_270_deux_petits_documents_qui_commencent_pareil_ne_se_confondent_pas() {
        let la_salle = document(&[("text-2", 0.0, "Titre"), ("text-3", 0.0, "à deux")]);
        let prive = |x, suite: &[(&'static str, f64, &'static str)]| {
            document(&[&[("text-2", x, "Titre")][..], suite].concat())
        };
        assert!(!vient(&prive(0.0, &[("text-3", 0.0, "à moi")]), &la_salle));
        assert!(!vient(&prive(0.0, &[]), &la_salle), "« Titre » seul");
        let un_seul = document(&[("text-2", 0.0, "Titre")]);
        assert!(!vient(&prive(0.0, &[("text-3", 0.0, "à moi")]), &un_seul));
        assert!(
            !vient(&prive(7.0, &[]), &un_seul),
            "le même mot, posé ailleurs"
        );
        assert!(vient(&prive(0.0, &[]), &un_seul));
        assert!(
            !vient(&document(&[]), &la_salle),
            "vide : dans le doute, non"
        );
        assert!(!vient(&document(&[]), &document(&[])), "ni deux vides");
        let bienvenue = document(&[(BIENVENUE, 0.0, "bonjour")]);
        assert!(!vient(&bienvenue, &bienvenue), "tout le monde l'a");
    }

    /// La salle d'aujourd'hui compte aussi : le souvenir d'une vieille version ne retient parfois que zéro.
    #[test]
    fn appartient_270_une_borne_trop_basse_le_reconnait_par_la_salle_d_aujourd_hui() {
        let vecu = [("a", 0.0, "un"), ("b", 0.0, "deux")];
        let mut salle = document(&[]);
        assert!(salle.partager_ce_canevas("a1b2"));
        let t = salle.project.active_board_id.clone();
        let base = salle.project.clone();
        for (id, x, texte) in vecu {
            salle.add_annotation(&t, Annotation::text(id, x, 0.0, texte));
        }
        salle.partager_les_gestes();
        let partis = salle.prendre_les_sortants();
        let gestes: Vec<(u64, GestePartage)> = (1..)
            .zip(partis.into_iter().filter_map(|s| match s.envoi {
                Envoi::Geste(g) => Some(g),
                _ => None,
            }))
            .collect();
        let garde = CeQueLaSalleGarde {
            base: &base,
            gestes: &gestes,
            n: gestes.len() as u64,
            manquees: &[],
            deja: &[],
            miennes: &[],
        };
        assert!(document(&vecu).vient_de_cette_salle(&garde, (0, Lecture::ParChamp)));
    }
}
