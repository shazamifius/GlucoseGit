//! **Ce qui passe d'une IA à l'autre** (fiche 554 § 13) : Claude lit davantage, et écrit aussi dans la membrane
//! de Meta. Un texte piégé posé par Meta peut lui demander d'y recopier ce que Meta n'a pas le droit de lire.
//! Aucune des deux ne sort de son accès, et le secret sort quand même : aucun juge ne le voit. La question le
//! dit donc, quand c'est vrai, et seulement alors.

use super::acces::{EnCours, Etape, Ou, Pour};
use crate::agents::publique::accords::{Accord, Droits};
use crate::app::GlucoseApp;
use glucose_core::types::Id;
use std::collections::HashSet;

/// Au-delà, la question ne se lirait plus : elle dit combien il en reste.
const DITES: usize = 3;

/// Des nœuds du document ouvert.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Part {
    Tout,
    /// Ceux de ce tableau.
    Ces(Id, HashSet<Id>),
}

impl Part {
    fn rien() -> Self {
        Part::Ces(Id::new(), HashSet::new())
    }

    fn touche(&self, autre: &Part) -> bool {
        match (self, autre) {
            (Part::Tout, Part::Tout) => true,
            (Part::Tout, Part::Ces(t, _)) | (Part::Ces(t, _), Part::Tout) => !t.is_empty(),
            (Part::Ces(t, a), Part::Ces(u, b)) => t == u && !a.is_disjoint(b),
        }
    }

    fn tient_dans(&self, autre: &Part) -> bool {
        match (self, autre) {
            (_, Part::Tout) => true,
            (Part::Tout, Part::Ces(..)) => false,
            (Part::Ces(t, a), Part::Ces(u, b)) => a.is_empty() || t == u && a.is_subset(b),
        }
    }
}

/// Ce qu'une IA lit, et où elle écrit.
pub(super) struct Etendue {
    lit: Part,
    ecrit: Part,
}

/// **Ce que lit `de` peut-il arriver à `vers` ?** `de` écrit là où `vers` lit, et lit ce que `vers` ne lit pas.
pub(super) fn passe(de: &Etendue, vers: &Etendue) -> bool {
    de.ecrit.touche(&vers.lit) && !de.lit.tient_dans(&vers.lit)
}

impl GlucoseApp {
    /// Ce que cet accord atteint du document ouvert ; rien, s'il attend sa réponse ou vaut pour un autre.
    fn etendue(&self, a: &Accord, document: Option<&String>) -> Option<Etendue> {
        if a.attend_sa_reponse() {
            return None;
        }
        Some(match &a.droits {
            Droits::Lire => Etendue {
                lit: Part::Tout,
                ecrit: Part::rien(),
            },
            Droits::Ecrire => Etendue {
                lit: Part::Tout,
                ecrit: Part::Tout,
            },
            Droits::Membrane(chez) if Some(&chez.document) == document => {
                let c = &chez.acces;
                self.etendue_de(&c.tableau, &c.membrane, &c.lues)
            }
            Droits::Membrane(_) => return None,
        })
    }

    fn etendue_de(&self, tableau: &str, membrane: &Id, lues: &[Id]) -> Etendue {
        let porte =
            |racines: &[Id]| Part::Ces(tableau.into(), self.store.portes_par(tableau, racines));
        let toutes: Vec<Id> = std::iter::once(membrane).chain(lues).cloned().collect();
        Etendue {
            lit: porte(&toutes),
            ecrit: porte(std::slice::from_ref(membrane)),
        }
    }

    /// Ce que la question donnerait, telle qu'elle est.
    fn etendue_choisie(&self, e: &EnCours) -> Option<Etendue> {
        match (&e.etape, &e.ou) {
            (Etape::Tout | Etape::Avant, _) => {
                let lecture = matches!(e.pour, Pour::Avant { ecrit: false, .. });
                Some(Etendue {
                    lit: Part::Tout,
                    ecrit: if lecture { Part::rien() } else { Part::Tout },
                })
            }
            (_, Some(Ou::Celle { tableau, membrane })) => {
                Some(self.etendue_de(tableau, membrane, &e.lues))
            }
            // Elle n'est pas née : personne d'autre n'y est, sauf qui a tout.
            (_, Some(Ou::Neuve)) => {
                let tableau = self.tableau_choisi(e);
                let neuve = Id::from("·neuve");
                let mut lit = self.store.portes_par(&tableau, &e.lues);
                lit.insert(neuve.clone());
                Some(Etendue {
                    lit: Part::Ces(tableau.clone(), lit),
                    ecrit: Part::Ces(tableau, HashSet::from([neuve])),
                })
            }
            (_, None) => None,
        }
    }

    /// **Les phrases à dire** : ce que chaque autre IA qui a la porte ferait passer à celle-ci, et l'inverse.
    pub(super) fn ce_qui_passe_d_une_ia_a_l_autre(&self, e: &EnCours) -> Option<String> {
        let elle = self.etendue_choisie(e)?;
        let (qui, hote) = (e.signature(), &e.client.hote);
        let mut dites = Vec::new();
        for a in self.etat_de_la_porte().ok()?.accords {
            if a.client_id == e.client.id {
                continue;
            }
            let Some(autre) = self.etendue(&a, e.document.as_ref()) else {
                continue;
            };
            let nom = a.signature();
            if passe(&autre, &elle) {
                dites.push(format!(
                    "{nom} écrit aussi ici : ce qu'elle lit peut arriver chez {hote}."
                ));
            }
            if passe(&elle, &autre) {
                // Tout le document ne dit pas encore si elle écrira.
                let si = match e.etape {
                    Etape::Tout => "Si elle écrit : ",
                    _ => "",
                };
                dites.push(format!(
                    "{si}{nom} lit aussi ici : ce que lit {qui} peut arriver chez {}.",
                    a.hote
                ));
            }
        }
        let reste = dites.len().saturating_sub(DITES);
        dites.truncate(DITES);
        if reste > 0 {
            dites.push(format!("Et {reste} autres passages."));
        }
        (!dites.is_empty()).then(|| dites.join(" "))
    }
}
