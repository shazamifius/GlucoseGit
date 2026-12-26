//! **DEPLACER-1 — une IA déplace un nœud comme la main le déplace.**
//!
//! Sous la main, une membrane emporte ce qu'elle porte (MEMB-1). Un Glucose se lit et se manie par
//! un humain et par une IA de la même façon : le geste de l'agent passe donc par la translation
//! même du glisser, et rien d'autre. Une première version ne bougeait que le nœud nommé : une IA qui
//! rangeait des membranes laissait leur contenu derrière elles.

use super::place::{Maison, Place};
use super::rester::{Avant, Deja};
use super::Refus;
use crate::geometry::Rect;
use crate::membrane_space::MembershipChange;
use crate::store::Store;
use crate::types::Annotation;
use std::collections::HashSet;

/// **Un déplacement demandé** : où, dans quelle membrane, à quelle taille — l'un des trois au moins.
#[derive(Debug, Clone, Copy)]
pub struct Deplacement<'a> {
    pub id: &'a str,
    pub ou: Option<(f64, f64)>,
    pub dans: Option<&'a str>,
    /// Largeur et hauteur, pour un texte, un post-it ou une membrane.
    pub taille: Option<(f64, f64)>,
}

/// Où il a fini : sa place, et la membrane qui le porte.
#[derive(Debug, Clone, PartialEq)]
pub struct Arrivee {
    pub place: Place,
    pub membrane: Option<String>,
}

impl Store {
    /// **Déplace un nœud comme la main le déplace** (DEPLACER-1) : le coin haut gauche
    /// de sa boîte va en `(x, y)` — ou à la place libre la plus proche (PLACE-1) —, une membrane emporte ce qu'elle porte, les flèches accrochées
    /// suivent, et il appartient ensuite à la membrane où il tombe (MEMB-1). Un dossier se
    /// déplace aussi ; une photo verrouillée, non.
    pub fn deplacer_pour_un_agent(
        &mut self,
        board_id: &str,
        id: &str,
        xy: (f64, f64),
    ) -> Result<Place, Refus> {
        let avant = self.avant_l_appel(board_id)?;
        self.choisir_ce_qui_bouge(board_id, id)?;
        self.lacher(board_id, xy, (&[id], &avant))
    }

