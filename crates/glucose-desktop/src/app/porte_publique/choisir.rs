//! **Chercher une membrane** pour une IA (fiche 560) : celle où elle écrira, ou d'autres qu'elle lira. La liste
//! suit ce qu'on tape ; chaque rangée dit où est sa membrane, et répond par son identité : une membrane née ou
//! retirée pendant qu'on lit n'en déplace aucune sous le doigt.

use super::acces::{EnCours, Etape, Ou, Pour, LUES, OU};
use crate::app::GlucoseApp;
use crate::ui::question::{Champ, Famille, Precision, Question, Reponse, Suite};
use glucose_core::recherche::pli;
use glucose_core::text::Selection;
use glucose_core::types::{Annotation, Id};
use std::collections::HashSet;

const NEUVE: Reponse = Reponse::Choix(5);
/// Ce qu'on garde d'un titre : au-delà, il ne tient dans aucune rangée.
const TITRE_MAX: usize = 60;

/// **La liste ouverte** : ce qu'on y a tapé, ce qu'elle propose. La question la tourne par pages (LIRE-1).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Liste {
    /// D'autres membranes à lire, et non celle où elle écrira.
    a_lire: bool,
    ecrit: String,
    montrees: Vec<(Id, Id)>,
}

/// Une membrane qu'on peut choisir : son tableau, elle, son titre, où elle est.
pub(super) struct Trouvee {
    pub(super) tableau: Id,
    pub(super) membrane: Id,
    pub(super) titre: String,
    pub(super) ou: String,
}

impl GlucoseApp {
    /// Le titre d'une membrane, comme il se dit dans une phrase.
    pub(super) fn titre_de(&self, tableau: &str, membrane: &str) -> String {
        let titre = match self.store.project.annotation(tableau, membrane) {
            Some(Annotation::Membrane { text: Some(t), .. }) => t.lines().next().unwrap_or(""),
            _ => "",
        };
        match titre.trim() {
            "" => "sans titre".into(),
            t => format!("« {} »", t.chars().take(TITRE_MAX).collect::<String>()),
        }
    }

    /// Ouvre la liste.
    pub(super) fn chercher_une_membrane(&mut self, e: EnCours, pour: Reponse) {
        let liste = Liste {
            a_lire: pour == LUES,
            ..Liste::default()
        };
        let etape = Etape::Membranes(liste);
        self.montrer_l_acces(EnCours { etape, ..e }, None);
    }

    /// Le tableau où elle travaillera.
    pub(super) fn tableau_choisi(&self, e: &EnCours) -> Id {
        match &e.ou {
            Some(Ou::Celle { tableau, .. }) => tableau.clone(),
            Some(Ou::Neuve) | None => self.store.project.active_board_id.clone(),
        }
    }

    /// **Les membranes à proposer**, celles qu'il a sélectionnées d'abord, puis celles du tableau qu'il regarde.
    /// Pour lire : celles du même tableau, sauf ce que la sienne porte déjà. Jamais le rideau d'un autre, où l'on
    /// n'écrit pas.
    fn a_proposer(&self, e: &EnCours, liste: &Liste) -> Vec<Trouvee> {
        let sien = self.tableau_choisi(e);
        let deja: HashSet<Id> = match &e.ou {
            Some(Ou::Celle { tableau, membrane }) => {
                let elle = std::slice::from_ref(membrane);
                self.store.portes_par(tableau, elle)
            }
            _ => HashSet::new(),
        };
        let parmi = liste.a_lire.then_some((&sien, &deja));
        self.les_membranes_cherchees(parmi, &liste.ecrit)
    }

    /// **Celles qui répondent à ces mots** ; `parmi` : celles de ce tableau seulement, sauf ce qu'elle a déjà.
    pub(super) fn les_membranes_cherchees(
        &self,
        parmi: Option<(&Id, &HashSet<Id>)>,
        ecrit: &str,
    ) -> Vec<Trouvee> {
        let cherche = pli(ecrit);
        let mots: Vec<&str> = cherche.split_whitespace().collect();
        let mut trouvees = Vec::new();
        for (tableau, a) in self.store.toutes_les_membranes() {
            let ferme = self.store.montre_par_un_autre(tableau).is_some();
            let ailleurs = parmi.is_some_and(|(t, deja)| tableau != t || deja.contains(a.id()));
            if ferme || ailleurs {
                continue;
            }
            let chemin = self.store.chemin_du_tableau(tableau).join(" › ");
            let dans = a.membrane_id().map(|m| self.titre_de(tableau, m));
            let t = Trouvee {
                tableau: tableau.clone(),
                membrane: a.id().to_string(),
                titre: self.titre_de(tableau, a.id()),
                ou: dans.map_or_else(|| chemin.clone(), |m| format!("{chemin}, dans {m}")),
            };
            let dit = pli(&format!("{} {}", t.titre, t.ou));
            if mots.iter().all(|m| dit.contains(m)) {
                trouvees.push(t);
            }
        }
        let choisies = &self.store.selected_annotation_ids;
        let ici = &self.store.project.active_board_id;
        // Un titre qui répond passe devant un endroit : « missions » n'est pas d'abord ce que Missions contient.
        trouvees.sort_by_key(|t| {
            let titre = pli(&t.titre);
            let repond = mots.iter().all(|m| titre.contains(m));
            (!repond, !choisies.contains(&t.membrane), t.tableau != *ici)
        });
        trouvees
    }

