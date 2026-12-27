//! **Rien ne se perd au retour, même refusé** : ce que la fusion voulait se compare à ce qui est là. Une édition que le
//! document refuse ne disparaît pas sans un mot : ce qu'elle portait se pose, et l'écran le dit.

use crate::store::images::ECART_D_UNE_COPIE;
use crate::store::journal::fusion_projet::fondre_le_document;
use crate::store::journal::partage::ramasser_les_fleches_orphelines;
use crate::store::journal::{Edit, Slot};
use crate::store::rideau_ouvert::fiches_de;
use crate::store::Store;
use crate::types::{Annotation, Board, MembraneCurtain, Project};

/// Les éditions qui mènent d'un document à l'autre, prises par le nom.
fn chemin(de: &Project, vers: &Project) -> Vec<Edit> {
    fondre_le_document(de, vers, de).a_envoyer
}

/// **Ce tableau de la salle, regardé d'ici** : tout est à elle, sauf ma vue et mes signets, qu'elle n'a jamais eus — les siens
/// sont ceux de qui l'a ouverte.
///
/// Chaque champ est nommé, sans `..` : un champ ajouté au tableau ne compile pas ici tant qu'on n'a pas dit à qui il est.
fn regarde_d_ici(la_bas: &Board, ici: &Board) -> Board {
    let Board {
        id,
        name,
        images,
        annotations,
        folders,
        panels,
        storyboards,
        zones,
        viewport: _,
        bookmarks: _,
        created_at,
        updated_at,
    } = la_bas.clone();
    Board {
        id,
        name,
        images,
        annotations,
        folders,
        panels,
        storyboards,
        zones,
        viewport: ici.viewport,
        bookmarks: ici.bookmarks.clone(),
        created_at,
        updated_at,
    }
}

/// **Les rideaux de chaque membrane, dans l'ordre où ils sont ici** : leur ordre n'est pas un travail à garder. Compté comme
/// tel, il posait à côté une seconde membrane.
fn dans_l_ordre_d_ici(voulu: &mut Project, ici: &Project) {
    for note in voulu.boards.iter_mut().flat_map(|b| &mut b.annotations) {
        let Annotation::Membrane { id, curtains, .. } = note else {
            continue;
        };
        let mut notes = ici.boards.iter().flat_map(|b| &b.annotations);
        let la = notes.find(|a| a.id() == id).map_or(&[][..], fiches_de);
        let rang = |c: &MembraneCurtain| la.iter().position(|d| d.id == c.id);
        curtains.sort_by_key(|c| rang(c).unwrap_or(la.len()));
    }
}

impl Store {
    /// **Le document devient celui de la salle**, nœud par nœud ; un tableau qui n'est pas encore le sien ensuite, ordre
    /// compris, est pris entier — sauf d'où je le regarde. Rend combien l'ont été.
    pub(super) fn devenir_la_salle(&mut self, la_bas: &Project) -> usize {
        let ecrits = self.journal.a_ecrire();
        self.appliquer_par_le_nom(chemin(&self.project, la_bas));
        let mut entiers = Vec::new();
        for (rang, ici) in self.project.boards.iter_mut().enumerate() {
            let Some(voulu) = la_bas.boards.iter().find(|b| b.id == ici.id) else {
                continue;
            };
            let voulu = regarde_d_ici(voulu, ici);
            if *ici != voulu {
                let avant = std::mem::replace(ici, voulu.clone());
                entiers.push(Edit::Board {
                    slot: Slot::changed(rang, avant, voulu),
                });
            }
        }
        let combien = entiers.len();
        self.record_as_one_gesture(entiers);
        self.journal.sont_de_la_salle(ecrits);
        combien
    }

    /// **Ce qui est à moi se pose** ; rend combien d'éléments ont été gardés autrement. D'un lecteur, il ne reste que ce qui vit
    /// dans ses rideaux personnels : cela se garde ici, et rien n'en part.
    pub(super) fn garder_mon_travail(
        &mut self,
        edits: Vec<Edit>,
        voulu: Project,
        ecrivain: bool,
    ) -> usize {
        if ecrivain {
            return self.poser_mon_travail(edits, voulu);
        }
        let mut gardes = 0;
        self.sans_le_dire(|s| gardes = s.poser_mon_travail(edits, voulu));
        gardes
    }

    /// **Mon geste du retour** : ces éditions, puis ce qu'elles n'ont pas pu poser de ce que la fusion voulait, en un seul
    /// geste. Rend combien d'éléments ont été gardés ainsi.
    fn poser_mon_travail(&mut self, edits: Vec<Edit>, mut voulu: Project) -> usize {
        ramasser_les_fleches_orphelines(&mut voulu);
        self.begin_live_edit();
        self.appliquer_par_le_nom(edits);
        dans_l_ordre_d_ici(&mut voulu, &self.project);
        let manque = chemin(&self.project, &voulu);
        let gardes: Vec<Edit> = (manque.into_iter().filter_map(|e| self.garder(e))).collect();
        let combien = gardes.len();
        self.record_as_one_gesture(gardes);
        self.end_live_edit();
        combien
    }

