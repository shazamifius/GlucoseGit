//! **Rendre à un document ce que son disque avait refusé** (🐞 278), gardé à l'abri par le scribe
//! ([`super::super::scribe::abri`]), Glucose tué ou relancé entre-temps.
//!
//! **Les textes** s'écrivent avant que le document ne se lise, par un scribe ordinaire : l'ouverture ne sait rien de tout
//! ceci, elle lit un fichier entier. **Les images** se confient au scribe du document une fois ouvert : elles se montrent
//! depuis l'abri, et une photo encore trop grosse n'empêche pas d'y écrire.

use super::Ecriture;
use crate::app::GlucoseApp;
use crate::persist::objets::{Objets, Source};
use crate::persist::recuperation;
use crate::persist::scribe::abri::{chemin_des_textes, images_a_l_abri, lire_les_textes, Textes};
use crate::persist::scribe::{chemin_de_saisie, Octets, Ordre};
use glucose_core::persist::histoire::{self, nature, Ouvert};
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Ce que l'abri a rendu au document qui s'ouvre.
#[derive(Default)]
pub struct Rendu {
    changements: usize,
    /// Le document a continué autrement : ce qui attendait est là, de côté.
    range: Option<PathBuf>,
    /// La fin interrompue du fichier, mise de côté pour écrire à sa place.
    fin: Option<PathBuf>,
}

/// **Rend les textes qui attendaient.** Une erreur : le disque refuse encore.
fn rendre(document: &Path, saisies: &Path) -> Result<Rendu, String> {
    let abri = chemin_des_textes(&chemin_de_saisie(saisies, document));
    let Ok(octets) = std::fs::read(&abri) else {
        return Ok(Rendu::default());
    };
    let mut lu = BufReader::new(File::open(document).map_err(|e| e.to_string())?);
    let ouvert = histoire::ouvrir(&mut lu).map_err(|e| e.to_string())?;
    if ouvert.geste_en_echec.is_some() {
        return Ok(Rendu::default()); // Il ne s'écrit pas sur place : rien ne peut le suivre, et l'abri reste.
    }
    let suite = lire_les_textes(&octets).and_then(|t| ce_qui_manque(t, &ouvert, &mut lu));
    let Some(ordres) = suite else {
        // Illisible, ou le document a continué sans lui : rien ne s'efface sans avoir été rangé.
        let range = recuperation::ranger(&abri, saisies).ok();
        return Ok(Rendu {
            range,
            ..Rendu::default()
        });
    };
    let changements = ordres.iter().filter(|o| est_un_geste(o)).count();
    let (mut fin, mut tout) = (None, true);
    if !ordres.is_empty() {
        let objets = Arc::new(Objets::default());
        let ici = document.to_path_buf();
        let (e, _) = Ecriture::reprendre(&ouvert, ici, &objets, (saisies, false))?;
        fin = e.mise_de_cote().map(Path::to_path_buf);
        for ordre in ordres {
            e.scribe.envoyer(ordre);
        }
        // Refusés, son scribe les remet à l'abri en s'arrêtant.
        e.scribe.textes_ecrits()?;
        tout = e.scribe.en_attente() == 0;
    }
    // Une frappe que son dossier refuse encore reste ici.
    if tout {
        std::fs::remove_file(&abri).map_err(|e| e.to_string())?;
    }
    Ok(Rendu {
        changements,
        range: None,
        fin,
    })
}

fn est_un_geste(o: &Ordre) -> bool {
    matches!(o, Ordre::Entree { nature, .. } if *nature == nature::GESTE)
}

/// **De ces textes, ceux que le document n'a pas** : Glucose a pu être tué juste après que le disque en a repris quelques-uns,
/// ou tous, avant que l'abri ne suive. `None` : le document a continué autrement, et rien ne peut plus le suivre.
fn ce_qui_manque(t: Textes, ouvert: &Ouvert, r: &mut (impl Read + Seek)) -> Option<Vec<Ordre>> {
    let Textes { point, mut ordres } = t;
    // Le dernier de ces gestes que le fichier porte : tout ce qui le précède y est aussi, ils s'écrivent dans l'ordre.
    let ecrit = (0..ordres.len()).rev().find_map(|i| match &ordres[i] {
        Ordre::Entree { nature, contenu } if *nature == nature::GESTE => {
            Some((i, rang_du_geste(contenu, ouvert, r)?))
        }
        _ => None,
    });
    let suit = match ecrit {
        Some((_, rang)) => rang + 1 == ouvert.gestes.len(),
        None => point == ouvert.dernier_geste,
    };
    ordres.drain(..ecrit.map_or(0, |(i, _)| i + 1));
    ordres.retain(|o| !deja_dit(o, ouvert));
    match suit {
        true => Some(ordres),
        // D'autres gestes sont venus après eux : une vue ou un jalon de ce moment-là ne manque à personne.
        false => {
            let compte = |o: &Ordre| {
                est_un_geste(o)
                    || matches!(o, Ordre::Entree { nature, .. } if *nature == nature::NOTE)
            };
            (!ordres.iter().any(compte)).then(Vec::new)
        }
    }
}

