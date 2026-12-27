//! **Le texte d'un champ d'une ligne**, et ce qui y est choisi : le nom d'un onglet, d'un domaine, d'un jalon, le code
//! d'une couleur, un nombre, le champ d'une question, la discussion.
//!
//! # ENTRY-1 — le curseur est un indice d'octet, toujours sur une frontière de caractère
//!
//! `String` s'indexe en octets, et `é` en occupe deux : un curseur avancé d'un octet tomberait au milieu d'un
//! caractère, et la frappe suivante paniquerait. Rien ne se compte donc ici : chaque commande passe par la loi de la
//! sélection du noyau, celle du texte d'un nœud, qui ne s'arrête qu'aux frontières.

use crate::interactions::text_edit::keys::Command;
use glucose_core::text::selection::{delete, move_offset, replace, Motion, Selection};

/// Un texte d'une ligne, et ce qui y est choisi ; rien de choisi, c'est le curseur.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextEntry {
    pub texte: String,
    pub selection: Selection,
}

impl TextEntry {
    /// Une saisie amorcée par `initial`, curseur à la fin.
    pub fn new(initial: impl Into<String>) -> Self {
        let texte = initial.into();
        let selection = Selection::at(texte.len());
        Self { texte, selection }
    }

    /// Une saisie amorcée par `initial`, **entièrement choisie** : la première frappe la remplace.
    pub fn new_choisi(initial: impl Into<String>) -> Self {
        let texte = initial.into();
        let selection = Selection::all(&texte);
        Self { texte, selection }
    }

    /// Le texte est-il choisi en entier ?
    pub fn est_choisi(&self) -> bool {
        !self.texte.is_empty() && self.selection.range() == (0, self.texte.len())
    }

    pub fn text(&self) -> &str {
        &self.texte
    }

    /// Le texte qui précède le curseur.
    pub fn before_cursor(&self) -> &str {
        &self.texte[..self.selection.head]
    }

    pub fn into_text(self) -> String {
        self.texte
    }

    /// **La partie d'un texte trop long qui tient dans son champ**, le curseur toujours dedans, coupée en trois : ce qui
    /// se voit avant ce qui est choisi, ce qui est choisi, et la suite. Rien de choisi, la coupe est au curseur.
    pub fn ce_qui_se_voit(&self, place: f32, mesure: &dyn Fn(&str) -> f32) -> [&str; 3] {
        let (texte, curseur) = (self.text(), self.selection.head);
        let bords = || (texte.char_indices().map(|(i, _)| i)).chain([texte.len()]);
        let tient = |de: usize, a: usize| mesure(&texte[de..a]) <= place;
        let debut = (bords().take_while(|&i| i <= curseur))
            .find(|&i| tient(i, curseur))
            .unwrap_or(curseur);
        let fin = (bords().filter(|&i| i >= curseur))
            .take_while(|&i| tient(debut, i))
            .last()
            .unwrap_or(curseur);
        let (de, a) = self.selection.range();
        let (de, a) = (de.clamp(debut, fin), a.clamp(debut, fin));
        [&texte[debut..de], &texte[de..a], &texte[a..fin]]
    }

