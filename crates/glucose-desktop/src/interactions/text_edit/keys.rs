//! Le clavier pendant une saisie : ce que chaque frappe demande, et ce qu'on en fait.
//!
//! # KEY-1 — une frappe se traduit en intention avant d'être exécutée
//!
//! Le traitement d'origine était un `match` sur `Key` dont chaque bras lisait les modificateurs
//! à sa façon, modifiait le tampon, replaçait le curseur et redemandait un dessin. Vingt bras,
//! vingt occasions d'oublier l'un des quatre gestes — et `Maj` n'y était nulle part, parce
//! qu'il aurait fallu le rajouter dans chacun.
//!
//! Ici, [`Command::of`] ne fait que **lire** : une frappe et des modificateurs donnent une
//! intention et un drapeau « étendre la sélection ». [`GlucoseApp::apply_text_command`] ne fait
//! qu'**agir**. Ajouter `Maj` à tous les mouvements est alors une ligne, et non vingt.
//!
//! # Ce que `Maj` fait, et pourquoi c'est une seule règle
//!
//! Étendre une sélection, c'est déplacer la tête **sans toucher à l'ancre** (SEL-1). Tous les
//! mouvements se ramènent donc à « calculer la nouvelle tête », puis à garder l'ancre si `Maj`
//! est enfoncé, ou à la ramener sur la tête sinon. C'est la même ligne pour `←`, `Ctrl+→`,
//! `↑`, `Début` et `Ctrl+Fin`.

use super::historique::{Instant, Nature};
use crate::app::GlucoseApp;
use crate::interactions::clipboard::collage::place::Valider;
use crate::interactions::clipboard::collage::Cible;
use crate::renderer::richtext;
use crate::renderer::richtext::hit::{line_of_offset, offset_to_x, x_to_offset};
use glucose_core::text::lettres;
use glucose_core::text::selection::{
    delete, line_end, line_start, move_offset, replace, Direction, Motion, Selection,
};
use glucose_core::types::Annotation;
use winit::keyboard::{Key, ModifiersState, NamedKey};

/// Ce qu'une frappe demande à la saisie.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// Déplacer la tête d'un mouvement logique — caractère, mot, bord de document.
    Move(Motion, Direction),
    /// Monter ou descendre d'une ligne **visuelle** : cela dépend du reflux, donc de la
    /// mise en page, et non du texte seul.
    MoveLine(Direction),
    /// Aller au bord de la ligne **visuelle** (`Début` / `Fin`).
    MoveVisualEdge(Direction),
    /// Tout sélectionner.
    SelectAll,
    /// Écrire — en remplaçant la sélection s'il y en a une.
    Insert(String),
    /// Effacer la sélection, ou d'un mouvement si elle est vide.
    Delete(Motion, Direction),
    /// Un cran de retrait en plus, ou en moins, dans un script (CODE-2).
    Indent(Direction),
    Copy,
    Cut,
    Paste,
    /// Valider la saisie et sortir.
    Commit,
    /// Revenir d'une entree dans la saisie en cours (TEXTE-UNDO-1).
    Undo,
    /// Repartir d'une entree vers l'avant.
    Redo,
}

impl Command {
    /// **Cette intention change-t-elle le texte ?** Ce qu'un lecteur ne fait pas.
    pub fn ecrit(&self) -> bool {
        matches!(
            self,
            Self::Insert(_)
                | Self::Delete(..)
                | Self::Indent(_)
                | Self::Cut
                | Self::Paste
                | Self::Undo
                | Self::Redo
        )
    }