    /// **Plusieurs déplacements d'un coup** (DEPLACER-2, fiche 593), rendus dans l'ordre où ils sont demandés : la place de
    /// chacun, et la membrane où il finit.
    ///
    /// **Ceux qui n'ont pas encore bougé ne gênent personne** : deux nœuds échangent leurs places. Une membrane part avant ce
    /// qui finira dedans, sinon elle l'emporterait hors de la place qu'on lui a donnée.
    ///
    /// **Chacun part à sa taille d'arrivée** (DEPLACER-3, fiche 594) : prise avant que rien ne bouge, elle ne pousse personne.
    /// Une membrane qui partait à sa taille d'avant tenait la place de ses voisines.
    ///
    /// **À qui on redit sa place, il y reste, et celui qui grandit chez lui aussi** (DEPLACER-4, `rester.rs`).
    pub fn deplacer_tout_pour_un_agent(
        &mut self,
        board_id: &str,
        voulus: &[Deplacement<'_>],
    ) -> Result<Vec<Arrivee>, Refus> {
        let avant = self.avant_l_appel(board_id)?;
        let mut ordre: Vec<usize> = (0..voulus.len()).collect();
        ordre.sort_by_key(|i| self.profondeur_voulue(board_id, voulus, voulus[*i].id));
        for v in voulus {
            self.prendre_sa_taille(board_id, v)?;
        }
        let mut libres = vec![true; voulus.len()];
        for (k, &i) in ordre.iter().enumerate() {
            let v = &voulus[i];
            let mut bougent = vec![v.id];
            bougent.extend(ordre[k + 1..].iter().map(|j| voulus[*j].id));
            self.choisir_ce_qui_bouge(board_id, v.id)?;
            // Celui qui grandit chez lui y reste, et ses voisins s'écartent.
            if v.taille.is_some() {
                if let Some(place) = self.grandir_chez_lui(board_id, (v, &avant), &bougent)? {
                    libres[i] = place.libre;
                    continue;
                }
            }
            let place = match (v.dans, v.ou) {
                (Some(m), ou) => self.installer_dans(board_id, m, ou, (&bougent, &avant))?,
                (None, Some(xy)) => self.lacher(board_id, xy, (&bougent, &avant))?,
                (None, None) if v.taille.is_some() => {
                    let la = self.boite_a_deplacer(board_id, v.id)?;
                    self.lacher(board_id, (la.left, la.top), (&bougent, &avant))?
                }
                (None, None) => return Err(Refus::SansDestination(v.id.to_string())),
            };
            libres[i] = place.libre;
        }
        // Un cadre n'est jamais plus serré que ce qu'il porte, une fois chacun arrivé — le plus profond d'abord.
        for &i in ordre.iter().rev().filter(|i| voulus[**i].taille.is_some()) {
            self.tenir_ce_qu_elle_porte(board_id, voulus[i].id, &avant)?;
        }
        let arrivee = |(v, libre): (&Deplacement<'_>, bool)| {
            let la = self.boite_a_deplacer(board_id, v.id)?;
            Ok(Arrivee {
                place: Place {
                    x: la.left,
                    y: la.top,
                    libre,
                },
                membrane: self.maison_de(board_id, v.id),
            })
        };
        voulus.iter().zip(libres).map(arrivee).collect()
    }

    /// Un nœud prend la taille demandée, son coin haut gauche en place.
    fn prendre_sa_taille(&mut self, board_id: &str, v: &Deplacement<'_>) -> Result<(), Refus> {
        let Some((l, h)) = v.taille else {
            return Ok(());
        };
        self.boite_a_deplacer(board_id, v.id)?;
        let note = self.project.annotation(board_id, v.id);
        if !note.is_some_and(se_taille) {
            return Err(Refus::SansTaille(v.id.to_string()));
        }
        self.update_annotation(board_id, v.id, |a| match a {
            Annotation::Text {
                width,
                height,
                libre,
                ..
            } => (*width, *height, *libre) = (Some(l), Some(h), false),
            Annotation::Sticky { width, height, .. } => (*width, *height) = (Some(l), Some(h)),
            Annotation::Membrane { width, height, .. } => (*width, *height) = (l, h),
            Annotation::Arrow { .. } => {}
        });
        Ok(())
    }

    /// La membrane grandit autour de ce qu'elle porte, et celles qui la portent avec elle.
    fn tenir_ce_qu_elle_porte(
        &mut self,
        board_id: &str,
        id: &str,
        avant: &Avant,
    ) -> Result<(), Refus> {
        let note = self.project.annotation(board_id, id);
        if !matches!(note, Some(Annotation::Membrane { .. })) {
            return Ok(());
        }
        let porte: Vec<Rect> = (self.reperes(board_id)?.iter())
            .filter(|d| d.membrane == Some(id))
            .map(|d| self.sans_son_debord(board_id, (d.id, d.vue()), id, avant))
            .collect();
        for vue in porte {
            self.agrandir_la_membrane_pour(board_id, id, vue)?;
        }
        Ok(())
    }

    /// Combien de membranes le porteront à la fin ; un nœud qui n'en est pas une vient après elles toutes.
    fn profondeur_voulue(
        &self,
        board_id: &str,
        voulus: &[Deplacement<'_>],
        id: &str,
    ) -> (bool, usize) {
        let note = self.project.annotation(board_id, id);
        let feuille = !matches!(note, Some(Annotation::Membrane { .. }));
        let mut vues = vec![id.to_string()];
        while let Some(m) = vues.last() {
            let dite = voulus.iter().find(|v| v.id == m).and_then(|v| v.dans);
            match dite.map_or_else(|| self.maison_de(board_id, m), |d| Some(d.to_string())) {
                Some(m) if !vues.contains(&m) => vues.push(m),
                _ => break,
            }
        }
        (feuille, vues.len())
    }

    /// Le nœud devient la sélection le temps du geste — `geste_d_agent` rend ensuite celle de
    /// l'utilisateur (AGENT-2) —, et c'est la translation même du glisser qui bouge
    /// (`move_selected`) : une seule loi pour les deux mains.
    fn choisir_ce_qui_bouge(&mut self, board_id: &str, id: &str) -> Result<(), Refus> {
        if self.image(board_id, id).is_some_and(|i| i.locked) {
            return Err(Refus::Verrouillee(id.to_string()));
        }
        self.boite_a_deplacer(board_id, id)?;
        // Tenue par ses deux nœuds, une flèche n'a ni place ni maison à elle : elle se voit pourtant dans leur minimisée, et
        // l'en croire sortie ne finissait pas.
        if (self.project.annotation(board_id, id)).is_some_and(fleche_tenue) {
            return Err(Refus::FlecheTenue(id.to_string()));
        }
        if self.image(board_id, id).is_some() {
            self.select_image(id.to_string(), false);
        } else if self.boite_d_un_dossier(board_id, id).is_some() {
            self.select_folder(id.to_string(), false);
        } else {
            self.select_annotation(id.to_string(), false);
        }
        Ok(())
    }

    /// **Lâche en `(x, y)`** le premier de `bougent`, qui est la sélection : il va chez la membrane où il tombe.
    fn lacher(
        &mut self,
        board_id: &str,
        xy: (f64, f64),
        (bougent, tableau): (&[&str], &Avant),
    ) -> Result<Place, Refus> {
        let id = bougent[0];
        let mut avant = self.minimisee_autour(board_id, id)?;
        let mut place = self.tomber_a(board_id, (bougent, tableau), xy)?;
        // **Sorti d'une minimisée, il va où l'IA l'a dit, et non où sa boîte réduite le montrait** (🐞 358) : la place se
        // lisait au dedans, à une autre échelle. Elle se relit donc chez qui portait la membrane, et ainsi de suite.
        while let Some(m) = avant.take_if(|m| !self.habite_sous(board_id, id, m)) {
            let dehors = MembershipChange {
                id: id.to_string(),
                membrane_id: self.maison_de(board_id, &m),
            };
            self.poser_les_appartenances(board_id, &[dehors]);
            avant = self.minimisee_autour(board_id, id)?;
            place = self.tomber_a(board_id, (bougent, tableau), xy)?;
        }
        // Tombé dans une minimisée, il garde la place où on le voit, et la sienne se dit dans un autre
        // cadre (🐞 231). Libre dans l'un ne dit rien de l'autre : il y cherche sa place à son tour, parmi ceux qui y vivent.
        // **La chute a dit sa maison, il n'en change plus** (🐞 343) : libre d'en ressortir, il y retombait, sans fin.
        if self.minimisee_autour(board_id, id)? != avant {
            let la = self.boite_a_deplacer(board_id, id)?;
            let chez = self.maison_de(board_id, id);
            let maison = chez.as_deref().map_or(Maison::Aucune, Maison::Dite);
            place =
                self.glisser_a_sa_place(board_id, (bougent, None), (la.left, la.top), maison)?;
            if let Some(m) = &chez {
                let vue = self.boite_et_titre(board_id, id)?;
                self.agrandir_la_membrane_pour(board_id, m, vue)?;
            }
        }
        let la = self.boite_a_deplacer(board_id, id)?;
        Ok(Place {
            x: la.left,
            y: la.top,
            ..place
        })
    }

    /// Va en `(x, y)`, dit dans le cadre où il est, puis habite la membrane où il tombe. Le nœud, premier de `bougent`, est la sélection.
    fn tomber_a(
        &mut self,
        board_id: &str,
        (bougent, tableau): (&[&str], &Avant),
        xy: (f64, f64),
    ) -> Result<Place, Refus> {
        let depuis = (bougent, Some(tableau));
        let place = self.glisser_a_sa_place(board_id, depuis, xy, Maison::OuIlTombe)?;
        self.rattacher_la_selection(board_id);
        Ok(place)
    }

    /// Ce nœud est-il encore dans cette membrane, ou dans une autre qu'elle porte ?
    fn habite_sous(&self, board_id: &str, id: &str, membrane: &str) -> bool {
        let (mut vues, mut ici) = (HashSet::new(), self.maison_de(board_id, id));
        while let Some(m) = ici.filter(|m| vues.insert(m.clone())) {
            if m == membrane {
                return true;
            }
            ici = self.maison_de(board_id, &m);
        }
        false
    }

    /// **Le pose dans cette membrane, nommée** (MEMB-8) : en `(x, y)`, dit dans son cadre à elle, ou sous ce qu'elle porte.
    /// Elle grandit pour lui. Il y est déjà et l'appel ne dit pas où : il ne bouge pas.
    fn installer_dans(
        &mut self,
        board_id: &str,
        m: &str,
        ou: Option<(f64, f64)>,
        (bougent, tableau): (&[&str], &Avant),
    ) -> Result<Place, Refus> {
        let id = bougent[0];
        if self.boite_d_un_dossier(board_id, id).is_some() {
            return Err(Refus::DossierSansMembrane(id.to_string()));
        }
        let boite = self.boite_a_deplacer(board_id, id)?;
        let titre = boite.top - self.boite_et_titre(board_id, id)?.top;
        let (x, y) = match ou {
            Some(xy) => xy,
            None if self.maison_de(board_id, id).as_deref() == Some(m) => (boite.left, boite.top),
            None => {
                let (x, y) = self.place_pour_un_agent(board_id, Some(m))?;
                (x, y + titre)
            }
        };
        self.rattacher(board_id, id, Some(m))?;
        let vue = Rect::new(x, y - titre, boite.width, boite.height + titre);
        // Ce dont il débordait déjà de la marge ne le repousse pas.
        let (dx, dy) = self.dans_la_marge(board_id, m, vue);
        let [g, h, ..] = (tableau.debords(id, m).unwrap_or_default()).map(|d| d.max(0.0));
        let xy = (x + (dx - g).max(0.0), y + (dy - h).max(0.0));
        let depuis = (bougent, Some(tableau));
        let place = self.glisser_a_sa_place(board_id, depuis, xy, Maison::Dite(m))?;
        let vue = self.boite_et_titre(board_id, id)?;
        let vue = self.sans_son_debord(board_id, (id, vue), m, tableau);
        self.agrandir_la_membrane_pour(board_id, m, vue)?;
        Ok(place)
    }

    /// **Là où il demande, si c'est libre ; sinon la place libre la plus proche** (PLACE-1) : ni sur un voisin, ni à cheval
    /// sur une membrane. Ce qu'une membrane emporte ne gêne pas, ni ce qui bougera après lui. Sur ce que l'œil en voit (🐞 94) : le titre d'une membrane
    /// compte, au-dessus de sa boîte. Le nœud, premier de
    /// `bougent`, est la sélection.
    fn glisser_a_sa_place(
        &mut self,
        board_id: &str,
        (bougent, tableau): (&[&str], Option<&Avant>),
        (x, y): (f64, f64),
        maison: Maison<'_>,
    ) -> Result<Place, Refus> {
        let id = bougent[0];
        let boite = self.boite_a_deplacer(board_id, id)?;
        let vue = self.boite_et_titre(board_id, id)?;
        let titre = boite.top - vue.top;
        // Redite à l'arrondi près, c'est sa place.
        let (x, y) = match boite.est_en((x, y)) {
            true => (boite.left, boite.top),
            false => (x, y),
        };
        let voulue = Rect::new(x, y - titre, boite.width, boite.height + titre);
        let chez = match maison {
            Maison::Dite(m) => Some(m),
            _ => None,
        };
        // Rattaché, il est déjà chez elle : c'est là que sa place se cherche.
        let monde = self.minimisee_autour(board_id, id)?;
        let ou = (chez, monde.as_deref());
        let deja = tableau.map_or_else(Deja::default, |t| t.deja(id, vue, ou));
        let place = self.place_libre_depuis(board_id, voulue, maison, (bougent, &deja))?;
        self.move_selected(board_id, place.x - boite.left, place.y + titre - boite.top);
        Ok(place)
    }

    /// **Un nœud qu'un autre vient de recouvrir s'écarte** vers la place libre la plus proche (PLACE-1), sans changer de membrane.
    /// Faux s'il n'a pas pu bouger : une photo verrouillée.
    pub(in crate::store) fn ecarter(&mut self, board_id: &str, id: &str) -> bool {
        let maison = self.maison_de(board_id, id);
        let maison = maison.as_deref().map_or(Maison::Aucune, Maison::Dite);
        let Ok(la) = self.boite_a_deplacer(board_id, id) else {
            return false;
        };
        self.choisir_ce_qui_bouge(board_id, id).is_ok()
            && (self.glisser_a_sa_place(board_id, (&[id], None), (la.left, la.top), maison)).is_ok()
    }

    /// La boîte de ce nœud, et le titre au-dessus d'elle si c'est une membrane.
    pub(super) fn boite_et_titre(&self, board_id: &str, id: &str) -> Result<Rect, Refus> {
        let boite = self.boite_a_deplacer(board_id, id)?;
        let encre = (self.project.annotation(board_id, id))
            .filter(|a| matches!(a, Annotation::Membrane { .. }))
            .map(Annotation::encre);
        let titre = encre.map_or(0.0, |e| boite.top - e.top);
        Ok(Rect::new(
            boite.left,
            boite.top - titre,
            boite.width,
            boite.height + titre,
        ))
    }

    /// La boîte d'une photo, d'un dossier ou d'un autre nœud.
    pub(in crate::store) fn boite_a_deplacer(
        &self,
        board_id: &str,
        id: &str,
    ) -> Result<Rect, Refus> {
        (self.image(board_id, id).map(|i| i.rect()))
            .or_else(|| self.boite_d_un_dossier(board_id, id))
            .map_or_else(|| self.boite_d_un_noeud(board_id, id), Ok)
    }

    /// La membrane où ce nœud habite.
    pub(in crate::store) fn maison_de(&self, board_id: &str, id: &str) -> Option<String> {
        match self.image(board_id, id) {
            Some(i) => i.membrane_id.clone(),
            None => (self.project.annotation(board_id, id)?.membrane_id()).map(str::to_string),
        }
    }

    /// La minimisée dont le dedans porte ce nœud ; aucune, il est dans le monde.
    pub(in crate::store) fn minimisee_autour(
        &self,
        board_id: &str,
        id: &str,
    ) -> Result<Option<String>, Refus> {
        let cadres = self.cadres(board_id)?;
        Ok(cadres.membrane(cadres.du_noeud(id)).map(str::to_string))
    }

    /// La boîte d'un dossier de ce tableau, s'il en est un.
    fn boite_d_un_dossier(&self, board_id: &str, id: &str) -> Option<Rect> {
        let b = self.project.boards.iter().find(|b| b.id == board_id)?;
        b.folders.iter().find(|f| f.id == id).map(|f| f.rect())
    }
}

fn fleche_tenue(a: &Annotation) -> bool {
    matches!(
        a,
        Annotation::Arrow {
            source_id: Some(_),
            target_id: Some(_),
            ..
        }
    )
}

/// Un nœud dont une IA donne la taille ; une photo garde sa forme, une flèche n'en a pas.
fn se_taille(a: &Annotation) -> bool {
    !matches!(a, Annotation::Arrow { .. })
}

#[cfg(test)]
#[path = "deplacer_tests.rs"]
mod tests;
