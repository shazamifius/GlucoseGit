//! **Une place qui suit ce qu'on écrit autour d'elle** (🐞 305, fiche 553).
//!
//! # PLACE-1 — le résultat se lit dans l'ordre des gestes
//!
//! Un texte collé peut arriver dix secondes après son `Ctrl+V`. Entre-temps on a continué d'écrire, et sa place a
//! bougé. Chaque geste laisse donc une [`Retouche`], et deux règles la suivent, selon qui est venu le premier :
//!
//! * **plus récente que la place**, elle s'écrit à sa droite ([`Retouche::suivre`]) ;
//! * **plus ancienne que ce point** — un collage qui arrive enfin, le curseur —, elle le pousse
//!   ([`Retouche::pousser`]).

use super::Selection;

/// Ce qu'un geste a changé dans un texte : `[debut, fin)` est devenu `ecrit` octets.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Retouche {
    debut: usize,
    fin: usize,
    ecrit: usize,
    /// Le geste portait sur une sélection : ce qu'elle entourait est parti avec elle.
    choisie: bool,
}

impl Retouche {
    /// Remplace `place` par `insert`.
    pub fn remplacer(texte: &mut String, place: Selection, insert: &str) -> Self {
        let place = place.clamped(texte);
        super::replace(texte, place, insert);
        Self {
            debut: place.start(),
            fin: place.end(),
            ecrit: insert.len(),
            choisie: !place.is_empty(),
        }
    }

    /// **Ce qu'un geste vient de faire**, lu dans le texte d'avant, sa sélection, et le texte d'après.
    ///
    /// Taper « a » parmi des « a » ne dit pas lequel est neuf : c'est la sélection d'avant qui le dit, sinon le
    /// curseur d'après, et la seule comparaison quand aucun des deux n'explique le geste (une annulation).
    pub fn du_geste(avant: &str, choisi: Selection, apres: &str, tete: usize) -> Self {
        let choisi = choisi.clamped(avant);
        let (debut, fin) = choisi.range();
        let tient = tete >= debut
            && apres.as_bytes().get(..debut) == Some(&avant.as_bytes()[..debut])
            && apres.as_bytes().get(tete..) == Some(&avant.as_bytes()[fin..]);
        if tient {
            return Self {
                debut,
                fin,
                ecrit: tete - debut,
                choisie: !choisi.is_empty(),
            };
        }
        let (a, b) = (avant.as_bytes(), apres.as_bytes());
        let suite = b.get(tete..).filter(|s| a.ends_with(s));
        let suite = suite.map_or_else(|| communs(a.iter().rev(), b.iter().rev()), <[u8]>::len);
        let (a, b) = (&a[..a.len() - suite], &b[..b.len() - suite]);
        let debut = communs(a.iter(), b.iter());
        Self {
            debut,
            fin: a.len(),
            ecrit: b.len() - debut,
            choisie: false,
        }
    }

    /// Où se retrouve un point d'après cette retouche.
    fn decaler(&self, point: usize) -> usize {
        point.max(self.fin) - self.fin + self.debut + self.ecrit
    }

    /// Un point **plus récent** qu'elle : à sa droite, dès qu'il ne la précède pas.
    fn pousser_un_point(&self, point: usize) -> usize {
        let avant = point < self.debut || (point == self.debut && self.debut < self.fin);
        if avant {
            point
        } else {
            self.decaler(point)
        }
    }

    /// Une sélection **plus récente** qu'elle.
    pub fn pousser(&self, choix: Selection) -> Selection {
        Selection {
            anchor: self.pousser_un_point(choix.anchor),
            head: self.pousser_un_point(choix.head),
        }
    }

    /// Une place **plus ancienne** qu'elle. `None` : le geste a emporté la place, et ce qui devait y venir.
    ///
    /// Ce qu'on vient d'écrire ne se fait jamais remplacer : d'une place retouchée, il ne reste que ce que la
    /// retouche a laissé.
    pub fn suivre(&self, place: Selection) -> Option<Selection> {
        let (debut, fin) = place.range();
        if self.choisie && self.debut <= debut && fin <= self.fin && self.debut < fin {
            return None;
        }
        let a_gauche = self.fin <= debut && (self.debut < debut || debut < fin);
        let (debut, fin) = if a_gauche {
            (self.decaler(debut), self.decaler(fin))
        } else if self.debut >= fin {
            (debut, fin)
        } else if debut < self.debut {
            let reste = fin.saturating_sub(self.fin);
            (debut, self.debut + if self.ecrit == 0 { reste } else { 0 })
        } else if fin <= self.fin {
            (self.debut, self.debut)
        } else {
            (self.decaler(debut), self.decaler(fin))
        };
        Some(Selection::spanning(debut, fin))
    }
}

/// Combien d'octets deux textes ont en commun, dans ce sens.
fn communs<'a>(a: impl Iterator<Item = &'a u8>, b: impl Iterator<Item = &'a u8>) -> usize {
    a.zip(b).take_while(|(a, b)| a == b).count()
}

#[cfg(test)]
mod tests;
