//! **Écrire dans une case, nommer un champ** (STORYBOARD-1, fiche 67) : une question dessinée,
//! un champ que le clavier remplit — au téléphone aussi, par le miroir (CLAVIER-1).

use crate::app::GlucoseApp;
use crate::ui::question::{Champ, Question, Reponse, Suite};
use glucose_core::store::storyboard::{ChampVu, Texte};

impl GlucoseApp {
    /// **Tab dans un texte d'une case** : il s'enregistre, et le même texte de la suivante
    /// s'écrit — Maj+Tab, la précédente. Légender un storyboard d'une traite, comme dans Boords
    /// ou un tableur (fiche 65 § 9). Après la dernière, la question se referme. Rend vrai si la
    /// question posée écrivait dans une case.
    pub(crate) fn decrire_la_voisine(&mut self, arriere: bool) -> bool {
        let Some((
            _,
            Suite::EcrireLaCase {
                board,
                case,
                texte,
                champ,
            },
        )) = &self.ui.question
        else {
            return false;
        };
        let texte = self.le_texte_d_a_present((board, case), (*texte, champ.as_ref()));
        // Ce qu'on y colle n'est pas encore là : on ne quitte pas la case sans lui (COLLER-5).
        if self.un_collage_va_a_la_question() {
            return true;
        }
        // La voisine dans le storyboard de la case : la suite d'une séquence (fiche 68).
        let sb = self
            .store
            .storyboard_de_la_case(board, case)
            .map(|s| s.id.clone())
            .unwrap_or_default();
        let cases = self.store.cases(board, &sb);
        let rang = cases.iter().position(|c| c.id == *case);
        let voisine = match (rang, arriere) {
            (Some(r), true) => r.checked_sub(1),
            (Some(r), false) => Some(r + 1),
            (None, _) => None,
        };
        let voisine = voisine.and_then(|r| cases.get(r)).map(|c| c.id.clone());
        self.repondre_a_la_question(Some(Reponse::Oui));
        if let (Some(id), Some(texte)) = (voisine, texte) {
            self.ecrire_la_case(&id, texte);
        }
        self.sonder();
        true
    }

    /// **Le texte qu'on écrivait, là où il est à présent** : la description y est toujours, un champ se retrouve par son nom
    /// (🐞 508). `None` : la case ou le champ n'y sont plus.
    fn le_texte_d_a_present(
        &self,
        (board, case): (&str, &str),
        (texte, champ): (Texte, Option<&ChampVu>),
    ) -> Option<Texte> {
        let sb = &self.store.storyboard_de_la_case(board, case)?.id;
        match champ {
            Some(vu) => (self.store.retrouver_le_champ((board, sb), vu)).map(Texte::Champ),
            None => Some(texte),
        }
    }

    /// Le texte d'une case s'écrit, s'il y en a un ; sa place partie pendant qu'on tapait, il reste à copier.
    pub(crate) fn repondre_a_la_case(
        &mut self,
        (board, case): (&str, &str),
        (texte, champ): (Texte, Option<ChampVu>),
        ecrit: Option<String>,
    ) {
        let Some(ecrit) = ecrit else {
            return;
        };
        match self.le_texte_d_a_present((board, case), (texte, champ.as_ref())) {
            Some(texte) => self.store.ecrire_dans_la_case(board, case, texte, &ecrit),
            None if ecrit.trim().is_empty() => {}
            None => self.rendre_les_mots(
                (
                    "Ce champ n'est plus là",
                    "Quelqu'un a changé ce storyboard pendant que tu écrivais",
                ),
                ecrit,
            ),
        }
        self.sonder();
    }

