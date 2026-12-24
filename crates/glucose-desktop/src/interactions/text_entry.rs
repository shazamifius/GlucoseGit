//! Une saisie de texte d'une ligne, sûre en UTF-8.
//!
//! # ENTRY-1 — le curseur est un indice d'octet, toujours sur une frontière de caractère
//!
//! `String` s'indexe en octets, et `é` en occupe deux. Un curseur avancé d'un octet tombe donc
//! au milieu d'un caractère, et `insert` ou `drain` y **paniquent**. Chaque déplacement de ce
//! type saute donc jusqu'à la prochaine frontière, et `debug_assert` vérifie l'invariant à la
//! sortie de chaque opération.
//!
//! Ce type existe parce que le panneau DOMAINES a besoin d'une saisie et que
//! [`crate::renderer::TextEditSession`] n'en est pas une : cette dernière est une session
//! d'édition d'**annotation**, avec son identifiant de nœud, son clignotement et sa validation
//! dans le document. Recopier sa logique de curseur aurait fait deux implémentations du même
//! parcours d'octets, donc deux occasions de paniquer.

/// Un tampon de texte et la position de son curseur, en octets.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextEntry {
    buffer: String,
    cursor: usize,
    /// Tout le texte est choisi : la première frappe le remplace (un nom qu'on propose, fait pour partir).
    choisi: bool,
}

impl TextEntry {
    /// Applique une touche d'édition : effacer, se déplacer, écrire. Rend `true` si la touche
    /// en était une. Valider et renoncer (`Entrée`, `Échap`) ne sont pas ici : ce qu'ils font
    /// dépend de qui a ouvert la saisie.
    pub fn editer(&mut self, key: &winit::keyboard::Key) -> bool {
        use winit::keyboard::{Key, NamedKey};
        // Rien à écrire, mais la frappe est à ce champ : plus bas, `Tab` irait au nœud suivant (fiche 538).
        if matches!(key, Key::Named(NamedKey::Tab)) {
            return true;
        }
        if std::mem::take(&mut self.choisi) {
            match key {
                // Effacer ou écrire remplace le texte choisi ; se déplacer ne fait que le lâcher.
                Key::Named(NamedKey::Backspace | NamedKey::Delete) => {
                    self.buffer.clear();
                    self.cursor = 0;
                    return true;
                }
                Key::Character(_) | Key::Named(NamedKey::Space) => {
                    self.buffer.clear();
                    self.cursor = 0;
                }
                _ => {}
            }
        }
        match key {
            Key::Named(NamedKey::Backspace) => {
                self.backspace();
            }
            Key::Named(NamedKey::Delete) => {
                self.delete();
            }
            Key::Named(NamedKey::ArrowLeft) => {
                self.move_left();
            }
            Key::Named(NamedKey::ArrowRight) => {
                self.move_right();
            }
            Key::Named(NamedKey::Home) => self.home(),
            Key::Named(NamedKey::End) => self.end(),
            Key::Character(text) => self.insert(text.as_str()),
            // winit nomme la barre d'espace au lieu de l'écrire : sans elle, aucun nom de jalon,
            // d'onglet ou de domaine n'avait d'espace (vu à l'usage).
            Key::Named(NamedKey::Space) => self.insert(" "),
            _ => return false,
        }
        true
    }

    /// Une saisie amorcée par `initial`, curseur à la fin.
    pub fn new(initial: impl Into<String>) -> Self {
        let buffer = initial.into();
        let cursor = buffer.len();
        Self {
            buffer,
            cursor,
            choisi: false,
        }
    }

    /// Une saisie amorcée par `initial`, **entièrement choisie** : la première frappe la remplace.
    pub fn new_choisi(initial: impl Into<String>) -> Self {
        Self {
            choisi: true,
            ..Self::new(initial)
        }
    }

    /// Le texte est-il choisi en entier ? (Le peintre le surligne.)
    pub fn est_choisi(&self) -> bool {
        self.choisi
    }