    /// **Ce qui manque se pose**, sans chercher une place qui pourrait manquer aussi : à la fin de son tableau, ou du premier.
    /// Ce qui est là, mais autrement, garde sa version d'ici à côté. Un retrait refusé n'est pas un travail perdu.
    fn garder(&mut self, manque: Edit) -> Option<Edit> {
        match manque {
            Edit::Board { slot } if slot.before.is_none() => {
                let boards = &mut self.project.boards;
                boards.push(*slot.after?);
                Some(Edit::Board {
                    slot: Slot::inserted(boards.len() - 1, boards.last()?.clone()),
                })
            }
            Edit::Image { board, slot } => {
                let mut photo = *slot.after?;
                if slot.before.is_some() {
                    photo.id = self.generate_id("img");
                    photo.x += photo.width + ECART_D_UNE_COPIE;
                }
                let b = self.tableau_ou_premier(&board)?;
                b.images.push(photo.clone());
                Some(Edit::Image {
                    board: b.id.clone(),
                    slot: Slot::inserted(b.images.len() - 1, photo),
                })
            }
            Edit::Annotation { board, slot } => {
                let mut note = *slot.after?;
                if slot.before.is_some() {
                    note.set_id(self.generate_id("ann"));
                    note.translate(note.bounds().width + ECART_D_UNE_COPIE, 0.0);
                }
                let b = self.tableau_ou_premier(&board)?;
                b.annotations.push(note.clone());
                Some(Edit::Annotation {
                    board: b.id.clone(),
                    slot: Slot::inserted(b.annotations.len() - 1, note),
                })
            }
            Edit::Folder { board, slot } if slot.before.is_none() => {
                let dossier = *slot.after?;
                let b = self.tableau_ou_premier(&board)?;
                b.folders.push(dossier.clone());
                Some(Edit::Folder {
                    board: b.id.clone(),
                    slot: Slot::inserted(b.folders.len() - 1, dossier),
                })
            }
            _ => None,
        }
    }

    fn tableau_ou_premier(&mut self, id: &str) -> Option<&mut Board> {
        let boards = &mut self.project.boards;
        let ou = boards.iter().position(|b| b.id == id).unwrap_or(0);
        boards.get_mut(ou)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn textes(s: &Store) -> Vec<String> {
        let notes = s.project.boards.iter().flat_map(|b| &b.annotations);
        let texte = |a: &Annotation| match a {
            Annotation::Text { text, .. } => Some(text.clone()),
            _ => None,
        };
        let mut t: Vec<String> = notes.filter_map(texte).collect();
        t.sort();
        t
    }

    /// Le document voulu a une note de plus et une autre récrite ; les éditions qui devaient y mener sont toutes refusées :
    /// l'une vise un nœud que personne n'a, l'autre un tableau absent.
    #[test]
    fn retour_un_refus_que_rien_ne_prevoyait_garde_le_travail_d_ici() {
        let mut s = Store::new("x");
        let main = s.project.boards[0].id.clone();
        s.add_annotation(
            &main,
            Annotation::text("la", 0.0, 0.0, "la version de la salle"),
        );
        let mut voulu = s.project.clone();
        voulu.boards[0].annotations[0] = Annotation::text("la", 0.0, 0.0, "la mienne");
        voulu.boards[0]
            .annotations
            .push(Annotation::text("neuve", 0.0, 90.0, "deux heures"));
        let refusees = vec![
            Edit::Annotation {
                board: main.clone(),
                slot: Slot::changed(
                    7,
                    Annotation::text("personne", 0.0, 0.0, "a"),
                    Annotation::text("personne", 0.0, 0.0, "b"),
                ),
            },
            Edit::Annotation {
                board: "absent".into(),
                slot: Slot::inserted(0, Annotation::text("neuve", 0.0, 90.0, "deux heures")),
            },
        ];
        assert_eq!(s.poser_mon_travail(refusees, voulu), 2);
        assert_eq!(
            textes(&s),
            ["deux heures", "la mienne", "la version de la salle"]
        );
        let notes = &s.project.boards[0].annotations;
        let noms: std::collections::HashSet<&str> = notes.iter().map(Annotation::id).collect();
        assert_eq!(noms.len(), 3, "à côté, sous un nom à elle");
        assert!(s.undo(), "un geste, qui se défait d'un coup");
        assert_eq!(textes(&s), ["la version de la salle"]);
    }

    /// Le même ordre que la salle, pas seulement les mêmes nœuds : sinon chacun verrait une note différente devant.
    #[test]
    fn retour_le_document_prend_l_ordre_de_la_salle() {
        let mut s = Store::new("x");
        let main = s.project.boards[0].id.clone();
        for id in ["a", "b", "c"] {
            s.add_annotation(&main, Annotation::text(id, 0.0, 0.0, id));
        }
        let mut salle = s.project.clone();
        salle.boards[0].annotations.rotate_left(1);
        assert_eq!(s.devenir_la_salle(&salle), 1);
        assert_eq!(s.project.boards, salle.boards);
        assert_eq!(s.devenir_la_salle(&salle), 0);
    }
}
