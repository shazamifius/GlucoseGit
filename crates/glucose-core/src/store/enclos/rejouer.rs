//! **Le juge** (ENCLOS-2) : ce que l'IA a changé dans son petit document, refait dans le vrai — en un
//! geste d'agent, ou pas du tout.
//!
//! Un nœud se refait champ par champ (FUSION-132) : un champ que le petit document cache garde la valeur
//! du vrai. Un nœud neuf se range devant le même voisin que dans le petit ; un ordre changé se refait
//! dans les places que ses nœuds occupaient, sans bouger ceux qu'elle ne voit pas.

use super::masque::{photo_sous_ses_vrais_noms, sous_ses_vrais_noms};
use super::noms::Noms;
use super::{ce_qu_elle_ecrit, est_une_membrane, Acces, Petit};
use crate::geometry::Rect;
use crate::membrane_space::{items_of_board, overlaps, parent_map};
use crate::store::agents::Refus;
use crate::store::journal::par_propriete::ParPropriete;
use crate::store::journal::partage::Nomme;
use crate::store::journal::{Edit, Slot};
use crate::store::Store;
use crate::types::{Annotation, Board, BoardImage, Id, Project};
use std::collections::{BTreeSet, HashSet};

/// Les nœuds d'un tableau.
type Noeuds = (Vec<BoardImage>, Vec<Annotation>);

/// **Ce que l'appel a changé**, sous les vrais noms.
#[derive(Default)]
struct Ecart {
    photos: Vec<(BoardImage, BoardImage)>,
    notes: Vec<(Annotation, Annotation)>,
    neufs: HashSet<Id>,
    retires: HashSet<Id>,
}

impl Store {
    /// **Refait dans ce document ce qu'une IA a fait dans le sien** : tout, ou rien et pourquoi. Un seul
    /// `Ctrl+Z` le défait.
    pub fn rejouer_de_l_enclos(&mut self, acces: &Acces, petit: Petit) -> Result<(), Refus> {
        let maintenant = self.petit_document(acces).ok_or(Refus::SansMembrane)?;
        if maintenant.avant != petit.avant || maintenant.noms != petit.noms {
            return Err(Refus::MembraneBouge);
        }
        let Petit {
            store,
            mut avant,
            mut noms,
            chez: _,
        } = petit;
        let mut apres = store.project;
        let (anciens, neufs) = (sortir(&mut avant)?, sortir(&mut apres)?);
        // Le reste d'un petit document n'est pas à elle : ses tableaux, ses domaines, son nom.
        if avant != apres {
            return Err(Refus::PasPermis);
        }
        if anciens == neufs {
            return Ok(());
        }
        let ecart = self.ecart(&acces.marque, &mut noms, (&anciens, &neufs));
        // Un geste qui touche au rideau d'un autre se défait en finissant : c'est un refus, et ni ce rideau ni son nom ne se
        // disent à elle. Ce que l'utilisateur doit encore lire d'un geste à lui l'attend.
        let a_lui = (self.rideau_refuse.take(), self.rideau_retenu.take());
        let fait = self.geste_d_agent(|s| {
            let avant = s.tableau_de(acces)?.clone();
            let chez = ce_qu_elle_ecrit(&avant, acces);
            if chez.is_empty() {
                return Err(Refus::LectureSeule);
            }
            s.refaire(
                &acces.tableau,
                &ecart,
                &sous_leurs_vrais_noms(&neufs, &noms),
            )?;
            s.juger_les_editions(acces, &ecart, &chez)?;
            s.juger_ses_membranes(acces, &avant)?;
            // Ce qu'elle lira au prochain appel est exactement ce qu'elle a laissé.
            let mut fin = s.petit_document(acces).ok_or(Refus::PasPermis)?;
            if sortir(&mut fin.avant)? != neufs {
                return Err(Refus::PasPermis);
            }
            // Rien ne s'écrit après le juge.
            s.sans_suite();
            Ok(())
        });
        let refuse = std::mem::replace(&mut self.rideau_refuse, a_lui.0);
        let retenu = std::mem::replace(&mut self.rideau_retenu, a_lui.1);
        match refuse.is_some() || retenu.is_some() {
            true => Err(Refus::PasPermis),
            false => fait,
        }
    }

    fn tableau_de(&self, acces: &Acces) -> Result<&Board, Refus> {
        self.board(&acces.tableau).ok_or(Refus::SansMembrane)
    }