    /// La question de la liste, et la liste telle qu'elle se montre.
    fn composer_les_membranes(&self, e: &EnCours, liste: &Liste) -> (Question, Liste) {
        let trouvees = self.a_proposer(e, liste);
        let (mut choix, mut precisions) = (Vec::new(), Vec::new());
        if !liste.a_lire && liste.ecrit.trim().is_empty() {
            choix.push(("Une membrane neuve".to_string(), NEUVE));
        }
        for (i, t) in trouvees.iter().enumerate() {
            let reponse = Reponse::De(Famille::Membrane, i);
            let lue = liste.a_lire && e.lues.contains(&t.membrane);
            choix.push((
                format!("{}{}", if lue { "✓ " } else { "" }, t.titre),
                reponse,
            ));
            let precision = Precision {
                texte: t.ou.clone(),
                ..Default::default()
            };
            precisions.push((reponse, precision));
        }
        choix.push(("Revenir".into(), Reponse::Annuler));
        let qui = e.signature();
        let mut texte = match liste.a_lire {
            true => format!("{qui} lira aussi celles que tu coches, sans pouvoir y écrire."),
            false => format!("{qui} lira et écrira dans la membrane que tu choisis, et dans tout ce qu'elle porte."),
        };
        texte.push_str(match (trouvees.is_empty(), liste.ecrit.trim().is_empty()) {
            (false, _) => " Tape quelques lettres de son nom pour la trouver.",
            (true, true) => "\n\nIl n'y en a pas d'autre sur ce tableau.",
            (true, false) => "\n\nAucune membrane ne porte ces mots.",
        });
        let question = Question {
            titre: match liste.a_lire {
                true => "Que lit-elle d'autre ?",
                false => "Où écrit-elle ?",
            }
            .into(),
            texte,
            champ: Some(Champ {
                selection: Selection::all(&liste.ecrit),
                texte: liste.ecrit.clone(),
            }),
            clavier_au_toucher: true,
            choix,
            precisions,
            ..Default::default()
        };
        let montrees = (trouvees.into_iter()).map(|t| (t.tableau, t.membrane));
        let liste = Liste {
            montrees: montrees.collect(),
            ..liste.clone()
        };
        (question, liste)
    }

    /// Met la liste à l'écran, à jour ; `evidence`, la réponse qui la garde.
    pub(super) fn montrer_les_membranes(
        &mut self,
        e: EnCours,
        liste: &Liste,
        evidence: Option<Reponse>,
    ) {
        let (mut question, liste) = self.composer_les_membranes(&e, liste);
        let rang = |r| question.choix.iter().position(|(_, c)| *c == r);
        question.focus = evidence.and_then(rang).unwrap_or(0);
        let etape = Etape::Membranes(liste);
        let e = Box::new(EnCours { etape, ..e });
        self.demander_sur_un_geste(question, Suite::AccordPublic(e));
    }

    /// **La liste suit son champ**, à chaque image : l'évidence revient sur la première.
    pub(crate) fn suivre_les_membranes_cherchees(&mut self) {
        self.suivre_la_recherche_du_canevas();
        let Some((q, Suite::AccordPublic(e))) = &self.ui.question else {
            return;
        };
        let (Etape::Membranes(liste), Some(champ)) = (&e.etape, &q.champ) else {
            return;
        };
        if champ.texte == liste.ecrit {
            return;
        }
        let cherchee = Liste {
            ecrit: champ.texte.clone(),
            ..liste.clone()
        };
        let (mut question, liste) = self.composer_les_membranes(e, &cherchee);
        question.champ = Some(champ.clone());
        let etape = Etape::Membranes(liste);
        let e = Box::new(EnCours {
            etape,
            ..(**e).clone()
        });
        self.ui.question = Some((question, Suite::AccordPublic(e)));
        self.sonder();
    }

    /// Sa réponse à la liste : une membrane, ou revenir.
    pub(super) fn repondre_a_la_liste_des_membranes(
        &mut self,
        mut e: EnCours,
        liste: Liste,
        reponse: Reponse,
    ) {
        let choisie = match reponse {
            Reponse::De(Famille::Membrane, rang) => liste.montrees.get(rang),
            _ => None,
        };
        match (reponse, choisie) {
            (_, Some((_, membrane))) if liste.a_lire => {
                match e.lues.iter().position(|m| m == membrane) {
                    Some(i) => drop(e.lues.remove(i)),
                    None => e.lues.push(membrane.clone()),
                }
                return self.montrer_les_membranes(e, &liste, Some(reponse));
            }
            (_, Some((tableau, membrane))) => {
                e.ou = Some(Ou::Celle {
                    tableau: tableau.clone(),
                    membrane: membrane.clone(),
                });
            }
            (NEUVE, _) => e.ou = Some(Ou::Neuve),
            // Revenir sans avoir rien choisi pour un accès d'avant : à sa première question.
            _ if e.ou.is_none() && matches!(e.pour, Pour::Avant { .. }) => {
                let etape = Etape::Avant;
                return self.montrer_l_acces(EnCours { etape, ..e }, None);
            }
            _ => {}
        }
        self.ne_garder_que_les_lisibles(&mut e);
        let evidence = if liste.a_lire { LUES } else { OU };
        let etape = Etape::Accord;
        self.montrer_l_acces(EnCours { etape, ..e }, Some(evidence));
    }

    /// Une autre membrane où écrire : celles qu'elle lisait restent, si elles sont du même tableau et pas déjà
    /// dedans.
    fn ne_garder_que_les_lisibles(&self, e: &mut EnCours) {
        let liste = Liste {
            a_lire: true,
            ..Liste::default()
        };
        let lisibles: HashSet<Id> = (self.a_proposer(e, &liste).into_iter())
            .map(|t| t.membrane)
            .collect();
        e.lues.retain(|m| lisibles.contains(m));
    }
}
