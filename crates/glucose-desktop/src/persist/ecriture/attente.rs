//! **Rendre à un document ce que son disque avait refusé** (🐞 278) : gardé à l'abri par le scribe
//! ([`super::super::scribe::abri`]), Glucose tué ou relancé entre-temps. Cela s'écrit **avant** que le document ne se lise,
//! par un scribe ordinaire : l'ouverture ne sait rien de tout ceci, elle lit un fichier entier.

use super::Ecriture;
use crate::app::GlucoseApp;
use crate::persist::objets::Objets;
use crate::persist::recuperation;
use crate::persist::scribe::abri::{chemin_de_l_abri, lire_l_abri};
use crate::persist::scribe::Ordre;
use glucose_core::persist::histoire::{self, Chaine};
use std::path::Path;
use std::sync::Arc;

/// **Rend ce qui attendait**, et combien de changements. Une erreur : le disque refuse encore.
fn rendre(document: &Path, saisies: &Path) -> Result<usize, String> {
    let abri = chemin_de_l_abri(saisies, document);
    let Ok(octets) = std::fs::read(&abri) else {
        return Ok(0);
    };
    let lu = std::fs::File::open(document).map_err(|e| e.to_string())?;
    let ouvert = histoire::ouvrir(&mut std::io::BufReader::new(lu)).map_err(|e| e.to_string())?;
    if ouvert.geste_en_echec.is_some() {
        return Ok(0); // Il ne s'écrit pas sur place : rien ne peut le suivre, et l'abri reste.
    }
    let suite = lire_l_abri(&octets).and_then(|(point, o)| ce_qui_manque(o, point, ouvert.chaine));
    let Some(ordres) = suite else {
        // Illisible, ou le document a continué sans lui : rien ne s'efface sans avoir été rangé.
        let _ = recuperation::ranger(&abri, saisies);
        return Ok(0);
    };
    let changements = |o: &&Ordre| matches!(o, Ordre::Entree { nature, .. } if *nature == histoire::nature::GESTE);
    let combien = ordres.iter().filter(changements).count();
    let objets = Arc::new(Objets::default());
    let (e, _) = Ecriture::reprendre(&ouvert, document.to_path_buf(), &objets, (saisies, false))?;
    for ordre in ordres {
        e.scribe.envoyer(ordre);
    }
    e.synchroniser()?;
    drop(e);
    std::fs::remove_file(&abri).map_err(|e| e.to_string())?;
    Ok(combien)
}

/// De ces ordres, accrochés à `point`, ceux que le document, arrêté à `ici`, n'a pas encore : Glucose tué juste après que le
/// disque en a repris quelques-uns. `None` : le document a continué autrement.
fn ce_qui_manque(ordres: Vec<Ordre>, point: Chaine, ici: Chaine) -> Option<Vec<Ordre>> {
    let (mut chaine, mut manquent, mut ecrits) = (point, Vec::new(), point == ici);
    for ordre in ordres {
        match &ordre {
            // Une image refusée attend seule : ce qui la suivait a pu s'écrire sans elle.
            Ordre::Entree { nature, contenu } if !ecrits => {
                chaine.encadrer(*nature, contenu);
                ecrits = chaine == ici;
            }
            _ => manquent.push(ordre),
        }
    }
    ecrits.then_some(manquent)
}

impl GlucoseApp {
    /// Avant d'ouvrir ce document : ce que son disque avait refusé y revient. Refusé encore, le document se montre sans
    /// s'écrire ([`crate::persist::disque`]) : continué sans eux, ils ne pourraient plus jamais le suivre. Ils restent à l'abri.
    pub(crate) fn rendre_ce_qui_attendait(&mut self, document: &Path) {
        let rendu = rendre(document, &self.disque.brouillons);
        self.disque.rendus = *rendu.as_ref().unwrap_or(&0);
        self.disque.refuse_encore = rendu.err();
    }

    /// Ce que l'ouverture dit de plus.
    pub(crate) fn dire_ce_qui_est_rendu(&mut self, message: String) -> String {
        match std::mem::take(&mut self.disque.rendus) {
            0 => message,
            1 => format!("{message} — un changement que le disque avait refusé est revenu"),
            n => format!("{message} — {n} changements que le disque avait refusés sont revenus"),
        }
    }
}