    /// Compare les deux états, et donne leur vrai nom aux nœuds neufs.
    fn ecart(
        &mut self,
        marque: &str,
        noms: &mut Noms,
        (avant, apres): (&Noeuds, &Noeuds),
    ) -> Ecart {
        let mut e = Ecart::default();
        let donnes = self.noms_de_la_marque(marque);
        for id in noms_de(apres) {
            if noms.vrai(id).is_none() {
                let vrai = noms.nommer(id, marque, |v| self.id_exists(v) || donnes.contains(v));
                self.retenir_l_id(&vrai);
                e.neufs.insert(vrai);
            }
        }
        let la: HashSet<&str> = noms_de(apres).collect();
        e.retires = (noms_de(avant).filter(|id| !la.contains(id)))
            .filter_map(|id| noms.vrai(id).cloned())
            .collect();
        let photo = |i| photo_sous_ses_vrais_noms(i, noms);
        e.photos = (changes(&avant.0, &apres.0).into_iter())
            .map(|(a, b)| (photo(a), photo(b)))
            .collect();
        let note = |a| sous_ses_vrais_noms(a, noms);
        e.notes = (changes(&avant.1, &apres.1).into_iter())
            .map(|(a, b)| (note(a), note(b)))
            .collect();
        e
    }

    /// **Refait l'écart** : les nœuds changés, ceux qui partent, ceux qui arrivent, à leur rang. Par les
    /// portes de la main : les flèches qu'elle ne voit pas suivent ses nœuds comme sous un doigt.
    fn refaire(&mut self, t: &str, e: &Ecart, apres: &Noeuds) -> Result<(), Refus> {
        // Écrire un nœud fait suivre ses flèches : ce que chacune doit être se lit avant.
        let mut notes = Vec::with_capacity(e.notes.len());
        for (a, b) in &e.notes {
            let la = self.project.annotation(t, a.id());
            notes.push(fondre(la, a, b)?);
        }
        for (a, b) in &e.photos {
            let photo = fondre(self.image(t, &a.id), a, b)?;
            self.update_image(t, &a.id, |i| *i = photo);
        }
        let (fleches, boites): (Vec<_>, Vec<_>) =
            (notes.into_iter()).partition(|a| matches!(a, Annotation::Arrow { .. }));
        for a in boites {
            let id = a.id().to_string();
            if let Some(texte) = a.own_text() {
                self.ecrire_le_texte(t, &id, &texte);
            }
            self.update_annotation(t, &id, |ici| *ici = a);
        }
        let partent: Vec<&str> = e.retires.iter().map(String::as_str).collect();
        self.remove_images(t, &partent);
        self.retirer_les_annotations(&partent);
        self.ranger_les_photos(t, &apres.0, &e.neufs);
        self.ranger_les_notes(t, &apres.1, &e.neufs);
        self.poser_les_fleches(t, fleches);
        Ok(())
    }

    /// **Chaque flèche prend l'état du petit document, et n'en entraîne aucune autre** : celle qui en vise une a déjà suivi dans le
    /// petit si elle devait suivre, et la pousser une seconde fois ferait refuser le geste entier.
    fn poser_les_fleches(&mut self, t: &str, fleches: Vec<Annotation>) {
        for a in fleches {
            let Some(b) = self.project.boards.iter_mut().find(|b| b.id == t) else {
                return;
            };
            let Some(rang) = b.annotations.iter().position(|ici| ici.id() == a.id()) else {
                continue;
            };
            let avant = std::mem::replace(&mut b.annotations[rang], a.clone());
            let slot = Slot::changed(rang, avant, a);
            let board = t.to_string();
            self.record_edit(Edit::Annotation { board, slot });
        }
    }

    fn ranger_les_photos(&mut self, t: &str, apres: &[BoardImage], neufs: &HashSet<Id>) {
        let edits = match self.project.boards.iter_mut().find(|b| b.id == t) {
            Some(b) => ranger(&mut b.images, apres, neufs),
            None => return,
        };
        for slot in edits {
            let board = t.to_string();
            self.record_edit(Edit::Image { board, slot });
        }
    }

    fn ranger_les_notes(&mut self, t: &str, apres: &[Annotation], neufs: &HashSet<Id>) {
        let edits = match self.project.boards.iter_mut().find(|b| b.id == t) {
            Some(b) => ranger(&mut b.annotations, apres, neufs),
            None => return,
        };
        for slot in edits {
            let board = t.to_string();
            self.record_edit(Edit::Annotation { board, slot });
        }
    }