    /// L'intention d'une frappe, et si elle étend la sélection au lieu de la déplacer.
    ///
    /// `None` quand la frappe ne veut rien dire ici : elle est alors **avalée** malgré tout,
    /// parce qu'une saisie active a la priorité sur les raccourcis globaux — sans quoi taper
    /// « n » dans une carte créerait un pense-bête.
    pub fn of(key: &Key, mods: &ModifiersState, text: Option<&str>) -> Option<(Self, bool)> {
        let extend = mods.shift_key();
        let word = mods.control_key();
        let motion = |par_mot: bool| {
            if par_mot {
                Motion::Word
            } else {
                Motion::Char
            }
        };
        let command = match key {
            Key::Named(NamedKey::ArrowLeft) => Self::Move(motion(word), Direction::Backward),
            Key::Named(NamedKey::ArrowRight) => Self::Move(motion(word), Direction::Forward),
            Key::Named(NamedKey::ArrowUp) => Self::MoveLine(Direction::Backward),
            Key::Named(NamedKey::ArrowDown) => Self::MoveLine(Direction::Forward),
            Key::Named(NamedKey::Home) if word => Self::Move(Motion::DocEdge, Direction::Backward),
            Key::Named(NamedKey::End) if word => Self::Move(Motion::DocEdge, Direction::Forward),
            Key::Named(NamedKey::Home) => Self::MoveVisualEdge(Direction::Backward),
            Key::Named(NamedKey::End) => Self::MoveVisualEdge(Direction::Forward),
            Key::Named(NamedKey::Backspace) => Self::Delete(motion(word), Direction::Backward),
            Key::Named(NamedKey::Delete) => Self::Delete(motion(word), Direction::Forward),
            // Le retour d'Android (`winit` le nomme ainsi) ferme ce qui est ouvert : la saisie.
            Key::Named(NamedKey::Escape | NamedKey::BrowserBack) => Self::Commit,
            // `Entrée` va à la ligne ; `Ctrl+Entrée` et `Échap` valident.
            //
            // C'est ce que fait Glucose Tauri (`GlucoseCanvas.tsx` n'intercepte que
            // `Ctrl+Entrée` ; le reste tombe dans un `textarea`), et c'est ce que fait toute
            // zone de texte multiligne. La règle inverse rendait la saisie intenable pour
            // une raison qu'aucun test ne pouvait voir : une phrase sur deux commence par
            // une majuscule, donc `Maj` était déjà enfoncé au moment du retour à la ligne,
            // donc le saut de ligne marchait **une fois sur deux**. Un comportement qui
            // dépend d'un modificateur tenu pour une autre raison n'est pas une règle,
            // c'est un piège.
            Key::Named(NamedKey::Enter) if word => Self::Commit,
            Key::Named(NamedKey::Enter) => Self::Insert("\n".into()),
            Key::Named(NamedKey::Tab) if !word && !mods.alt_key() => Self::Indent(if extend {
                Direction::Backward
            } else {
                Direction::Forward
            }),
            Key::Named(NamedKey::Space) if !word && !mods.alt_key() => Self::Insert(" ".into()),
            Key::Character(c) if word => match c.as_str() {
                "a" | "A" => Self::SelectAll,
                "c" | "C" => Self::Copy,
                "x" | "X" => Self::Cut,
                "v" | "V" => Self::Paste,
                // **Ctrl+Z ne faisait rien pendant une saisie** : `handle_text_key` avale le
                // clavier avant les raccourcis globaux -- il le faut, sans quoi taper « n »
                // dans une carte creerait un pense-bete -- et rien ne le rattrapait ici.
                "z" | "Z" if extend => Self::Redo,
                "z" | "Z" => Self::Undo,
                "y" | "Y" => Self::Redo,
                _ => return None,
            },
            // Ce que la couche de composition a produit : un caractère accentué, un idéogramme,
            // ce qu'une touche morte a fini de composer (IME).
            _ => match text.filter(|_| !mods.control_key() && !mods.alt_key()) {
                Some(t) if !t.is_empty() && !t.chars().any(|c| c.is_control()) => {
                    Self::Insert(t.to_string())
                }
                _ => return None,
            },
        };
        Some((command, extend))
    }
}

/// La frappe sort-elle de la saisie : une commande de fichier (`Ctrl+S`, `Ctrl+Maj+S`, `Ctrl+N`, `Ctrl+O`,
/// `Ctrl+E`), la recherche (`Ctrl+F`) ou la palette (`Ctrl+Maj+P`) ?
///
/// Une session d'édition avale TOUTES les touches — c'est ce qui permet de taper `s` dans une
/// carte sans déclencher un raccourci. Mais `Ctrl+S` au milieu d'une phrase veut dire
/// « enregistre », pas « ignore-moi » : sans cette exception, enregistrer serait impossible
/// tant qu'un curseur clignote quelque part.
pub fn sort_de_la_saisie(modifiers: &ModifiersState, key: &Key) -> bool {
    if !modifiers.control_key() {
        return false;
    }
    // `Ctrl+E` est ici pour la meme raison que `Ctrl+S` : exporter un texte encore en cours
    // de frappe exporterait la version d'avant la phrase qu'on vient de taper.
    // `Ctrl+N` : avalé, rien ne disait pourquoi le document neuf ne venait pas (fiche 743).
    // `Ctrl+F` : avalé, la suite tapée « pour chercher » s'écrivait dans le nœud.
    let Key::Character(c) = key else {
        return false;
    };
    matches!(
        c.as_str(),
        "s" | "S" | "n" | "N" | "o" | "O" | "e" | "E" | "f" | "F"
    ) || (modifiers.shift_key() && matches!(c.as_str(), "p" | "P"))
}