/// Le rang de ce geste dans le fichier, s'il y est : le même, octet pour octet.
fn rang_du_geste(contenu: &[u8], ouvert: &Ouvert, r: &mut (impl Read + Seek)) -> Option<usize> {
    let g = histoire::lire_geste(contenu).ok()?;
    (0..ouvert.gestes.len()).rev().find(|&i| {
        let la = &ouvert.gestes[i];
        let mut lus = vec![0; contenu.len()];
        (la.instant, la.auteur, la.tranche.longueur) == (g.instant, g.auteur, contenu.len() as u64)
            && r.seek(SeekFrom::Start(la.tranche.offset)).is_ok()
            && r.read_exact(&mut lus).is_ok()
            && lus == contenu
    })
}

/// Un écrit, un jalon : rendus deux fois, ils se liraient deux fois.
fn deja_dit(o: &Ordre, ouvert: &Ouvert) -> bool {
    match o {
        Ordre::Entree { nature, contenu } if *nature == nature::NOTE => {
            (ouvert.notes.iter()).any(|n| histoire::contenu_note(n) == *contenu)
        }
        Ordre::Entree { nature, contenu } if *nature == nature::JALON => {
            (ouvert.jalons.iter()).any(|(_, j)| histoire::contenu_jalon(j) == *contenu)
        }
        _ => false,
    }
}

impl Ecriture {
    /// **Confie au scribe les images que ce document avait à l'abri**, et les montre de là en attendant.
    pub(crate) fn reprendre_ses_images(
        &mut self,
        ouvert: &Ouvert,
        saisies: &Path,
        objets: &Objets,
    ) {
        for (cle, octets) in images_a_l_abri(&chemin_de_saisie(saisies, &self.chemin)) {
            let Octets::Tranche {
                fichier,
                empreinte,
                offset,
                longueur,
            } = &octets
            else {
                continue;
            };
            if ouvert.liens.contains_key(&cle) {
                let _ = std::fs::remove_file(fichier);
                continue;
            }
            let source = Source::Ailleurs {
                fichier: fichier.clone(),
                empreinte: *empreinte,
                offset: *offset,
                longueur: *longueur,
            };
            objets.poser(&cle, source);
            self.confiees.insert(cle.clone());
            self.scribe.envoyer(Ordre::Sceller { cle, octets });
        }
    }
}

impl GlucoseApp {
    /// Avant d'ouvrir ce document : ce que son disque avait refusé y revient. Refusé encore, le document se montre sans
    /// s'écrire ([`crate::persist::disque`]) : continué sans eux, ils ne pourraient plus jamais le suivre. Ils restent à l'abri.
    pub(crate) fn rendre_ce_qui_attendait(&mut self, document: &Path) {
        (self.disque.rendu, self.disque.refuse_encore) =
            match rendre(document, &self.disque.brouillons) {
                Ok(rendu) => (rendu, None),
                Err(e) => (Rendu::default(), Some(e)),
            };
    }

    /// Ce que l'ouverture dit de plus ; vrai si c'est une alerte.
    pub(crate) fn dire_ce_qui_est_rendu(&mut self, mut message: String) -> (String, bool) {
        let Rendu {
            changements,
            range,
            fin,
        } = std::mem::take(&mut self.disque.rendu);
        match changements {
            0 => {}
            1 => message += " — un changement que le disque avait refusé est revenu",
            n => message += &format!(" — {n} changements que le disque avait refusés sont revenus"),
        }
        if let Some(fin) = fin {
            message += &format!(
                " — sa fin interrompue est mise de côté{}",
                recuperation::dans(&fin, self.ui.documents_ranges)
            );
        }
        let alerte = range.is_some();
        if let Some(range) = range {
            message += &format!(
                " — des changements que le disque avait refusés ne peuvent plus le suivre : il a continué sans eux. Ils \
                 sont gardés{}",
                recuperation::dans(&range, self.ui.documents_ranges)
            );
        }
        (message, alerte)
    }
}
