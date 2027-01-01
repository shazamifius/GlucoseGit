//! **Ce qu'une porte ouvre encore reste, et un canevas garde un onglet** (🐞 506, 507). La suppression ordinaire le tient déjà
//! (`boards.rs`), sur ce qu'elle voit. Deux gestes qui se croisent le défaisaient : chacun supprime l'un des deux derniers onglets,
//! ou je retire un dossier pendant qu'un autre en pose le miroir.
//!
//! **La lettre ne se relit pas autrement**, comme pour un nœud en double (`doubles.rs`) : celui dont la lettre arrive la dernière
//! envoie une lettre de plus, un geste ordinaire qui repose le tableau. Ce que les autres y avaient écrit suit (🐞 397).

use super::*;
use crate::store::boards::{atteints, racines};
use crate::store::journal::fusion_projet::FusionDuDocument;
use crate::store::journal::Slot;
use crate::store::noms_de_tableaux::est_d_ici;
use crate::store::participation::Arrivee;
use crate::store::revenir::{CeQueLaSalleGarde, Relecture};

/// Les tableaux que ce geste retire, ou pose.
fn tableaux_de(geste: &GestePartage, poses: bool) -> impl Iterator<Item = &Board> {
    geste.editions.iter().filter_map(move |e| match e {
        EditionPartagee::Telle(Edit::Board { slot }) => match (&slot.before, &slot.after) {
            (None, Some(b)) if poses => Some(&**b),
            (Some(b), None) if !poses => Some(&**b),
            _ => None,
        },
        _ => None,
    })
}

/// Les tableaux que les dossiers posés par ce geste ouvrent.
fn portes_posees(geste: &GestePartage) -> impl Iterator<Item = &str> {
    geste.editions.iter().filter_map(|e| match e {
        EditionPartagee::Telle(Edit::Folder { slot, .. }) if slot.before.is_none() => {
            slot.after.as_ref().map(|d| d.child_board_id.as_str())
        }
        _ => None,
    })
}

/// Ce que les dossiers de ces tableaux ouvrent.
fn ouverts<'a>(boards: impl Iterator<Item = &'a Board>) -> HashSet<&'a str> {
    (boards.flat_map(|b| &b.folders))
        .map(|d| d.child_board_id.as_str())
        .collect()
}

/// Les onglets que tous voient.
fn onglets(boards: &[Board]) -> Vec<String> {
    let mut r = racines(boards);
    r.retain(|id| !est_d_ici(id) && rideau_dit(id).is_none());
    r
}

/// **Un pas de ma pile, sans ce qu'une porte ouvre encore** : mon dossier s'en va, le tableau que son miroir ouvre reste. Et le
/// dernier onglet aussi.
pub(in crate::store) fn sans_ce_qui_s_ouvre(
    mut geste: GestePartage,
    projet: &Project,
) -> GestePartage {
    let partent: HashSet<&str> = tableaux_de(&geste, false).map(|b| b.id.as_str()).collect();
    if partent.is_empty() {
        return geste;
    }
    let mut restent: Vec<Board> = (projet.boards.iter())
        .filter(|b| !partent.contains(b.id.as_str()))
        .cloned()
        .collect();
    for e in &geste.editions {
        if let EditionPartagee::Telle(Edit::Folder { board, slot }) = e {
            let parti = slot.before.as_ref().filter(|_| slot.after.is_none());
            let ici = restent.iter_mut().find(|b| b.id == *board);
            if let (Some(d), Some(b)) = (parti, ici) {
                b.folders.retain(|f| f.id != d.id);
            }
        }
    }
    let mut gardes: Vec<String> = (ouverts(restent.iter()).into_iter())
        .filter(|id| partent.contains(id))
        .map(str::to_string)
        .collect();
    let en_pose = tableaux_de(&geste, true).next().is_some();
    if gardes.is_empty() && !en_pose && onglets(&restent).is_empty() {
        gardes = onglets(&projet.boards);
    }
    if gardes.is_empty() {
        return geste;
    }
    let gardes = atteints(&projet.boards, &gardes);
    geste.editions.retain(|e| match e {
        EditionPartagee::Telle(Edit::Board { slot }) if slot.after.is_none() => {
            !(slot.before.as_ref()).is_some_and(|b| gardes.contains(&b.id))
        }
        _ => true,
    });
    geste
}

impl Emporte {
    /// **De ce que cette lettre a retiré, ce que ce document ouvre encore** ; et son onglet, si elle vient de retirer le dernier.
    fn a_rendre(&self, projet: &Project, la_derniere: bool) -> Vec<Board> {
        if self.tableaux.is_empty() || self.repose.is_some() {
            return Vec::new();
        }
        let la: HashSet<&str> = projet.boards.iter().map(|b| b.id.as_str()).collect();
        let partis: Vec<Board> = (tableaux_de(&self.defait, true))
            .filter(|b| !la.contains(b.id.as_str()))
            .cloned()
            .collect();
        let portes = ouverts(projet.boards.iter());
        let mut voulus: Vec<String> = (partis.iter())
            .filter(|b| portes.contains(b.id.as_str()))
            .map(|b| b.id.clone())
            .collect();
        if la_derniere && onglets(&projet.boards).is_empty() {
            // Le contenu d'un dossier retiré avec lui n'était pas un onglet.
            let dedans = ouverts(self.connu.boards.iter());
            let siens = onglets(&partis).into_iter();
            voulus.extend(siens.filter(|id| !dedans.contains(id.as_str())));
        }
        let voulus = atteints(&partis, &voulus);
        (partis.into_iter())
            .filter(|b| voulus.contains(&b.id))
            .map(|b| self.tel_qu_il_vit(b))
            .collect()
    }

