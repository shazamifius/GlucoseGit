//! **Une saisie, un seul geste dans le fichier** (fiche 326 ; accepté le 11/12).
//!
//! Chaque ligne gagnée en tapant est un pas : la hauteur du texte, ce qu'elle écarte (FONDRE-145).
//! La pile d'annulation les fondait déjà en un Ctrl+Z ; le fichier les gardait tous — une note
//! tapée dix minutes y laissait 105 gestes. Les pas d'une même saisie (même étiquette, même main)
//! sont maintenant **retenus** ici, fondus comme la pile les fond, et s'écrivent en un geste quand
//! la saisie finit, ou dès qu'autre chose doit s'écrire après eux (un autre geste, un instantané,
//! un jalon) : l'ordre du fichier reste l'ordre vrai.
//!
//! # Un plantage ne perd rien de plus qu'avant
//!
//! Le nœud neuf naît d'un geste à lui, écrit tout de suite. Le texte tapé est gardé à côté par le
//! scribe ([`super::super::scribe`]), accroché au dernier geste écrit : un pas retenu ne déplace
//! pas ce point, et la saisie se retrouve à la réouverture. Ce qu'un plantage perd est la hauteur
//! mesurée en tapant, que la saisie rendue remesure. Quand des pas retenus s'écrivent alors que la
//! saisie continue, elle est confiée de nouveau, accrochée après eux.

use super::Ecriture;
use crate::persist::relecture::Relecture;
use crate::persist::scribe::Ordre;
use glucose_core::store::journal::{Ecrit, Etiquette, Main, Transaction};

/// Les pas d'une saisie, fondus, pas encore confiés au scribe.
pub(super) struct Retenue {
    etiquette: Etiquette,
    main: Main,
    instant: i64,
    transaction: Transaction,
    /// Les noms dans la salle de ses pas (fiche 269) : un seul geste les porte tous.
    noms: Vec<String>,
    /// Les rectifications qui le visent (RECTIF-1), écrites après lui.
    notes: Vec<(Vec<String>, String)>,
}

/// Une image déposée s'écrit tout de suite (fiche 462) : aucune saisie gardée à côté ne la rendrait.
fn est_une_saisie(e: &Etiquette) -> bool {
    matches!(e, Etiquette::Saisie(_))
}

/// Cet écrit est-il un pas de saisie ? Les autres s'écrivent tout de suite.
pub(super) fn se_retient(ecrit: &Ecrit) -> bool {
    ecrit.etiquette.as_ref().is_some_and(est_une_saisie)
}

impl Ecriture {
    /// Confie un écrit à l'histoire — tout de suite, ou retenu avec les pas de sa saisie. Rend
    /// le rang du geste qui le portera.
    pub(super) fn confier(&mut self, ecrit: Ecrit, instant: i64) -> usize {
        let Ecrit {
            transaction,
            main,
            nom,
            etiquette,
            ..
        } = ecrit;
        let etiquette = etiquette.filter(est_une_saisie);
        let meme = |r: &Retenue| Some(r.etiquette) == etiquette && r.main == main;
        if !self.retenue.as_ref().is_some_and(meme) {
            self.liberer();
        }
        let rang = self.tenue.gestes;
        match (self.retenue.as_mut(), etiquette) {
            (Some(r), _) => {
                r.transaction.fondre_le_pas(transaction);
                r.instant = instant;
                r.noms.extend(nom);
            }
            (None, Some(etiquette)) => {
                self.retenue = Some(Retenue {
                    etiquette,
                    main,
                    instant,
                    transaction,
                    noms: nom.into_iter().collect(),
                    notes: Vec::new(),
                });
            }
            (None, None) => self.ecrire_le_geste(&main, transaction, instant, nom),
        }
        rang
    }

    /// **Écrit les pas retenus**, en un geste. Une saisie revenue à son point de départ n'écrit
    /// rien. La saisie en cours, s'il y en a une, se raccroche après lui.
    pub fn liberer(&mut self) {
        let Some(r) = self.retenue.take() else {
            return;
        };
        if r.transaction.is_empty() {
            return;
        }
        let rang = self.tenue.gestes;
        let mut noms = r.noms.into_iter();
        self.ecrire_le_geste(&r.main, r.transaction, r.instant, noms.next());
        for nom in noms {
            self.tenue.noms.retenir(nom, rang);
        }
        for (sujets, texte) in r.notes {
            self.rectifier(Some(rang), (&sujets, &texte), r.instant);
        }
        self.raccrocher_la_frappe();
    }

    /// Ce qui est tapé tient maintenant au dernier geste écrit.
    pub(super) fn raccrocher_la_frappe(&self) {
        if self.saisie.is_some() {
            self.scribe.envoyer(Ordre::Saisie(self.saisie.clone()));
        }
    }

    /// Combien de gestes le fichier porte, les pas retenus compris : ils s'écrivent d'abord.
    pub(crate) fn combien_de_gestes(&mut self) -> usize {
        self.liberer();
        self.tenue.gestes
    }

    /// Combien de gestes il porte déjà, sans rien écrire : une saisie en cours n'y est pas encore.
    pub(crate) fn gestes_ecrits(&self) -> usize {
        self.tenue.gestes
    }

    /// **Le fichier, prêt à être relu sur un autre fil** : tout ce qui est fait y est.
    pub fn pret_a_relire(&mut self) -> Option<Relecture> {
        self.liberer();
        self.a_relire()
    }

    /// Le fichier, jusqu'où le scribe a écrit tout ce qu'on lui a confié.
    pub(super) fn a_relire(&self) -> Option<Relecture> {
        Some(Relecture {
            fin: self.scribe.textes_ecrits().ok()?,
            chemin: self.chemin.clone(),
        })
    }

    /// Une rectification d'un geste encore retenu attend qu'il s'écrive. Rend `false` si le rang
    /// n'est pas écrit et que rien ne l'attend : il n'y a rien à rectifier.
    pub(super) fn retenir_la_note(&mut self, rang: usize, note: (&[String], &str)) -> bool {
        if rang < self.tenue.gestes {
            return true;
        }
        if let Some(r) = self.retenue.as_mut() {
            r.notes.push((note.0.to_vec(), note.1.to_string()));
        }
        false
    }

    /// Confie un geste au scribe, qui l'encode (fiche 326).
    fn ecrire_le_geste(
        &mut self,
        main: &Main,
        transaction: Transaction,
        instant: i64,
        nom: Option<String>,
    ) {
        self.ecrire_l_ajuste();
        let mut ordres = Vec::new();
        self.tenue
            .geste((main, transaction, nom), instant, &mut ordres);
        self.scribe.envoyer_la_suite(ordres);
    }

    /// Combien de gestes se sont écrits depuis la dernière fois : la réglette de la Time Machine
    /// s'allonge d'autant.
    pub fn prendre_les_gestes_ecrits(&mut self) -> usize {
        std::mem::take(&mut self.tenue.a_noter)
    }
}
