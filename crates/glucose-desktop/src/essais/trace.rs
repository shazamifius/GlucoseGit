//! **La feuille qui se souvient** (fiches 710, 711, 715) : où des textes ont vécu, avant qu'on les efface. Sa demande : *« une feuille
//! de papier qui a vécu, un sujet, ici, même effacé, puisse avoir la trace visible »*.
//!
//! Lu dans l'histoire du document, sur un fil, et gardé en mémoire seulement : rien ne s'écrit nulle part. Trois lois, toutes
//! venues de la 710 :
//!
//! * **un texte resté longtemps marque plus** qu'un texte resté une heure ;
//! * **la force pâlit, la forme reste** : 71 % après une semaine, 45 % après quatre, 14 % après un an ; et la mise au point se perd,
//!   nette le premier jour, un nuage après deux semaines ;
//! * **le passé ne prend jamais plus de place que le présent n'en a pris** : autant de traces que le tableau a porté de textes à la
//!   fois, à son plus plein, les plus fortes d'abord.

use glucose_core::geometry::Rect;
use glucose_core::store::journal::Edit;
use glucose_core::types::Annotation;
use std::collections::HashMap;

const JOUR: f64 = 86_400_000.0;
/// Un texte resté tant de jours marque pleinement.
const MARQUE: f64 = 2.0;
/// Un bloc de deux jours est encore net ; au-delà de deux semaines, il ne se défait plus.
const NETTE: f32 = 6.0;
const DEFAITE: f64 = 14.0;
const NUAGE: f32 = 90.0;

/// **Ce qui reste d'un texte effacé.**
#[derive(Debug, Clone, PartialEq)]
pub struct Trace {
    pub tableau: String,
    pub boite: Rect,
    /// De 0 à 1.
    pub force: f32,
    /// De combien son bord s'est défait, en unités du tableau.
    pub flou: f32,
}

/// Un texte effacé : où, quand, et combien de temps il a vécu, en millisecondes.
#[derive(Debug, Clone, PartialEq)]
struct Disparu {
    tableau: String,
    boite: Rect,
    quand: i64,
    vecu: i64,
}

/// **Ce que l'histoire a raconté jusqu'ici**, un geste après l'autre.
#[derive(Debug, Default)]
pub struct Souvenir {
    /// La naissance de chaque texte présent, et son tableau.
    vivants: HashMap<String, (i64, String)>,
    disparus: HashMap<String, Disparu>,
    /// Combien de textes chaque tableau a portés à la fois, au plus ; et combien il en porte.
    comptes: HashMap<String, (usize, usize)>,
}

impl Souvenir {
    /// Les textes d'un document tel qu'il était à cet instant : son point de départ.
    pub fn partir_de(&mut self, projet: &glucose_core::types::Project, instant: i64) {
        for b in &projet.boards {
            for a in b.annotations.iter().filter(|a| est_un_texte(a)) {
                self.naitre(&b.id, a.id(), instant);
            }
        }
    }

    /// **Un geste de plus.** Un texte effacé qui revient n'a pas disparu : sa trace s'en va.
    pub fn suivre(&mut self, instant: i64, edits: &[Edit]) {
        for edit in edits {
            let Edit::Annotation { board, slot } = edit else {
                continue;
            };
            match (slot.before.as_deref(), slot.after.as_deref()) {
                (None, Some(neuf)) if est_un_texte(neuf) => self.naitre(board, neuf.id(), instant),
                (Some(parti), None) if est_un_texte(parti) => self.partir(board, parti, instant),
                _ => {}
            }
        }
    }

    fn naitre(&mut self, tableau: &str, id: &str, instant: i64) {
        // Revenu par « Annuler », il garde l'âge qu'il avait.
        let ne = (self.disparus.remove(id)).map_or(instant, |d| instant - d.vecu);
        let neuf = self.vivants.insert(id.to_owned(), (ne, tableau.to_owned()));
        if neuf.is_none() {
            let (plus, ici) = self.comptes.entry(tableau.to_owned()).or_default();
            *ici += 1;
            *plus = (*plus).max(*ici);
        }
    }

