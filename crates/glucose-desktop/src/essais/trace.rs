//! **La feuille qui se souvient** (fiches 710, 711, 715) : où des textes ont vécu, avant qu'on les efface. Sa demande : *« une feuille
//! de papier qui a vécu, un sujet, ici, même effacé, puisse avoir la trace visible »*.
//!
//! Lu dans l'histoire du document, sur un fil, et gardé en mémoire seulement : rien ne s'écrit nulle part. Quatre lois, les trois
//! premières venues de la 710, la dernière de la 723 :
//!
//! * **un texte marque à la mesure du temps qu'il est resté** : tout à fait après deux jours, à moitié après un, plus du tout s'il
//!   gênait et qu'on l'a retiré aussitôt ;
//! * **la force pâlit, la forme reste** : 71 % après une semaine, 45 % après quatre, 14 % après un an ; et la mise au point se perd,
//!   nette le premier jour, un nuage après deux semaines ;
//! * **le passé ne prend jamais plus de place que le présent n'en a pris** : autant de traces que le tableau a porté de textes à la
//!   fois, à son plus plein, les plus fortes d'abord ;
//! * **au même endroit, elles se partagent la lumière d'une seule** : cinquante effacements ne font pas un mur.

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
/// En dessous, elle ne change plus un pixel : un demi-niveau sur 255 de sa couleur la plus claire (`renderer/essais/trace.rs`).
const PLUS_RIEN: f32 = 0.0016;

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
        for (tableau, a) in projet.annotations_et_leur_tableau() {
            if est_un_texte(a) {
                self.naitre(tableau, a.id(), instant);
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
            .filter(|t| t.force > PLUS_RIEN)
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
        partager(&mut traces);
        traces
    }
}

/// **Au même endroit, elles se partagent la lumière de la plus forte** : chacune garde la part que son carré fait de la somme des
/// carrés de celles qui la couvrent. Leur somme ne dépasse jamais la plus forte, et une vieille trace pâle n'éteint pas une neuve.
fn partager(traces: &mut [Trace]) {
    let mut par_la_gauche: Vec<usize> = (0..traces.len()).collect();
    par_la_gauche.sort_by(|&a, &b| {
        let gauche = |i: usize| traces[i].boite.left;
        gauche(a).total_cmp(&gauche(b))
    });
    let carre = |i: usize| f64::from(traces[i].force).powi(2);
    let mut sommes: Vec<f64> = (0..traces.len()).map(carre).collect();
    for (rang, &i) in par_la_gauche.iter().enumerate() {
        let a = &traces[i];
        for &j in &par_la_gauche[rang + 1..] {
            let b = &traces[j];
            if b.boite.left >= a.boite.right() {
                break;
            }
            if a.tableau == b.tableau {
                let commune = en_commun(a.boite, b.boite);
                sommes[i] += carre(j) * commune / a.boite.area().max(1.0);
                sommes[j] += carre(i) * commune / b.boite.area().max(1.0);
            }
        }
    }
    let parts: Vec<f64> = (0..traces.len()).map(|i| carre(i) / sommes[i]).collect();
    for (t, part) in traces.iter_mut().zip(parts) {
        t.force *= part as f32;
    }
}

/// L'aire que ces deux boîtes ont en commun.
fn en_commun(a: Rect, b: Rect) -> f64 {
    let l = a.right().min(b.right()) - a.left.max(b.left);
    let h = a.bottom().min(b.bottom()) - a.top.max(b.top);
    l.max(0.0) * h.max(0.0)
}

fn est_un_texte(a: &Annotation) -> bool {
    matches!(a, Annotation::Text { .. })
}

fn trace(d: &Disparu, maintenant: i64) -> Trace {
    let age = (maintenant - d.quand).max(0) as f64 / JOUR;
    let marque = (d.vecu as f64 / JOUR / MARQUE).min(1.0);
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

    /// **Un texte retiré aussitôt s'oublie** ; resté une journée, il marque à moitié.
    #[test]
    fn essais_723_un_texte_retire_aussitot_ne_laisse_rien() {
        let apres = |vecu: f64| {
            let s = joue(&[(0.0, "a", true), (vecu, "a", false)]);
            s.traces((vecu * JOUR) as i64).first().map(|t| t.force)
        };
        assert_eq!(apres(3.0 / 1440.0), None, "trois minutes");
        assert!(apres(1.0 / 24.0).is_some_and(|f| f < 0.03), "une heure");
        assert!((apres(1.0).unwrap() - 0.5).abs() < 1e-6, "un jour");
    }

    /// **Cinquante effacements au même endroit ne font pas un mur** : ensemble, la lumière d'un seul. Une vieille trace pâle ne
    /// prend presque rien à une neuve, et celles d'à côté gardent tout.
    #[test]
    fn essais_723_au_meme_endroit_elles_se_partagent_une_lumiere() {
        let trace = |force: f32, left: f64, tableau: &str| Trace {
            tableau: tableau.into(),
            boite: Rect::new(left, 0.0, 100.0, 50.0),
            force,
            flou: 6.0,
        };
        let somme = |t: &[Trace]| t.iter().map(|t| t.force).sum::<f32>();
        let mut cinquante: Vec<Trace> = (0..50).map(|_| trace(0.8, 0.0, "t")).collect();
        partager(&mut cinquante);
        assert!((somme(&cinquante) - 0.8).abs() < 1e-3);
        let mut melees = [
            trace(1.0, 0.0, "t"),
            trace(0.2, 0.0, "t"),
            trace(1.0, 0.0, "un autre"),
            trace(1.0, 100.0, "t"),
        ];
        partager(&mut melees);
        assert!(melees[0].force > 0.95 && melees[1].force < 0.01);
        assert_eq!((melees[2].force, melees[3].force), (1.0, 1.0));
        // À moitié l'une sur l'autre : chacune perd un tiers.
        let mut moitie = [trace(1.0, 0.0, "t"), trace(1.0, 50.0, "t")];
        partager(&mut moitie);
        assert!((moitie[0].force - 2.0 / 3.0).abs() < 1e-6 && moitie[0].force == moitie[1].force);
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