    pub fn text(&self) -> &str {
        &self.buffer
    }

    /// Le texte qui précède le curseur — ce qu'il faut mesurer pour poser le caret.
    pub fn before_cursor(&self) -> &str {
        &self.buffer[..self.cursor]
    }

    /// **La partie d'un texte trop long qui tient dans son champ**, le curseur toujours dedans :
    /// ce qui se voit avant lui, puis tout ce qui se voit.
    pub fn ce_qui_se_voit(&self, place: f32, mesure: &dyn Fn(&str) -> f32) -> (&str, &str) {
        let (texte, curseur) = (self.text(), self.cursor);
        let bords = || (texte.char_indices().map(|(i, _)| i)).chain([texte.len()]);
        let tient = |de: usize, a: usize| mesure(&texte[de..a]) <= place;
        let debut = (bords().take_while(|&i| i <= curseur))
            .find(|&i| tient(i, curseur))
            .unwrap_or(curseur);
        let fin = (bords().filter(|&i| i >= curseur))
            .take_while(|&i| tient(debut, i))
            .last();
        (
            &texte[debut..curseur],
            &texte[debut..fin.unwrap_or(curseur)],
        )
    }

    pub fn into_text(self) -> String {
        self.buffer
    }

    pub fn insert(&mut self, text: &str) {
        self.buffer.insert_str(self.cursor, text);
        self.cursor += text.len();
        self.debug_check();
    }

    /// Efface le caractère à gauche. Rend `false` si le curseur est au début.
    pub fn backspace(&mut self) -> bool {
        let Some(previous) = self.previous_boundary() else {
            return false;
        };
        self.buffer.drain(previous..self.cursor);
        self.cursor = previous;
        self.debug_check();
        true
    }

    /// Efface le caractère à droite. Rend `false` si le curseur est à la fin.
    pub fn delete(&mut self) -> bool {
        let Some(next) = self.next_boundary() else {
            return false;
        };
        self.buffer.drain(self.cursor..next);
        self.debug_check();
        true
    }

    pub fn move_left(&mut self) -> bool {
        let Some(previous) = self.previous_boundary() else {
            return false;
        };
        self.cursor = previous;
        self.debug_check();
        true
    }

    pub fn move_right(&mut self) -> bool {
        let Some(next) = self.next_boundary() else {
            return false;
        };
        self.cursor = next;
        self.debug_check();
        true
    }

    pub fn home(&mut self) {
        self.cursor = 0;
    }

    pub fn end(&mut self) {
        self.cursor = self.buffer.len();
    }

    /// Frontière de caractère immédiatement à gauche du curseur.
    fn previous_boundary(&self) -> Option<usize> {
        if self.cursor == 0 {
            return None;
        }
        let mut index = self.cursor - 1;
        while index > 0 && !self.buffer.is_char_boundary(index) {
            index -= 1;
        }
        Some(index)
    }

    /// Frontière de caractère immédiatement à droite du curseur.
    fn next_boundary(&self) -> Option<usize> {
        if self.cursor >= self.buffer.len() {
            return None;
        }
        let mut index = self.cursor + 1;
        while index < self.buffer.len() && !self.buffer.is_char_boundary(index) {
            index += 1;
        }
        Some(index)
    }