    fn partir(&mut self, tableau: &str, parti: &Annotation, instant: i64) {
        let Some((ne, _)) = self.vivants.remove(parti.id()) else {
            return;
        };
        if let Some((_, ici)) = self.comptes.get_mut(tableau) {
            *ici = ici.saturating_sub(1);
        }
        let Some(boite) = parti.rect() else {
            return;
        };
        let disparu = Disparu {
            tableau: tableau.to_owned(),
            boite,
            quand: instant,
            vecu: (instant - ne).max(0),
        };
        self.disparus.insert(parti.id().to_owned(), disparu);
    }

    /// **Les traces d'aujourd'hui**, les plus fortes de chaque tableau, de la plus faible à la plus forte.
    pub fn traces(&self, maintenant: i64) -> Vec<Trace> {
        let mut traces: Vec<Trace> = (self.disparus.values())
            .map(|d| trace(d, maintenant))
            .collect();
        // À force égale, la place décide : la même feuille se dessine toujours pareil.
        let cle = |t: &Trace| (t.force, t.boite.left, t.boite.top);
        traces.sort_by(|a, b| {
            cle(b)
                .partial_cmp(&cle(a))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let mut gardees: HashMap<String, usize> = HashMap::new();
        traces.retain(|t| {
            let n = gardees.entry(t.tableau.clone()).or_default();
            *n += 1;
            *n <= self.comptes.get(&t.tableau).map_or(0, |c| c.0)
        });
        traces.reverse();
        traces
    }
}

fn est_un_texte(a: &Annotation) -> bool {
    matches!(a, Annotation::Text { .. })
}

fn trace(d: &Disparu, maintenant: i64) -> Trace {
    let age = (maintenant - d.quand).max(0) as f64 / JOUR;
    let marque = (d.vecu as f64 / JOUR / MARQUE).sqrt().clamp(0.2, 1.0);
    let defaite = (age / DEFAITE).min(1.0).sqrt() as f32;
    Trace {
        tableau: d.tableau.clone(),
        boite: d.boite,
        force: (marque / (1.0 + age / 7.0).sqrt()) as f32,
        flou: NETTE + (NUAGE - NETTE) * defaite,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glucose_core::store::Store;

    /// Un document où l'on pose et efface : les gestes tels que le journal les retient.
    fn joue(suite: &[(f64, &str, bool)]) -> Souvenir {
        let mut store = Store::new("trace");
        let board = store.project.active_board_id.clone();
        let mut souvenir = Souvenir::default();
        for &(jour, id, pose) in suite {
            let texte = crate::renderer::essais::tests::texte(id, 10.0, None, None);
            let slot = glucose_core::store::journal::Slot {
                index: 0,
                before: (!pose).then(|| Box::new(texte.clone())),
                after: pose.then(|| Box::new(texte.clone())),
            };
            let edit = Edit::Annotation {
                board: board.clone(),
                slot,
            };
            souvenir.suivre((jour * JOUR) as i64, &[edit]);
        }
        let _ = &mut store;
        souvenir
    }

    #[test]
    fn essais_715_une_trace_palit_et_se_defait_sans_disparaitre() {
        let s = joue(&[(0.0, "a", true), (3.0, "a", false)]);
        let a = |jour: f64| s.traces((jour * JOUR) as i64)[0].clone();
        assert!((a(3.0).force - 1.0).abs() < 1e-6 && a(3.0).flou == NETTE);
        assert!((a(10.0).force - 0.707).abs() < 0.01, "une semaine");
        assert!((a(31.0).force - 0.447).abs() < 0.01, "quatre semaines");
        assert!(a(368.0).force > 0.13, "un an après, elle est encore là");
        assert_eq!(a(31.0).flou, NUAGE);
        assert!(a(4.0).flou < a(8.0).flou);
    }

    #[test]
    fn essais_715_un_texte_revenu_ne_laisse_pas_de_trace() {
        let s = joue(&[(0.0, "a", true), (1.0, "a", false), (1.5, "a", true)]);
        assert!(s.traces(JOUR as i64 * 2).is_empty());
    }

    /// Le passé ne prend pas plus de place que le présent n'en a pris : ici, un texte à la fois.
    #[test]
    fn essais_715_autant_de_traces_que_de_textes_a_la_fois() {
        let s = joue(&[
            (0.0, "court", true),
            (0.1, "court", false),
            (0.2, "long", true),
            (2.2, "long", false),
        ]);
        let traces = s.traces((3.0 * JOUR) as i64);
        assert_eq!(traces.len(), 1);
        assert!(traces[0].force > 0.8, "la plus forte : {}", traces[0].force);
    }
}