    /// **Ce tableau avec ce que les autres y ont écrit** depuis que je le garde. Arrivées ensemble, leurs lettres et sa suppression
    /// le rendaient d'abord sans leurs mots, qui ne revenaient qu'un tour plus tard. Ses rideaux ne vivent pas à part.
    fn tel_qu_il_vit(&self, parti: Board) -> Board {
        let Some(vrai) = self.vrai.boards.iter().find(|v| v.id == parti.id) else {
            return parti;
        };
        let mut vrai = vrai.clone();
        for a in &mut vrai.annotations {
            let ici = parti.annotation(a.id());
            if let (
                Annotation::Membrane { curtains, .. },
                Some(Annotation::Membrane {
                    curtains: siens, ..
                }),
            ) = (a, ici)
            {
                curtains.clone_from(siens);
            }
        }
        vrai
    }
}

/// **Un tableau que ma suppression n'a pas pu emporter** : son nom, et si un dossier l'ouvre encore ; sinon, c'était le dernier onglet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OngletRendu {
    pub nom: String,
    pub dossier: bool,
}

/// Ce qui se dit de ces tableaux revenus : ceux par où l'on y entre, pas ce qu'ils contiennent.
fn a_dire(rendus: &[Board], projet: &Project) -> Vec<OngletRendu> {
    let revenu = |b: &Board| rendus.iter().any(|r| r.id == b.id);
    let portes = ouverts(projet.boards.iter().filter(|b| !revenu(b)));
    let dedans = ouverts(rendus.iter());
    (rendus.iter())
        .map(|b| (b, portes.contains(b.id.as_str())))
        .filter(|(b, dossier)| *dossier || !dedans.contains(b.id.as_str()))
        .map(|(b, dossier)| OngletRendu {
            nom: b.name.clone(),
            dossier,
        })
        .collect()
}

/// Ces tableaux, à la fin des onglets.
fn poser(tableaux: Vec<Board>, combien: usize) -> Vec<Edit> {
    let au_bout = tableaux.into_iter().enumerate();
    au_bout
        .map(|(i, b)| Edit::Board {
            slot: Slot::inserted(combien + i, b),
        })
        .collect()
}

impl Emportes {
    /// **Un autre retire ce que mon dossier en route ouvre** : je le garde à part comme si je l'avais retiré, tel qu'il était ici
    /// (`avant`). Moi seul saurai le rendre, si ma lettre arrive après la sienne.
    pub(in crate::store::participation) fn adopter(
        &mut self,
        avant: Vec<(Main, Board)>,
        gestes: &[GestePartage],
    ) {
        // Ensemble : le tableau d'un dossier rangé dans un autre ne se rend qu'avec lui.
        let Some(main) = avant.first().map(|(main, _)| main.clone()) else {
            return;
        };
        let retires: HashSet<String> = avant.iter().map(|(_, b)| b.id.clone()).collect();
        let retrait = GestePartage {
            editions: (avant.into_iter())
                .map(|(_, b)| {
                    EditionPartagee::Telle(Edit::Board {
                        slot: Slot::removed(0, b),
                    })
                })
                .collect(),
        };
        let Some(mut e) = Emporte::de("", &main, &retrait) else {
            return;
        };
        e.adopte = true;
        for g in gestes {
            if tableaux_de(g, false).all(|b| !retires.contains(&b.id)) {
                e.recevoir(g);
            }
        }
        self.0.push(e);
    }

    /// **Ma lettre vient de revenir** : ce qu'elle laisse ouvert sur rien, à cet instant précis. Lui seul le rend, et une fois.
    pub(in crate::store::participation) fn a_rendre(
        &self,
        lettre: &Arrivee,
        projet: &Project,
    ) -> Vec<Board> {
        let portes: HashSet<&str> = portes_posees(&lettre.geste).collect();
        let ouvre = |e: &Emporte| e.tableaux.iter().any(|t| portes.contains(t.as_str()));
        (self.0.iter())
            .filter(|e| e.retire == lettre.id || (e.adopte && ouvre(e)))
            .flat_map(|e| e.a_rendre(projet, true))
            .collect()
    }

    /// Plus rien de moi n'est en route : ce que je gardais pour un autre n'a plus à l'être.
    pub(in crate::store::participation) fn oublier_les_adoptes(&mut self) {
        self.0.retain(|e| !e.adopte || e.repose.is_some());
    }
}