    /// **Écrit l'un des textes d'une case** : sa description, ou un champ du storyboard — la
    /// question porte son nom. Tout est choisi : la première lettre tapée remplace l'ancien.
    pub(crate) fn ecrire_la_case(&mut self, id: &str, texte: Texte) {
        let board = self.store.project.active_board_id.clone();
        let Some(case) = self
            .store
            .toutes_les_cases(&board)
            .iter()
            .find(|c| c.id == id)
            .cloned()
        else {
            return;
        };
        let numero = self.store.numero_de_la_case(&board, &case);
        let (titre, aide) = match texte {
            Texte::Description => (
                format!("Case {numero}"),
                "Ce qui s'y passe : l'action, le son, une note.".to_string(),
            ),
            Texte::Champ(rang) => {
                let Some(nom) = self
                    .store
                    .storyboard(&board, &case.storyboard)
                    .and_then(|s| s.champs.get(rang))
                    .map(|c| &c.nom)
                else {
                    return;
                };
                (format!("Case {numero} — {nom}"), String::new())
            }
        };
        let ecrit = texte.lire(&case).to_string();
        let question = Question {
            titre,
            texte: aide,
            champ: Some(Champ {
                selection: glucose_core::text::Selection::all(&ecrit),
                texte: ecrit,
            }),
            choix: vec![
                ("Écrire".into(), Reponse::Oui),
                ("Annuler".into(), Reponse::Annuler),
            ],
            ..Default::default()
        };
        let champ = match texte {
            Texte::Champ(rang) => self.store.voir_le_champ((&board, &case.storyboard), rang),
            Texte::Description => None,
        };
        let suite = Suite::EcrireLaCase {
            board,
            case: case.id,
            texte,
            champ,
        };
        self.demander(question, suite);
    }

    /// **Nomme un champ du storyboard courant** — `rang` : le renommer, ou le retirer ; `None` :
    /// en ajouter un. Retirer efface son texte de chaque case : la question le dit.
    pub(crate) fn nommer_le_champ(&mut self, rang: Option<usize>) {
        let board = self.store.project.active_board_id.clone();
        let Some(sb) = self.storyboard_courant() else {
            return;
        };
        let Some(storyboard) = self.store.storyboard(&board, &sb) else {
            return;
        };
        let nom = rang
            .and_then(|r| storyboard.champs.get(r))
            .map(|c| c.nom.clone())
            .unwrap_or_default();
        let (titre, texte, mut choix) = match rang {
            Some(_) => (
                format!("Le champ « {nom} »"),
                "Son nom, pour toutes les cases. Le retirer efface ce qu'il dit dans chacune."
                    .to_string(),
                vec![
                    ("Renommer".to_string(), Reponse::Oui),
                    ("Retirer le champ".to_string(), Reponse::Non),
                ],
            ),
            None => (
                "Un champ de plus".to_string(),
                "Son nom : chaque case l'aura, vide.".to_string(),
                vec![("Ajouter".to_string(), Reponse::Oui)],
            ),
        };
        choix.push(("Annuler".into(), Reponse::Annuler));
        let question = Question {
            titre,
            texte,
            champ: Some(Champ {
                selection: glucose_core::text::Selection::all(&nom),
                texte: nom,
            }),
            choix,
            ..Default::default()
        };
        let champ = rang.and_then(|r| self.store.voir_le_champ((&board, &sb), r));
        let suite = Suite::NommerLeChamp {
            board,
            storyboard: sb,
            champ,
        };
        self.demander(question, suite);
    }

    /// **La réponse à « nommer un champ »** : un nom vide ne nomme rien.
    pub(crate) fn repondre_au_champ(
        &mut self,
        (board, sb): (&str, &str),
        vu: Option<ChampVu>,
        (reponse, nom): (Reponse, Option<String>),
    ) {
        let rang = (vu.as_ref()).and_then(|vu| self.store.retrouver_le_champ((board, sb), vu));
        if vu.is_some() && rang.is_none() && reponse != Reponse::Annuler {
            let dit = "Ce champ a changé pendant que la question attendait : rien n'est fait.";
            self.dire_ce_qui_manque(dit.into());
            return;
        }
        let nom = nom.map(|n| n.trim().to_string()).filter(|n| !n.is_empty());
        match (reponse, rang, nom) {
            (Reponse::Non, Some(r), _) => self.store.retirer_le_champ((board, sb), r),
            (Reponse::Oui, Some(r), Some(nom)) => {
                self.store.nommer_le_champ((board, sb), r, &nom);
            }
            (Reponse::Oui, None, Some(nom)) => {
                self.store.ajouter_un_champ((board, sb), &nom);
            }
            _ => return,
        }
        self.sonder();
    }
}

#[cfg(test)]
mod tests;