    /// **Chaque édition nomme un nœud de sa membrane**, avant et après. Une flèche qui sort de chez elle
    /// ne fait que suivre le nœud qu'elle tient, ou partir avec lui.
    fn juger_les_editions(
        &self,
        acces: &Acces,
        e: &Ecart,
        avant: &HashSet<Id>,
    ) -> Result<(), Refus> {
        let ici = self.board(&acces.tableau).ok_or(Refus::PasPermis)?;
        let apres = ce_qu_elle_ecrit(ici, acces);
        // Un nœud à elle le reste, ou s'en va : ranger l'un des siens dans une membrane qu'elle ne fait que lire, c'est y écrire (552).
        let chez = |id: &str| match apres.contains(id) {
            true => avant.contains(id) || e.neufs.contains(id),
            false => avant.contains(id) && e.retires.contains(id),
        };
        let edits = self.journal.en_cours().map_or(&[][..], |(_, e)| e);
        let permis = edits.iter().all(|edit| match edit {
            Edit::Image { board, slot } => {
                *board == acces.tableau && {
                    let mut noms = slot.before.iter().chain(&slot.after);
                    noms.all(|i| chez(&i.id))
                }
            }
            Edit::Annotation { board, slot } => {
                *board == acces.tableau
                    && match (slot.before.as_deref(), slot.after.as_deref()) {
                        (None, Some(b)) => chez(b.id()),
                        (Some(a), b) => {
                            chez(a.id())
                                || une_fleche_suit(a, b, &|n| avant.contains(n), &e.retires)
                        }
                        (None, None) => true,
                    }
            }
            _ => false,
        });
        permis.then_some(()).ok_or(Refus::PasPermis)
    }

    /// Chaque membrane qu'on lui a ouverte se juge, même rangée dans une autre des siennes.
    fn juger_ses_membranes(&self, acces: &Acces, avant: &Board) -> Result<(), Refus> {
        let ouvertes: BTreeSet<&Id> = acces.reglages.iter().flat_map(|o| &o.ecrites).collect();
        (ouvertes.into_iter())
            .filter(|m| est_une_membrane(avant, m))
            .try_for_each(|m| self.juger_la_membrane(acces, m, avant))
    }

    /// **Sa membrane reste ce qu'elle est** — son titre, sa place, ses réglages. Elle ne fait que grandir avec ce
    /// qu'elle porte, de tous côtés, tant qu'elle ne touche à rien de neuf : un voisin avalé deviendrait lisible.
    fn juger_la_membrane(&self, acces: &Acces, sienne: &str, avant: &Board) -> Result<(), Refus> {
        let ici = self.tableau_de(acces)?;
        let membrane = |b: &Board| b.annotation(sienne).cloned();
        let (Some(a), Some(mut b)) = (membrane(avant), membrane(ici)) else {
            return Err(Refus::PasPermis);
        };
        let (ancien, neuf) = (a.bounds(), b.bounds());
        if let (
            Annotation::Membrane {
                x,
                y,
                width,
                height,
                ..
            },
            Annotation::Membrane {
                x: gauche,
                y: haut,
                width: l,
                height: h,
                ..
            },
        ) = (&a, &mut b)
        {
            (*l, *h) = (*width, *height);
            // Grandie vers le haut ou la gauche, elle porte encore tout ce qu'elle portait : un nœud qui grandit y pousse ses
            // voisins de tous côtés (🐞 466).
            if neuf.contains_rect(ancien) {
                (*gauche, *haut) = (*x, *y);
            }
        }
        if a != b {
            return Err(Refus::PasPermis);
        }
        if neuf == ancien {
            return Ok(());
        }
        let chez = ce_qu_elle_ecrit(ici, acces);
        let items = items_of_board(ici);
        let parents = parent_map(&items);
        let mut autour: HashSet<&str> = HashSet::new();
        let mut la = sienne;
        while let Some(p) = parents.get(la) {
            autour.insert(p);
            la = p;
        }
        let dossiers = ici.folders.iter().map(|f| (f.id.as_str(), f.rect()));
        let voisins = (items.iter().map(|i| (i.id.as_str(), i.rect()))).chain(dossiers);
        let gene = |(id, r): (&str, Rect)| match autour.contains(id) {
            true => r.contains_rect(ancien) && !r.contains_rect(neuf),
            false => !chez.contains(id) && overlaps(r, neuf) && !overlaps(r, ancien),
        };
        match voisins.into_iter().any(gene) {
            true => Err(Refus::PasDePlace),
            false => Ok(()),
        }
    }
}

/// Les nœuds d'un petit document, sortis de lui : ce qui reste ne change pas d'un appel à l'autre.
fn sortir(petit: &mut Project) -> Result<Noeuds, Refus> {
    petit.ramenes = Default::default();
    let ici = petit.boards.first_mut().ok_or(Refus::PasPermis)?;
    let images = std::mem::take(&mut ici.images);
    Ok((images, std::mem::take(&mut ici.annotations)))
}

fn noms_de((images, notes): &Noeuds) -> impl Iterator<Item = &str> {
    (images.iter().map(Nomme::nom)).chain(notes.iter().map(Nomme::nom))
}

fn sous_leurs_vrais_noms((images, notes): &Noeuds, noms: &Noms) -> Noeuds {
    let images = images.iter().map(|i| photo_sous_ses_vrais_noms(i, noms));
    let notes = notes.iter().map(|a| sous_ses_vrais_noms(a, noms));
    (images.collect(), notes.collect())
}

