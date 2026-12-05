//! **Une case de liste, avant et après** — le cœur du journal (voir `journal`, « Le principe »).

/// Une case de liste, avec son contenu avant et après l'édition.
///
/// `Box` maintient la taille de [`Edit`] petite quelle que soit l'entité : sans lui, l'enum
/// prendrait la taille de sa plus grosse variante (512 octets pour une `Annotation`) dans
/// chaque entrée du journal, y compris pour les gestes qui ne la concernent pas.
#[derive(Debug, Clone, PartialEq)]
pub struct Slot<T> {
    /// Position dans la liste. Voir JRN-2 pour sa validité.
    pub index: usize,
    /// Contenu avant l'édition — `None` si l'élément n'existait pas.
    pub before: Option<Box<T>>,
    /// Contenu après l'édition — `None` si l'élément a disparu.
    pub after: Option<Box<T>>,
}

/// **Ce qui nomme un élément** d'une liste du journal : son identifiant. Une case se vérifie par
/// lui avant d'être retirée ou remplacée (JRN-6) — jamais par son contenu entier, qu'un champ
/// non enregistré ferait différer d'un document relu, et dont l'histoire ne se rejouerait plus.
pub trait Case {
    fn cle(&self) -> &str;
}

macro_rules! case_par_son_id {
    ($($t:ty),*) => {$(
        impl Case for $t {
            fn cle(&self) -> &str {
                &self.id
            }
        }
    )*};
}

case_par_son_id!(
    crate::types::Board,
    crate::types::Domain,
    crate::types::Preset,
    crate::types::BoardImage,
    crate::types::CanvasFolder,
    crate::types::StoryboardPanel,
    crate::types::Storyboard
);

impl Case for crate::types::Annotation {
    fn cle(&self) -> &str {
        self.id()
    }
}

impl<T> Slot<T> {
    /// Un élément apparaît.
    pub fn inserted(index: usize, value: T) -> Self {
        Self {
            index,
            before: None,
            after: Some(Box::new(value)),
        }
    }

    /// Un élément disparaît.
    pub fn removed(index: usize, value: T) -> Self {
        Self {
            index,
            before: Some(Box::new(value)),
            after: None,
        }
    }

    /// Un élément change.
    pub fn changed(index: usize, before: T, after: T) -> Self {
        Self {
            index,
            before: Some(Box::new(before)),
            after: Some(Box::new(after)),
        }
    }

    /// Échange les deux états. Défaire et refaire sont la même opération.
    pub(super) fn flip(&mut self) {
        std::mem::swap(&mut self.before, &mut self.after);
    }

    /// Vrai si l'avant et l'après sont identiques : la case n'a pas changé.
    pub(super) fn is_noop(&self) -> bool
    where
        T: PartialEq,
    {
        self.before == self.after
    }

    /// Applique l'état `after` à la liste.
    ///
    /// Rend `false` si l'index est hors bornes, ou si la case ne tient pas l'élément que
    /// `before` nomme (JRN-6) — signe que JRN-2 a été rompu : une édition a contourné le
    /// journal, un fichier est abîmé. L'appelant ne continue pas sur un état incohérent.
    pub(super) fn apply(&self, list: &mut Vec<T>) -> bool
    where
        T: Clone + Case,
    {
        let la_bonne = |t: &T| self.before.as_deref().is_some_and(|b| b.cle() == t.cle());
        match (&self.before, &self.after) {
            // Insertion : la case n'existait pas, elle apparaît.
            (None, Some(v)) => {
                if self.index > list.len() {
                    return false;
                }
                list.insert(self.index, (**v).clone());
                true
            }
            // Suppression : la case existait, elle disparaît.
            (Some(_), None) => {
                if !list.get(self.index).is_some_and(la_bonne) {
                    return false;
                }
                list.remove(self.index);
                true
            }
            // Modification : la case reste, son contenu change.
            (Some(_), Some(v)) => match list.get_mut(self.index) {
                Some(slot) if la_bonne(slot) => {
                    *slot = (**v).clone();
                    true
                }
                _ => false,
            },
            // Ni avant ni après : l'entrée ne décrit rien. Jamais construite par les
            // constructeurs publics ; tolérée sans effet plutôt que de paniquer.
            (None, None) => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Annotation;

    #[test]
    fn une_annotation_se_reconnait_a_son_identifiant() {
        let a = Annotation::text("a", 0.0, 0.0, "t");
        assert_eq!(a.cle(), "a");
        let mut liste = vec![a.clone()];
        assert!(Slot::removed(0, a).apply(&mut liste));
        assert!(liste.is_empty());
        let mut autre = vec![Annotation::text("b", 0.0, 0.0, "t")];
        let refus = Slot::removed(0, Annotation::text("a", 0.0, 0.0, "t")).apply(&mut autre);
        assert!(!refus, "une autre annotation à ce rang : JRN-6");
        assert_eq!(autre.len(), 1);
    }
}