    /// **Une commande d'écriture sur ce champ**, d'une seule ligne : monter, descendre, le début et la fin d'une ligne
    /// vont à ses bords. Copier et coller sont à qui tient le presse-papiers ; valider, à qui a ouvert le champ.
    pub fn appliquer(&mut self, commande: Command, etendre: bool) {
        let sel = self.selection;
        let tete = match commande {
            Command::Insert(t) => {
                self.selection = replace(&mut self.texte, sel, &t);
                return;
            }
            Command::Delete(motion, dir) => {
                self.selection = delete(&mut self.texte, sel, motion, dir);
                return;
            }
            Command::SelectAll => {
                self.selection = Selection::all(&self.texte);
                return;
            }
            // Sans `Maj`, une flèche sur une sélection retombe de son côté (SEL-1).
            Command::Move(Motion::Char, dir) if !etendre && !sel.is_empty() => {
                sel.collapsed(dir).head
            }
            Command::Move(motion, dir) => move_offset(&self.texte, sel.head, motion, dir),
            Command::MoveLine(dir) | Command::MoveVisualEdge(dir) => {
                move_offset(&self.texte, sel.head, Motion::DocEdge, dir)
            }
            Command::Copy | Command::Cut | Command::Paste => return,
            Command::Commit | Command::Undo | Command::Redo | Command::Indent(_) => return,
        };
        self.selection.head = tete;
        if !etendre {
            self.selection.anchor = tete;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use winit::keyboard::{Key, ModifiersState, NamedKey};

    /// Une touche, par la loi du clavier ; un caractère s'écrit tel quel.
    fn touche(e: &mut TextEntry, key: Key, mods: ModifiersState) {
        let texte = match &key {
            Key::Character(c) => Some(c.to_string()),
            _ => None,
        };
        let (commande, etendre) = Command::of(&key, &mods, texte.as_deref()).expect("une commande");
        e.appliquer(commande, etendre);
    }

    fn lettre(e: &mut TextEntry, t: &str) {
        touche(e, Key::Character(t.into()), ModifiersState::empty());
    }

    fn nommee(e: &mut TextEntry, n: NamedKey) {
        touche(e, Key::Named(n), ModifiersState::empty());
    }

    /// **Un nom proposé est fait pour partir** : choisi en entier, la première frappe le remplace ; une flèche le lâche
    /// de son côté, comme dans un nœud ; effacer le vide d'un coup.
    #[test]
    fn un_texte_choisi_est_remplace_par_la_premiere_frappe() {
        let mut e = TextEntry::new_choisi("Domaine 1");
        assert!(e.est_choisi());
        lettre(&mut e, "e");
        lettre(&mut e, "a");
        assert_eq!(e.text(), "ea");
        assert!(!e.est_choisi());

        let mut e = TextEntry::new_choisi("Domaine 1");
        nommee(&mut e, NamedKey::ArrowRight);
        assert!(!e.est_choisi());
        lettre(&mut e, "0");
        assert_eq!(e.text(), "Domaine 10");

        let mut e = TextEntry::new_choisi("Domaine 1");
        nommee(&mut e, NamedKey::Backspace);
        assert_eq!(e.text(), "");
        assert!(!e.est_choisi(), "rien n'est choisi dans un champ vide");
    }

    /// Dix lettres dans un champ de quatre : on voit toujours le curseur, et jamais plus de quatre ; ce qui est choisi
    /// se voit à sa place.
    #[test]
    fn test_un_texte_trop_long_montre_son_curseur() {
        let mesure = |t: &str| t.chars().count() as f32;
        let mut e = TextEntry::new("éabcdefghi");
        assert_eq!(e.ce_qui_se_voit(4.0, &mesure), ["fghi", "", ""]);
        nommee(&mut e, NamedKey::ArrowLeft);
        assert_eq!(e.ce_qui_se_voit(4.0, &mesure), ["efgh", "", ""]);
        nommee(&mut e, NamedKey::Home);
        assert_eq!(e.ce_qui_se_voit(4.0, &mesure), ["", "", "éabc"]);
        assert_eq!(e.ce_qui_se_voit(40.0, &mesure), ["", "", "éabcdefghi"]);
        nommee(&mut e, NamedKey::ArrowRight);
        for _ in 0..2 {
            touche(
                &mut e,
                Key::Named(NamedKey::ArrowRight),
                ModifiersState::SHIFT,
            );
        }
        assert_eq!(e.ce_qui_se_voit(40.0, &mesure), ["é", "ab", "cdefghi"]);
        e.selection = Selection::all(&e.texte);
        assert_eq!(e.ce_qui_se_voit(4.0, &mesure), ["", "fghi", ""]);
    }

    /// **La barre d'espace écrit une espace** : winit la nomme (`NamedKey::Space`) au lieu de l'envoyer en caractère.
    #[test]
    fn test_la_barre_d_espace_ecrit() {
        let mut e = TextEntry::new("à");
        nommee(&mut e, NamedKey::Space);
        lettre(&mut e, "revoir");
        assert_eq!(e.text(), "à revoir");
    }

    #[test]
    fn test_a_new_entry_places_the_cursor_at_the_end() {
        let e = TextEntry::new("Science");
        assert_eq!((e.text(), e.before_cursor()), ("Science", "Science"));
    }

    /// « é » pèse deux octets, « 🜁 » quatre : un curseur qui avance d'un octet paniquerait à l'insertion suivante.
    #[test]
    fn test_entry_1_a_cursor_steps_over_a_whole_character_not_a_byte() {
        let mut e = TextEntry::new("Thé\u{1F701}rie");
        nommee(&mut e, NamedKey::Home);
        for attendu in ["T", "Th", "Thé", "Thé\u{1F701}"] {
            nommee(&mut e, NamedKey::ArrowRight);
            assert_eq!(e.before_cursor(), attendu);
        }
        nommee(&mut e, NamedKey::Backspace);
        assert_eq!((e.text(), e.before_cursor()), ("Thérie", "Thé"));
        nommee(&mut e, NamedKey::Delete);
        assert_eq!(e.text(), "Théie");
    }

    #[test]
    fn test_an_entry_refuses_to_step_past_its_own_ends() {
        let mut e = TextEntry::new("ab");
        nommee(&mut e, NamedKey::Home);
        nommee(&mut e, NamedKey::ArrowLeft);
        nommee(&mut e, NamedKey::Backspace);
        assert_eq!(e.before_cursor(), "");
        nommee(&mut e, NamedKey::End);
        nommee(&mut e, NamedKey::ArrowRight);
        nommee(&mut e, NamedKey::Delete);
        assert_eq!((e.text(), e.before_cursor()), ("ab", "ab"));
        assert_eq!(e.into_text(), "ab");
    }
}
