//! **Rendre à une IA sa membrane, quand le canevas a changé de fichier** (🐞 432).
//!
//! # ACCES-7 — un canevas rouvert autrement repose la question, et ne donne rien seul
//!
//! Rejoindre un canevas partagé par son code ouvre un fichier neuf : l'accès, qui tient au fichier (ACCES-3), restait à
//! l'ancien. L'IA lisait « réessaie plus tard », ce qui n'aboutissait jamais, et l'utilisateur ne voyait rien. Il voit
//! maintenant qui attend. Si le document ouvert porte la même membrane, au même nom et sur le même tableau, une question
//! propose de la lui rendre ici : c'est son clic qui donne, jamais la ressemblance. Une copie reçue d'un autre porte
//! aussi cette membrane. Sinon, une phrase dit que cette IA attend, une fois par document.
//!
//! L'IA, elle, lit toujours la même chose, que la membrane soit là ou non : rien du document ouvert ne lui parvient.

use super::acces::{EnCours, Etape, Ou, RETIRER};
use crate::agents::publique::accords::{Accord, Chez, Droits};
use crate::app::GlucoseApp;
use crate::ui::question::{Question, Reponse};

/// La question : où elle travaillait, et ce que rendre change.
pub(super) fn question_sa_membrane(e: &EnCours, titre: &str) -> Question {
    let (qui, nom, hote) = (e.signature(), &e.ici.nom, &e.client.hote);
    let lit = match e.lues.len() {
        0 => String::new(),
        1 => " Elle y lira aussi une autre membrane, comme avant.".into(),
        n => format!(" Elle y lira aussi {n} autres membranes, comme avant."),
    };
    Question {
        titre: format!("{hote} attend sa membrane"),
        texte: format!(
            "{qui} avait la membrane {titre} dans un autre fichier. La même est dans {nom}, que tu as ouvert : c'est \
             ce qui arrive quand on rejoint un canevas partagé avec son code.\n\nSi tu la lui rends ici, elle y lira et y \
             écrira, et ne l'aura plus dans l'autre fichier.{lit} Ce qu'elle lit part chez {hote}, et ne se reprend \
             pas. Si ce document te vient de quelqu'un d'autre, regarde d'abord ce qu'elle porte."
        ),
        choix: vec![
            (format!("Lui rendre {titre} ici"), Reponse::Oui),
            ("Lui reprendre tout son accès".into(), RETIRER),
            ("Pas ici".into(), Reponse::Annuler),
        ],
        focus: 2,
        ..Default::default()
    }
}

/// L'accès à une membrane d'un autre document que celui-ci.
pub(super) fn d_un_autre<'a>(a: &'a Accord, ici: Option<&str>) -> Option<&'a Chez> {
    match &a.droits {
        Droits::Membrane(chez) if ici != Some(chez.document.as_str()) => Some(chez),
        _ => None,
    }
}

impl GlucoseApp {
    /// **L'IA de cette clé frappe, et son document n'est pas celui qui est ouvert.**
    pub(super) fn dire_qu_elle_attend(&mut self, cle: Option<&str>) {
        let etat = self.etat_de_la_porte().ok();
        let accord = cle.and_then(|cle| etat.as_ref()?.accord_de(cle).cloned());
        if let Some(a) = accord {
            self.demander_pour_sa_membrane(&a);
        }
    }

    pub(super) fn demander_pour_sa_membrane(&mut self, a: &Accord) {
        let ici = self.document_tenu();
        let Some(chez) = d_un_autre(a, ici.as_deref()) else {
            return;
        };
        let tues = &self.lancement.agents.acces.tues;
        if tues.se_tait_ici(&a.hote, ici.as_deref()) || self.ui.question.is_some() {
            return;
        }
        let c = &chez.acces;
        if !self.est_une_membrane(&c.tableau, &c.membrane) {
            // Pas un refus : rejoint dans ce même fichier, le canevas y met sa membrane, et la question se pose.
            let dite = (a.client_id.clone(), ici);
            if self.lancement.agents.acces.dites.contains(&dite) {
                return;
            }
            self.lancement.agents.acces.dites.push(dite);
            return self.ui.show_toast_a_lire(format!(
                "{} attend : sa membrane est dans un autre document. Rouvre-le, ou reconnecte-la depuis ton IA pour lui \
                 en donner une ici.",
                a.hote
            ));
        }
        let lues = (c.lues.iter()).filter(|m| self.est_une_membrane(&c.tableau, m));
        let e = EnCours {
            ou: Some(Ou::Celle {
                tableau: c.tableau.clone(),
                membrane: c.membrane.clone(),
            }),
            lues: lues.cloned().collect(),
            etape: Etape::SaMembrane,
            ..EnCours::ici_aussi(a, self.ici(), crate::app::agents::a_present())
        };
        self.montrer_l_acces_demande(e);
    }

    /// « Lui rendre ici » : le même accès, dans ce document. Il garde sa marque : ce qu'elle y avait posé reste à elle.
    pub(super) fn rendre_sa_membrane(&mut self, e: &EnCours) {
        let dit = match self.chez_elle(e) {
            Err(pourquoi) => pourquoi,
            Ok((neuf, titre)) => {
                let fait =
                    self.sur_l_etat_de_la_porte(|etat| etat.rendre_sa_membrane(&e.client.id, neuf));
                match fait {
                    None => e.n_attend_plus(),
                    Some((a, Ok(()))) => format!("{} retrouve {titre}.", a.signature()),
                    Some((a, Err(e))) => format!(
                        "{} retrouve {titre}, mais le disque ne l'a pas noté ({e}) : Glucose le redemandera au prochain \
                         lancement.",
                        a.signature()
                    ),
                }
            }
        };
        self.ui.show_toast_a_lire(dit);
        self.sonder();
    }
}
