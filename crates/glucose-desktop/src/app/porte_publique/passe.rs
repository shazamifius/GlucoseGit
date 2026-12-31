//! **Ce qui passe d'une IA à l'autre** (fiche 554 § 13) : Claude lit davantage, et écrit aussi dans la membrane
//! de Meta. Un texte piégé posé par Meta peut lui demander d'y recopier ce que Meta n'a pas le droit de lire.
//! Aucune des deux ne sort de son accès, et le secret sort quand même : aucun juge ne le voit. La question le
//! dit donc, quand c'est vrai, et seulement alors.

use super::acces::{EnCours, Etape, Ou};
use super::canevas::ias::Ia;
use crate::agents::publique::accords::{Accord, Droits};
use crate::app::GlucoseApp;
use glucose_core::salle::registre::{Empreinte, Permis};
use glucose_core::store::enclos::Ouvre;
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
            // Qui lit tout n'apprend rien de personne : `tient_dans` le dit, même d'une IA qui n'écrit pas.
            (Part::Tout, _) | (_, Part::Tout) => true,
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
            Droits::Tout { ecrire, ou } if ou.couvre(document.map(String::as_str)) => Etendue {
                lit: Part::Tout,
                ecrit: if *ecrire { Part::Tout } else { Part::rien() },
            },
            Droits::Tout { .. } => return None,
            Droits::Membrane(chez) if Some(&chez.document) == document => {
                let c = chez;
                self.etendue_de(&c.tableau, &c.membrane, &c.lues)
            }
            Droits::Membrane(_) | Droits::Canevas(_) => return None,
        })
    }

    fn etendue_de(&self, tableau: &str, membrane: &Id, lues: &[Id]) -> Etendue {
        let reglage = Ouvre {
            ecrites: vec![membrane.clone()],
            lues: lues.to_vec(),
        };
        Etendue {
            lit: Part::Ces(tableau.into(), self.lus_par(tableau, &reglage)),
            ecrit: Part::Ces(tableau.into(), self.store.ecrits_par(tableau, &reglage)),
        }
    }

    /// Ce que ce réglage laisse lire : tout ce que portent ses membranes, écrites ou non.
    pub(super) fn lus_par(&self, tableau: &str, reglage: &Ouvre) -> HashSet<Id> {
        let toutes = [reglage.ecrites.as_slice(), &reglage.lues].concat();
        self.store.portes_par(tableau, &toutes)
    }

    /// Ce que la question donnerait, telle qu'elle est.
    fn etendue_choisie(&self, e: &EnCours) -> Option<Etendue> {
        match (&e.etape, &e.ou) {
            (Etape::Tout | Etape::Avant | Etape::IciAussi, _) => Some(Etendue {
                lit: Part::Tout,
                ecrit: if e.ecrire { Part::Tout } else { Part::rien() },
            }),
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
        let elle = (e.signature(), e.client.hote.clone(), elle);
        // La même IA, qui revient : son accès d'avant n'apprend rien à personne.
        let du_canevas = self.les_ia_du_canevas().iter();
        let ses_cles: Vec<Empreinte> = du_canevas
            .filter(|ia| ia.client_id() == Some(&e.client.id))
            .map(|ia| ia.cle)
            .collect();
        let accords = self.etat_de_la_porte().map_or(Vec::new(), |e| e.accords);
        let accords = accords.iter().filter(|a| a.client_id != e.client.id);
        let mut autres: Vec<Atteint> = accords
            .filter_map(|a| {
                let etendue = self.etendue(a, e.ici.tenu.as_ref())?;
                Some((a.signature(), a.hote.clone(), etendue))
            })
            .collect();
        autres.extend(self.celles_du_canevas(&ses_cles));
        dire_les_passages(&elle, &autres)
    }

    /// La même chose, pour une IA du canevas à qui l'on ouvrirait ces membranes.
    pub(super) fn ce_qui_passerait(&self, ia: &Ia, membranes: &[Permis]) -> Option<String> {
        let elle = (
            ia.signature(),
            ia.hote().to_string(),
            self.etendue_de_permis(&[membranes]),
        );
        let document = self.document_tenu();
        let accords = self.etat_de_la_porte().map_or(Vec::new(), |e| e.accords);
        let mut autres: Vec<Atteint> = (accords.iter())
            .filter_map(|a| {
                let etendue = self.etendue(a, document.as_ref())?;
                Some((a.signature(), a.hote.clone(), etendue))
            })
            .collect();
        autres.extend(self.celles_du_canevas(&[ia.cle]));
        dire_les_passages(&elle, &autres)
    }

    /// Ce qu'atteignent les IA du canevas, sauf celles de ces clés. Deux réglages croisés comptent ensemble : le choix qui
    /// viendra peut rendre l'un ou l'autre.
    fn celles_du_canevas(&self, sauf: &[Empreinte]) -> Vec<Atteint> {
        let ias = self.les_ia_du_canevas().iter();
        ias.filter(|ia| !sauf.contains(&ia.cle) && !ia.reglages.is_empty())
            .map(|ia| {
                let chacun = ia.reglages.iter().map(|(_, r)| r.membranes.as_slice());
                let etendue = self.etendue_de_permis(&chacun.collect::<Vec<_>>());
                (ia.signature(), ia.hote().to_string(), etendue)
            })
            .collect()
    }

    /// Ce que ces réglages atteignent, l'un ou l'autre : chacun se lit seul, « lire seulement » dans l'un ne retire rien à l'autre.
    fn etendue_de_permis(&self, reglages: &[&[Permis]]) -> Etendue {
        let Some(tableau) = reglages.iter().find_map(|r| Some(&r.first()?.tableau)) else {
            return Etendue {
                lit: Part::rien(),
                ecrit: Part::rien(),
            };
        };
        let (mut lit, mut ecrit) = (HashSet::new(), HashSet::new());
        for r in reglages {
            let reglage = Ouvre::sur(tableau, r);
            lit.extend(self.lus_par(tableau, &reglage));
            ecrit.extend(self.store.ecrits_par(tableau, &reglage));
        }
        Etendue {
            lit: Part::Ces(tableau.clone(), lit),
            ecrit: Part::Ces(tableau.clone(), ecrit),
        }
    }
}

/// Une IA : son nom, son adresse, ce qu'elle atteint.
type Atteint = (String, String, Etendue);

fn dire_les_passages((qui, hote, elle): &Atteint, autres: &[Atteint]) -> Option<String> {
    let mut dites = Vec::new();
    for (nom, chez, autre) in autres {
        if passe(autre, elle) {
            dites.push(format!(
                "{nom} écrit aussi ici : ce qu'elle lit peut arriver chez {hote}."
            ));
        }
        if passe(elle, autre) {
            dites.push(format!(
                "{nom} lit aussi ici : ce que lit {qui} peut arriver chez {chez}."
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