/// **Les tableaux que cette série retire, et qu'un dossier à moi, encore en route, ouvre** : tels qu'ils sont ici.
pub(in crate::store::participation) fn ouverts_par_les_miens(
    file: &VecDeque<EnAttente>,
    projet: &Project,
    serie: &[Arrivee],
) -> Vec<(Main, Board)> {
    let mut retires = (serie.iter())
        .flat_map(|a| tableaux_de(&a.geste, false).map(move |b| (a, b.id.as_str())))
        .peekable();
    if retires.peek().is_none() {
        return Vec::new();
    }
    let miens = (file.iter().filter_map(|l| l.2.as_ref())).flat_map(portes_posees);
    let miens: Vec<String> = miens.map(str::to_string).collect();
    let miens = atteints(&projet.boards, &miens);
    let ici = |id: &str| projet.boards.iter().find(|b| b.id == id).cloned();
    (retires.filter(|(_, id)| miens.contains(*id)))
        .filter_map(|(a, id)| Some((a.main.clone(), ici(id)?)))
        .collect()
}

impl Store {
    /// **La lettre de plus**, à la fin de ce qui vient d'arriver : ce qui est revenu entre-temps ne se pose pas deux fois.
    pub(in crate::store::participation) fn rendre_ce_qui_s_ouvre(&mut self) {
        let Some(p) = self.partage.as_mut() else {
            return;
        };
        let mut rendus = std::mem::take(&mut p.a_rendre);
        if p.en_attente.is_empty() && rendus.is_empty() {
            p.emportes.oublier_les_adoptes();
        }
        let mut vus: HashSet<String> = (self.project.boards.iter()).map(|b| b.id.clone()).collect();
        rendus.retain(|b| vus.insert(b.id.clone()));
        let dits = a_dire(&rendus, &self.project);
        if let Some(p) = self.partage.as_mut() {
            p.rendus.extend(dits);
        }
        let edits = poser(rendus, self.project.boards.len());
        if !edits.is_empty() {
            let geste = Transaction { edits }.a_partager(&self.project);
            self.faire_de_la_salle(&geste);
        }
    }

    /// **Au retour, la même règle, lue sur le document une fois fondu** : fermé avant que sa lettre ne revienne, celui qui devait
    /// rendre le tableau ne l'a pas fait. Mes lettres disent ce qu'elles ont retiré ; mon document, ce qu'un autre a retiré sous un
    /// dossier que je viens de poser.
    pub(in crate::store) fn ce_qui_s_ouvre_au_retour(
        &self,
        salle: &CeQueLaSalleGarde,
        relue: &Relecture,
        fusion: &mut FusionDuDocument,
    ) -> Vec<OngletRendu> {
        let voulu = &mut fusion.projet;
        let la: HashSet<&str> = voulu.boards.iter().map(|b| b.id.as_str()).collect();
        let sur_rien = ouverts(voulu.boards.iter()).iter().any(|t| !la.contains(t));
        if !sur_rien && !onglets(&voulu.boards).is_empty() {
            return Vec::new();
        }
        let retire = |g: &&(u64, GestePartage)| en_retire(&g.1);
        let dernier = salle.gestes.iter().rev().find(retire).map(|g| g.0);
        let mut rendus = Vec::<Board>::new();
        for (n, main) in salle.miennes.iter().rev() {
            let Ok(rang) = salle.gestes.binary_search_by_key(n, |g| g.0) else {
                continue;
            };
            let (avant, mienne) = (&salle.gestes[..rang], &salle.gestes[rang].1);
            let Some(mut e) = Some(mienne)
                .filter(|g| en_retire(g))
                .and_then(|g| Emporte::de("", main, g))
            else {
                continue;
            };
            // Ce qui est passé devant elle sans que je l'aie lu y a écrit aussi.
            let lue = |n: &u64| relue.contient(*n) || salle.miennes.iter().any(|m| m.0 == *n);
            (avant.iter().filter(|(n, _)| !lue(n)))
                .chain(&salle.gestes[rang + 1..])
                .for_each(|(_, g)| e.recevoir(g));
            rendus.extend(e.a_rendre(voulu, dernier == Some(*n)));
        }
        let ici = ouverts(voulu.boards.iter());
        let ici: Vec<String> = (ici.into_iter())
            .filter(|t| !la.contains(t))
            .map(str::to_string)
            .collect();
        let ici = atteints(&self.project.boards, &ici);
        rendus.extend((self.project.boards.iter().filter(|b| ici.contains(&b.id))).cloned());
        let mut vus: HashSet<String> = la.into_iter().map(str::to_string).collect();
        rendus.retain(|b| vus.insert(b.id.clone()));
        let dits = a_dire(&rendus, voulu);
        (fusion.a_envoyer).extend(poser(rendus.clone(), voulu.boards.len()));
        voulu.boards.extend(rendus);
        dits
    }
}

/// Ce geste retire un tableau.
fn en_retire(geste: &GestePartage) -> bool {
    tableaux_de(geste, false).next().is_some()
}

#[cfg(test)]
#[path = "encore_ouverts_tests.rs"]
mod tests;