impl GlucoseApp {
    /// Traite une frappe pendant une saisie ([`GlucoseApp::frapper`]). Rend `false` pour la
    /// laisser descendre aux raccourcis globaux.
    pub(crate) fn saisie_prend(&mut self, key: &Key, appuyee: bool, texte: Option<&str>) -> bool {
        if self.editing_session.is_none() || !appuyee {
            return self.editing_session.is_some();
        }
        // Enregistrer ou ouvrir pendant une saisie : on valide d'abord le texte en cours, puis
        // on laisse la touche descendre.
        if sort_de_la_saisie(&self.modifiers, key) {
            self.commit_editing();
            self.sonder();
            return false;
        }
        let mods = self.modifiers;
        if let Some((command, extend)) = Command::of(key, &mods, texte) {
            // `Entrée` valide ce qu'on a collé, pas ce qui est là avant qu'il arrive (COLLER-5).
            let valide = matches!(key, Key::Named(NamedKey::Enter))
                && self.au_titre_entree_valide(command.clone()) == Command::Commit;
            let cible = self.la_saisie_visee().filter(|_| valide);
            if !cible.is_some_and(|c| self.valider_attend(c, Valider::Saisie)) {
                self.apply_text_command(command, extend);
            }
        }
        // Avalée dans tous les cas : une carte en édition a la main sur le clavier.
        true
    }

    /// Le texte qu'on écrit, tel qu'un collage le vise.
    fn la_saisie_visee(&self) -> Option<Cible> {
        (self.editing_session.as_ref()).map(|s| Cible::Saisie(s.ann_id.clone()))
    }

    /// Exécute une intention sur la saisie en cours ; ce qui s'y colle encore garde sa place.
    pub(crate) fn apply_text_command(&mut self, command: Command, extend: bool) {
        // Ce qui s'est tapé avant ce geste entre avant lui (CLAVIER-2).
        self.recueillir_le_clavier();
        let cible = self.la_saisie_visee();
        self.en_suivant_les_places(cible, |app| app.executer_la_commande(command, extend));
    }

    fn executer_la_commande(&mut self, command: Command, extend: bool) {
        // Un lecteur choisit et copie ; il n'écrit pas (LECTEUR-1, fiche 193).
        let tableau = self.store.project.active_board_id.clone();
        if command.ecrit() && self.store.refuse_un_geste_sur(&tableau) {
            return;
        }
        // Le texte vient d'une autre application : il s'écrit quand il arrive (🐞 305).
        if command == Command::Paste {
            if let Some(cible) = self.la_saisie_visee() {
                self.coller_le_texte_dans(cible);
            }
            return;
        }
        if command == Command::Undo && self.renoncer_au_dernier_collage() {
            return;
        }
        let Some(command) = self.dans_le_code(self.au_titre_entree_valide(command)) else {
            return;
        };
        if command.ecrit() {
            self.noter_la_frappe();
        }
        // **Le point unique ou toute modification passe** : c'est donc le seul endroit ou
        // l'historique ait a se tenir, et aucune commande ne peut lui echapper par distraction.
        let avant = self.avant_d_ecrire(&command);
        match command {
            Command::Undo => {
                self.annuler_la_saisie(true);
                return;
            }
            Command::Redo => {
                self.annuler_la_saisie(false);
                return;
            }
            Command::Commit => {
                self.commit_editing();
                self.sonder();
                return;
            }
            Command::Copy | Command::Cut => self.copy_selected_text(command == Command::Cut),
            Command::Insert(texte) => self.write_text(&texte),
            // Parti plus haut : rien ne s'écrit avant qu'il arrive.
            Command::Paste => return,
            Command::Delete(motion, dir) => self.delete_text(motion, dir),
            Command::Indent(dir) => self.indenter(dir),
            Command::SelectAll => {
                if let Some(session) = &mut self.editing_session {
                    session.selection = Selection::all(&session.buffer);
                }
            }
            Command::Move(motion, dir) => self.move_head(extend, |app, sel| {
                let buffer = &app.editing_session.as_ref().expect("session").buffer;
                // Sans `Maj`, une flèche sur une sélection ne bouge pas d'un caractère : elle
                // retombe du bon côté. C'est ce que fait tout éditeur, et son absence se voit
                // aussitôt — le curseur saute un caractère de trop.
                if !extend && !sel.is_empty() && motion == Motion::Char {
                    return sel.collapsed(dir).head;
                }
                move_offset(buffer, sel.head, motion, dir)
            }),
            Command::MoveLine(dir) => {
                // COLUMN-1 : la colonne visée survit à la suite de mouvements verticaux, et
                // c'est le seul cas où elle n'est pas effacée en fin de commande.
                self.remember_goal_x();
                self.move_head(extend, |app, sel| app.line_step(sel, dir));
                self.after_text_change();
                return;
            }
            Command::MoveVisualEdge(dir) => {
                self.move_head(extend, |app, sel| app.visual_edge(sel, dir))
            }
        }
        self.noter_si_le_texte_a_change(avant);
        if let Some(session) = &mut self.editing_session {
            session.goal_x = None;
        }
        self.after_text_change();
    }