/// Les éléments qui sont des deux côtés, et autrement.
fn changes<'a, T: Nomme + PartialEq>(avant: &'a [T], apres: &'a [T]) -> Vec<(&'a T, &'a T)> {
    let la: std::collections::HashMap<&str, &T> = apres.iter().map(|e| (e.nom(), e)).collect();
    (avant.iter())
        .filter_map(|a| Some((a, *la.get(a.nom())?)))
        .filter(|(a, b)| a != b)
        .collect()
}

/// Le nœud du vrai document, avec les champs que l'appel a changés.
fn fondre<T: ParPropriete>(ici: Option<&T>, avant: &T, apres: &T) -> Result<T, Refus> {
    let (fondu, pris) = T::fondre(ici.ok_or(Refus::MembraneBouge)?, avant, apres);
    match pris.is_empty() {
        true => Ok(fondu),
        false => Err(Refus::MembraneBouge),
    }
}

/// **Range une liste du vrai document comme le petit** : les nœuds qu'elle voit reprennent, dans son
/// ordre à elle, les places qu'ils occupaient ; un neuf se met juste sous le voisin qu'il a au-dessus,
/// tout en haut s'il n'en a pas. Rend ce qui a bougé.
fn ranger<T: Nomme + Clone>(liste: &mut Vec<T>, apres: &[T], neufs: &HashSet<Id>) -> Vec<Slot<T>> {
    let voulus: Vec<&str> = (apres.iter().map(Nomme::nom))
        .filter(|n| !neufs.contains(*n))
        .collect();
    let la: HashSet<&str> = voulus.iter().copied().collect();
    let mut suite = voulus.into_iter();
    let mut ordre: Vec<String> = (liste.iter().map(Nomme::nom))
        .map(|n| match la.contains(n) {
            true => suite.next().unwrap_or(n).to_string(),
            false => n.to_string(),
        })
        .collect();
    let mut au_dessus: Option<&str> = None;
    for e in apres.iter().rev() {
        if neufs.contains(e.nom()) {
            let rang = au_dessus.and_then(|n| ordre.iter().position(|o| o == n));
            ordre.insert(rang.unwrap_or(ordre.len()), e.nom().to_string());
        }
        au_dessus = Some(e.nom());
    }
    let mut slots = Vec::new();
    // Les siens qui changent de place sortent tous, puis reviennent : ce qu'elle ne voit pas ne bouge pas.
    let anciens: Vec<&String> = ordre.iter().filter(|n| !neufs.contains(*n)).collect();
    let deplaces: Vec<usize> = (0..liste.len())
        .filter(|&r| anciens.get(r).is_some_and(|n| liste[r].nom() != *n))
        .collect();
    let mut sortis = std::collections::HashMap::new();
    for &rang in deplaces.iter().rev() {
        let element = liste.remove(rang);
        slots.push(Slot::removed(rang, element.clone()));
        sortis.insert(element.nom().to_string(), element);
    }
    let reviennent = (deplaces.iter())
        .filter_map(|&r| Some((r, sortis.remove(anciens[r])?)))
        .collect::<Vec<_>>();
    let arrivent = (ordre.iter().enumerate())
        .filter(|(_, n)| neufs.contains(*n))
        .filter_map(|(r, n)| Some((r, apres.iter().find(|e| e.nom() == n)?.clone())));
    for (rang, element) in reviennent.into_iter().chain(arrivent) {
        liste.insert(rang, element.clone());
        slots.push(Slot::inserted(rang, element));
    }
    slots
}

/// **Une flèche ne fait que suivre** : tenue par un nœud de chez elle, elle part avec un nœud retiré, ou
/// ne change que de points et de passages. Son texte, ses bouts, sa couleur ne sont pas à cette IA.
fn une_fleche_suit(
    a: &Annotation,
    b: Option<&Annotation>,
    chez: &dyn Fn(&str) -> bool,
    retires: &HashSet<Id>,
) -> bool {
    let Annotation::Arrow {
        source_id,
        target_id,
        ..
    } = a
    else {
        return false;
    };
    let mut bouts = source_id.iter().chain(target_id);
    let Some(b) = b else {
        return bouts.any(|n| retires.contains(n));
    };
    bouts.any(|n| chez(n)) && sans_ses_points(a) == sans_ses_points(b)
}

fn sans_ses_points(a: &Annotation) -> Annotation {
    let mut nue = a.clone();
    if let Annotation::Arrow {
        x,
        y,
        x2,
        y2,
        waypoints,
        source_text_sel,
        target_text_sel,
        ..
    } = &mut nue
    {
        (*x, *y, *x2, *y2) = (0.0, 0.0, 0.0, 0.0);
        waypoints.clear();
        (*source_text_sel, *target_text_sel) = (None, None);
    }
    nue
}