    /// ENTRY-1 — le curseur ne quitte jamais une frontière de caractère. Le message ne porte rien de la saisie, pas
    /// même sa taille : un message de plantage va au journal.
    fn debug_check(&self) {
        debug_assert!(
            self.buffer.is_char_boundary(self.cursor),
            "le curseur est au milieu d'un caractère"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **Un nom proposé est fait pour partir** : choisi en entier, la première frappe le remplace ;
    /// une flèche le lâche et on le retouche ; effacer le vide d'un coup.
    #[test]
    fn un_texte_choisi_est_remplace_par_la_premiere_frappe() {
        use winit::keyboard::{Key, NamedKey, SmolStr};
        let lettre = |t: &str| Key::Character(SmolStr::new(t));
        let mut e = TextEntry::new_choisi("Domaine 1");
        assert!(e.est_choisi());
        e.editer(&lettre("e"));
        e.editer(&lettre("a"));
        assert_eq!(e.text(), "ea");
        assert!(!e.est_choisi());

        let mut e = TextEntry::new_choisi("Domaine 1");
        e.editer(&Key::Named(NamedKey::ArrowLeft));
        assert!(!e.est_choisi());
        e.editer(&lettre("x"));
        assert_eq!(e.text(), "Domaine x1");

        let mut e = TextEntry::new_choisi("Domaine 1");
        e.editer(&Key::Named(NamedKey::Backspace));
        assert_eq!(e.text(), "");
    }

    /// **La barre d'espace écrit une espace** : winit la nomme (`NamedKey::Space`) au lieu de
    /// l'envoyer en caractère.
    /// Dix lettres dans un champ de quatre : on voit toujours le curseur, et jamais plus de quatre.
    #[test]
    fn test_un_texte_trop_long_montre_son_curseur() {
        let mesure = |t: &str| t.chars().count() as f32;
        let mut entree = TextEntry::new("éabcdefghi");
        assert_eq!(entree.ce_qui_se_voit(4.0, &mesure), ("fghi", "fghi"));
        entree.move_left();
        assert_eq!(entree.ce_qui_se_voit(4.0, &mesure), ("efgh", "efgh"));
        entree.home();
        assert_eq!(entree.ce_qui_se_voit(4.0, &mesure), ("", "éabc"));
        assert_eq!(entree.ce_qui_se_voit(40.0, &mesure).1, "éabcdefghi");
    }

    #[test]
    fn test_la_barre_d_espace_ecrit() {
        use winit::keyboard::{Key, NamedKey};
        let mut entry = TextEntry::new("à");
        assert!(entry.editer(&Key::Named(NamedKey::Space)));
        assert!(entry.editer(&Key::Character("revoir".into())));
        assert_eq!(entry.text(), "à revoir");
    }

    #[test]
    fn test_a_new_entry_places_the_cursor_at_the_end() {
        let entry = TextEntry::new("Science");
        assert_eq!(entry.text(), "Science");
        assert_eq!(entry.before_cursor(), "Science");
    }

    #[test]
    fn test_entry_1_a_cursor_steps_over_a_whole_character_not_a_byte() {
        // « é » pèse deux octets, « 🜁 » quatre : un curseur qui avance d'un octet paniquerait
        // à l'insertion suivante.
        let mut entry = TextEntry::new("Théorie");
        entry.home();
        for expected in ["T", "Th", "Thé", "Théo"] {
            assert!(entry.move_right());
            assert_eq!(entry.before_cursor(), expected);
        }
        entry.end();
        assert!(entry.backspace());
        assert_eq!(entry.text(), "Théori");
    }

    #[test]
    fn test_an_entry_refuses_to_step_past_its_own_ends() {
        let mut entry = TextEntry::new("ab");
        entry.home();
        assert!(!entry.move_left());
        assert!(!entry.backspace());
        entry.end();
        assert!(!entry.move_right());
        assert!(!entry.delete());
        assert_eq!(entry.text(), "ab");
    }

    #[test]
    fn test_typing_and_erasing_around_a_multibyte_character() {
        let mut entry = TextEntry::new("");
        entry.insert("Con");
        entry.insert("œ");
        entry.insert("ur");
        assert_eq!(entry.text(), "Conœur");

        entry.home();
        for _ in 0..3 {
            assert!(entry.move_right());
        }
        assert!(entry.delete(), "le œ doit partir d'un coup");
        assert_eq!(entry.text(), "Conur");
        assert_eq!(entry.before_cursor(), "Con");
    }

    #[test]
    fn test_an_entry_hands_back_exactly_what_was_typed() {
        let mut entry = TextEntry::new("Jeu");
        entry.insert(" vidéo");
        assert_eq!(entry.into_text(), "Jeu vidéo");
    }
}