    /// **Une frappe qui écrit** (🐞 185) : l'image qui la suivra comptera à part dans la boîte
    /// noire, avec la longueur du texte qu'elle a trouvé. Hors d'une saisie (l'annulation du
    /// tableau), ce n'est pas une frappe.
    fn noter_la_frappe(&mut self) {
        let Some(session) = &self.editing_session else {
            return;
        };
        let caracteres = session.buffer.chars().count() as u64;
        let due = self.chronique.frappe_de_l_image.get_or_insert_default();
        due.caracteres = due.caracteres.max(caracteres);
    }

    /// Pose la colonne visée si elle ne l'est pas déjà (COLUMN-1).
    fn remember_goal_x(&mut self) {
        if self
            .editing_session
            .as_ref()
            .is_some_and(|s| s.goal_x.is_some())
        {
            return;
        }
        let Some((layout, bx)) = self.editing_layout() else {
            return;
        };
        let Some(session) = self.editing_session.as_ref() else {
            return;
        };
        let index = line_of_offset(&layout, session.selection.head);
        let Some(line) = layout.lines.get(index) else {
            return;
        };
        let x = offset_to_x(
            &self.renderer.typography,
            &layout,
            line,
            &session.buffer,
            session.selection.head,
            richtext::font_of(line.kind, bx.body),
        );
        if let Some(session) = self.editing_session.as_mut() {
            session.goal_x = Some(x);
        }
    }

    /// Déplace la tête, et emmène l'ancre avec elle si l'on n'étend pas (SEL-1).
    fn move_head(&mut self, extend: bool, head: impl FnOnce(&Self, Selection) -> usize) {
        let Some(session) = self.editing_session.as_ref() else {
            return;
        };
        let selection = session.selection;
        let to = head(self, selection);
        let Some(session) = self.editing_session.as_mut() else {
            return;
        };
        session.selection.head = to;
        if !extend {
            session.selection.anchor = to;
        }
    }

    /// L'offset une ligne visuelle plus haut ou plus bas, **colonne gardée**.
    ///
    /// La colonne est celle où le curseur est dessiné, pas son rang dans le texte : passer
    /// d'une ligne de titre à une ligne de corps ne doit pas décaler le curseur, alors que les
    /// deux n'ont ni la même police ni le même nombre de caractères par ligne.
    fn line_step(&self, selection: Selection, dir: Direction) -> usize {
        let Some((layout, bx)) = self.editing_layout() else {
            return self.logical_line_step(selection, dir);
        };
        let Some(session) = self.editing_session.as_ref() else {
            return selection.head;
        };
        let source = &session.buffer;
        let index = line_of_offset(&layout, selection.head);
        let cible = match dir {
            Direction::Backward if index == 0 => return 0,
            Direction::Backward => index - 1,
            Direction::Forward if index + 1 >= layout.lines.len() => return source.len(),
            Direction::Forward => index + 1,
        };
        // COLUMN-1 : l'abscisse visée est celle du premier `↑` ou `↓` de la série, pas celle
        // de la position courante — sans quoi le curseur dériverait vers la gauche, ligne
        // après ligne, en s'arrondissant chaque fois à la frontière la plus proche.
        let depart = &layout.lines[index];
        let x = session.goal_x.unwrap_or_else(|| {
            offset_to_x(
                &self.renderer.typography,
                &layout,
                depart,
                source,
                selection.head,
                richtext::font_of(depart.kind, bx.body),
            )
        });
        let arrivee = &layout.lines[cible];
        x_to_offset(
            &self.renderer.typography,
            &layout,
            arrivee,
            source,
            x,
            richtext::font_of(arrivee.kind, bx.body),
        )
    }

