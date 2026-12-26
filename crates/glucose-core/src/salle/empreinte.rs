//! **L'empreinte d'un canevas partagé** (EMPREINTE-1, fiche 593 § 10) : un nombre par tableau, le même chez tous ceux qui voient
//! la même chose. Deux canevas qui diffèrent sans que personne le sache, c'est le pire défaut d'un canevas partagé.
//!
//! **C'est une somme** : l'empreinte d'un tableau est la somme de celles de ses nœuds. L'ordre des piles n'y compte donc pas, et
//! un nœud qui change ne demanderait que sa propre empreinte.
//!
//! **Ce qui n'y entre pas**, parce que deux Glucose d'accord peuvent y différer : ce qui reste ici (un rideau personnel, son
//! tableau), la hauteur d'un texte et le bout d'une flèche accrochée (chaque machine les mesure), ce qui est plus fin que le pas
//! du monde, les heures ; et les cases d'un storyboard, qu'une version d'avant le 🐞 385 lit autrement. Les champs sont nommés un à un : un champ de plus dans une version neuve ne la fait pas mentir.

use crate::monde::GRAIN;
use crate::store::journal::reste_ici::projet_pour_la_salle;
use crate::types::{Annotation, Board, BoardImage, CanvasFolder, Project};

/// Une empreinte qui s'écrit champ après champ (FNV-1a, 64 bits).
struct Trace(u64);

impl Trace {
    fn de(sorte: u8, id: &str) -> Self {
        let mut t = Self(0xcbf2_9ce4_8422_2325);
        t.octets(&[sorte]);
        t.mot(id);
        t
    }

    fn octets(&mut self, o: &[u8]) {
        for b in o {
            self.0 = (self.0 ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
        }
    }

    /// Sa longueur d'abord : « ab » puis « c » n'est pas « a » puis « bc ».
    fn mot(&mut self, m: &str) {
        self.octets(&(m.len() as u64).to_le_bytes());
        self.octets(m.as_bytes());
    }

    fn peut_etre(&mut self, m: Option<&str>) {
        self.octets(&[u8::from(m.is_some())]);
        self.mot(m.unwrap_or_default());
    }

    /// Une longueur du monde, au pas près.
    fn nombre(&mut self, v: f64) {
        self.octets(&((v / GRAIN).round() as i64).to_le_bytes());
    }

    /// Mêlée une dernière fois : des empreintes voisines ne s'annulent pas dans la somme.
    fn finie(self) -> u64 {
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
}

/// **L'empreinte de chaque tableau partagé** : celle de son nom, et la sienne. Dans l'ordre des noms, pour se comparer.
pub fn empreintes(projet: &Project) -> Vec<(u64, u64)> {
    let mut dites: Vec<(u64, u64)> = (projet_pour_la_salle(projet).boards.iter())
        .map(|b| (Trace::de(0, &b.id).finie(), d_un_tableau(b)))
        .collect();
    dites.sort_unstable();
    dites
}

fn d_un_tableau(b: &Board) -> u64 {
    let photos = b.images.iter().map(d_une_photo);
    let notes = b.annotations.iter().map(d_une_note);
    let dossiers = b.folders.iter().map(d_un_dossier);
    (photos.chain(notes).chain(dossiers)).fold(0, u64::wrapping_add)
}

fn d_une_photo(i: &BoardImage) -> u64 {
    let mut t = Trace::de(1, &i.id);
    t.peut_etre(i.membrane_id.as_deref());
    for v in [i.x, i.y, i.width, i.height] {
        t.nombre(v);
    }
    t.finie()
}

fn d_un_dossier(d: &CanvasFolder) -> u64 {
    let mut t = Trace::de(2, &d.id);
    t.mot(&d.name);
    t.mot(&d.child_board_id);
    for v in [d.x, d.y, d.width, d.height] {
        t.nombre(v);
    }
    t.finie()
}

fn d_une_note(a: &Annotation) -> u64 {
    let sorte = match a {
        Annotation::Text { .. } => 3,
        Annotation::Sticky { .. } => 4,
        Annotation::Arrow { .. } => 5,
        Annotation::Membrane { .. } => 6,
    };
    let mut t = Trace::de(sorte, a.id());
    t.peut_etre(a.membrane_id());
    match a {
        Annotation::Text {
            x, y, width, text, ..
        }
        | Annotation::Sticky {
            x, y, width, text, ..
        } => {
            t.nombre(*x);
            t.nombre(*y);
            t.nombre(width.unwrap_or(0.0));
            t.mot(text);
        }
        Annotation::Membrane {
            x,
            y,
            width,
            height,
            text,
            ..
        } => {
            for v in [*x, *y, *width, *height] {
                t.nombre(v);
            }
            t.peut_etre(text.as_deref());
        }
        Annotation::Arrow {
            x,
            y,
            x2,
            y2,
            text,
            predicate,
            source_id,
            target_id,
            ..
        } => {
            for (bout, (x, y)) in [(source_id, (x, y)), (target_id, (x2, y2))] {
                t.peut_etre(bout.as_deref());
                if bout.is_none() {
                    t.nombre(*x);
                    t.nombre(*y);
                }
            }
            t.peut_etre(text.as_deref());
            t.peut_etre(predicate.map(|p| p.as_str()));
        }
    }
    t.finie()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn projet() -> Project {
        let mut p = Project::new("p");
        let notes = &mut p.boards[0].annotations;
        notes.push(Annotation::text("a", 0.0, 0.0, "un"));
        notes.push(Annotation::text("b", 500.0, 0.0, "deux"));
        notes.push(Annotation::membrane("m", 0.0, 900.0, 400.0, 300.0));
        p
    }

    /// L'ordre des piles, la hauteur mesurée d'un texte et ce qui est plus fin que le pas ne changent rien.
    #[test]
    fn empreinte_594_ce_qui_peut_differer_ne_compte_pas() {
        let (p, mut q) = (projet(), projet());
        let notes = &mut q.boards[0].annotations;
        notes.reverse();
        for a in notes.iter_mut() {
            a.translate(GRAIN / 8.0, 0.0);
            if let Annotation::Text { height, .. } = a {
                *height = Some(777.0);
            }
        }
        q.boards[0].name = "autre".into();
        assert_eq!(empreintes(&p), empreintes(&q));
    }

    /// Chaque chose que l'œil voit la change : une place, un mot, une membrane, un nœud de moins, deux textes échangés.
    #[test]
    fn empreinte_594_ce_que_l_oeil_voit_la_change() {
        let p = projet();
        let changes: [fn(&mut Vec<Annotation>); 5] = [
            |n| n[0].translate(GRAIN, 0.0),
            |n| n[2].set_membrane_id(Some("m".into())),
            |n| {
                n.remove(1);
            },
            |n| {
                let (a, b) = (n[0].bounds(), n[1].bounds());
                n[0].move_to(b.left, b.top);
                n[1].move_to(a.left, a.top);
            },
            |n| {
                if let Annotation::Text { text, .. } = &mut n[0] {
                    text.push('e');
                }
            },
        ];
        for (i, change) in changes.iter().enumerate() {
            let mut q = p.clone();
            change(&mut q.boards[0].annotations);
            assert_ne!(empreintes(&p), empreintes(&q), "changement {i}");
        }
    }
}