    /// Le bord de la ligne **visuelle** où se trouve la tête.
    ///
    /// `Début` et `Fin` parlent de ce qu'on voit : sur un paragraphe reflué en quatre lignes,
    /// `Début` va au début de la ligne sous le curseur, pas au début du paragraphe. C'est
    /// pourquoi ce mouvement ne peut pas vivre dans le noyau, qui ne connaît pas le reflux.
    fn visual_edge(&self, selection: Selection, dir: Direction) -> usize {
        let Some((layout, _)) = self.editing_layout() else {
            // Sans mise en page refluée, la ligne visuelle est la ligne logique — exact tant
            // que le paragraphe tient sur une ligne, prévisible sinon.
            return self.editing_session.as_ref().map_or(selection.head, |s| {
                move_offset(&s.buffer, selection.head, Motion::LineEdge, dir)
            });
        };
        let index = line_of_offset(&layout, selection.head);
        match layout.lines.get(index) {
            Some(line) => match dir {
                Direction::Backward => line.start,
                Direction::Forward => line.end,
            },
            None => selection.head,
        }
    }

    /// `↑` et `↓` **sans mise en page refluée** : d'un paragraphe à l'autre, colonne gardée en
    /// caractères.
    ///
    /// Ce repli sert les pense-bêtes et les membranes, dont le texte se reflue encore par un
    /// autre chemin que [`crate::renderer::richtext`]. Il est moins juste qu'un vrai pas de
    /// ligne visuelle — sur un paragraphe coupé en trois, il les saute d'un coup — mais il est
    /// prévisible, et infiniment préférable à une touche qui ne fait rien.
    fn logical_line_step(&self, selection: Selection, dir: Direction) -> usize {
        let Some(session) = self.editing_session.as_ref() else {
            return selection.head;
        };
        let texte = &session.buffer;
        let debut = line_start(texte, selection.head);
        let colonne = lettres(&texte[debut..selection.head]).count();
        let voisin = match dir {
            Direction::Backward if debut == 0 => return 0,
            Direction::Backward => line_start(texte, debut - 1),
            Direction::Forward => {
                let fin = line_end(texte, selection.head);
                if fin >= texte.len() {
                    return texte.len();
                }
                fin + 1
            }
        };
        let fin_voisin = line_end(texte, voisin);
        lettres(&texte[voisin..fin_voisin])
            .nth(colonne)
            .map_or(fin_voisin, |(i, _)| voisin + i)
    }

    /// **Le texte d'un collage est arrivé** : le texte entier, avec lui. Il s'annule à part de ce qu'on tapait.
    pub(crate) fn ecrire_le_texte_colle(&mut self, texte: String, choix: Selection) {
        self.noter_la_frappe();
        let avant = self.avant_d_ecrire(&Command::Paste);
        if let Some(session) = &mut self.editing_session {
            (session.buffer, session.selection) = (texte, choix);
            session.goal_x = None;
        }
        self.noter_si_le_texte_a_change(avant);
        self.after_text_change();
    }

    /// Écrit `texte` à la place de la sélection.
    fn write_text(&mut self, texte: &str) {
        if let Some(session) = &mut self.editing_session {
            session.selection = replace(&mut session.buffer, session.selection, texte);
        }
    }

    /// Efface la sélection, ou d'un mouvement si elle est vide.
    fn delete_text(&mut self, motion: Motion, dir: Direction) {
        if let Some(session) = &mut self.editing_session {
            session.selection = delete(&mut session.buffer, session.selection, motion, dir);
        }
    }

    /// Le curseur se rallume à chaque geste : il ne doit pas être éteint au moment précis où
    /// l'on vient de taper, sinon on croit que la frappe n'a pas été prise.
    fn after_text_change(&mut self) {
        let debut = std::time::Instant::now();
        if let Some(session) = &mut self.editing_session {
            session.blink_timer = std::time::Instant::now();
        }
        // Le document grandit avec ce qu'on écrit, ses voisins s'écartent (POUSSER-145).
        self.suivre_la_hauteur();
        // Le texte écrit, ses voisins poussés, la vue qui suit : la sonde les trouve (fiche 281)
        // — une lettre repeignait tout l'écran.
        self.sonder();
        // Ce qu'on écrit reste à l'écran (SUIVRE-1).
        self.garder_la_ligne_en_vue();
        self.chronique.la_touche_a_pris(debut.elapsed());
    }
}

#[cfg(test)]
mod tests;

impl crate::app::GlucoseApp {
    /// **L'état d'avant une commande qui peut changer le texte** (TEXTE-UNDO-1). Déplacer le curseur ou étendre la sélection ne
    /// s'annule pas : ces entrées vides noieraient les vraies.
    fn avant_d_ecrire(&self, command: &Command) -> Option<(Instant, Nature)> {
        let nature = match command {
            Command::Insert(texte) => Nature::du_texte(texte),
            Command::Delete(..) => Nature::Effacement,
            Command::Paste | Command::Cut | Command::Indent(_) => Nature::Isole,
            _ => return None,
        };
        let session = self.editing_session.as_ref()?;
        let avant = Instant {
            texte: session.buffer.clone(),
            selection: session.selection,
        };
        Some((avant, nature))
    }

    /// **Une commande qui n'a rien changé ne laisse rien à annuler**, et garde ce qu'on pouvait rétablir : couper quand le
    /// presse-papiers refuse, effacer au tout début du texte (🐞 504).
    fn noter_si_le_texte_a_change(&mut self, avant: Option<(Instant, Nature)>) {
        let Some(session) = self.editing_session.as_ref() else {
            return;
        };
        if let Some((avant, nature)) = avant.filter(|(a, _)| session.buffer != a.texte) {
            let laisse = session.selection;
            self.historique_du_texte.noter(avant, nature, laisse);
        }
    }

    /// **Le titre d'une membrane est un nom, sur une ligne** : `Entrée` le valide, comme le nom
    /// d'un onglet ou d'un dossier, au lieu d'y laisser un saut de ligne (vu au pilote le 30/11 :
    /// « Avant apres\n »). Un texte, un post-it, une flèche vont toujours à la ligne.
    fn au_titre_entree_valide(&self, command: Command) -> Command {
        let titre = (self.editing_session.as_ref())
            .and_then(|s| self.store.active_board()?.annotation(&s.ann_id))
            .is_some_and(|a| matches!(a, Annotation::Membrane { .. }));
        match command {
            Command::Insert(t) if titre && t == "\n" => Command::Commit,
            c => c,
        }
    }

    /// Revient d'une entree, ou repart vers l'avant.
    fn annuler_la_saisie(&mut self, en_arriere: bool) {
        let Some(session) = &self.editing_session else {
            return;
        };
        let courant = Instant {
            texte: session.buffer.clone(),
            selection: session.selection,
        };
        let vise = if en_arriere {
            self.historique_du_texte.annuler(courant)
        } else {
            self.historique_du_texte.retablir(courant)
        };
        let Some(vise) = vise else {
            // Au début de la saisie, `Ctrl+Z` remonte au geste d'avant, comme si l'on n'avait
            // pas ouvert le texte : un seul fil (demandé : « un Ctrl+Z interne
            // en mode édition, mais c'est tout »). `Ctrl+Y`, lui, reste à la saisie.
            if en_arriere {
                self.commit_editing();
                self.annuler();
            }
            return;
        };
        let Some(session) = &mut self.editing_session else {
            return;
        };
        session.buffer = vise.texte;
        session.selection = vise.selection;
        // La colonne visee par les fleches verticales appartient au curseur d'avant : la
        // garder ferait sauter la ligne suivante a une abscisse qui n'a plus de sens.
        session.goal_x = None;
        self.suivre_la_hauteur();
        self.sonder();
        self.garder_la_ligne_en_vue();
    }
}
