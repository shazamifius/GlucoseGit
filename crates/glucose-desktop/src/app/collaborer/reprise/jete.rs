//! **La salle d'un document jeté l'attend à côté** (fiche 732) : un autre document qui prend son nom n'y entre pas (🐞 270), et lui y
//! revient si on le reprend.
//!
//! **Elle se range sous l'endroit où il est**, pas sous celui d'où il vient : au téléphone, tout s'appelle « Canevas 1 », et le second
//! jeté écrasait le code du premier. C'était peut-être le seul qui arrête ce partage.

use super::{lire, mettre_de_cote, retenir, tous, Souvenir, DE_COTE};
use crate::app::GlucoseApp;
use glucose_core::salle::code::Code;
use std::path::Path;

/// **Ce fichier n'est plus là, et on le sait** (🐞 601). Un endroit qu'on n'a pas le droit de regarder n'est pas un endroit vide : macOS
/// ferme la Corbeille à une application, et le document qui y attend passait pour parti.
pub(super) fn n_y_est_plus(fichier: &Path) -> bool {
    matches!(fichier.try_exists(), Ok(false))
}

/// **Il reviendra peut-être** : son dossier n'est pas là non plus, comme celui d'une clé USB débranchée.
pub(super) fn y_est_peut_etre(fichier: &Path) -> bool {
    !n_y_est_plus(fichier) || fichier.parent().is_none_or(n_y_est_plus)
}

fn de_cote(document: &Path) -> String {
    format!("{}{DE_COTE}", document.display())
}

/// **Le souvenir mis de côté qui est le sien**, et sa clé : un autre avait pris son nom ; ou il est ressorti de la Corbeille à la main,
/// sans passer par Glucose — revenu d'où il vient, il n'est plus où on l'avait jeté. Tant qu'il y est, celui-ci n'est que sa copie.
pub(super) fn le_sien_de_cote(
    canevas: &Path,
    document: &Path,
    le_sien: impl Fn(&Souvenir) -> bool,
) -> Option<(String, Souvenir)> {
    let nom = document.display().to_string();
    tous(canevas).into_iter().find_map(|(cle, s)| {
        let ou = cle.strip_suffix(DE_COTE)?;
        let s = Souvenir::lu(&s)?;
        let ici = match &s.jete_de {
            None => ou == nom,
            Some(dou) => *dou == nom && n_y_est_plus(Path::new(ou)),
        };
        (ici && s.trace.is_some() && le_sien(&s)).then_some((cle, s))
    })
}

/// Un fichier arrive ici : le souvenir de celui qui y était, parti sans Glucose, retourne sous le nom d'où il venait.
fn liberer(canevas: &Path, ou: &Path) -> Result<(), String> {
    let Some(parti) = lire(canevas, &de_cote(ou)) else {
        return Ok(());
    };
    if let Some(dou) = parti.jete_de.clone() {
        let la_bas = de_cote(Path::new(&dou));
        if lire(canevas, &la_bas).is_none() {
            retenir(canevas, &la_bas, Some(&rendu(parti)))?;
        }
    }
    retenir(canevas, &de_cote(ou), None)
}

const IL_CONTINUE: &str = " Son partage continue sans toi.";
const POUR_L_ARRETER: &str = " Son partage continue sans toi. Pour l'arrêter, reprends-le.";

/// Le code gardé ici arrête-t-il ce partage ?
fn l_arrete(s: &Souvenir) -> bool {
    Code::lire_le_texte(&s.code).is_some_and(|c| c.peut_administrer())
}

/// Le même, qui n'est plus celui d'un jeté.
pub(super) fn rendu(s: Souvenir) -> Souvenir {
    Souvenir { jete_de: None, ..s }
}

impl GlucoseApp {
    /// Jeté, il est là maintenant. Rend ce qu'il faut dire de son partage : quitté ou non, les autres le voient encore.
    pub(crate) fn sa_salle_attend_a_cote(&mut self, document: &Path, ou: &Path) -> &'static str {
        let canevas = &self.disque.canevas;
        let nom = document.display().to_string();
        let sien = lire(canevas, &nom);
        let dit = match &sien {
            None => "",
            Some(s) if l_arrete(s) => POUR_L_ARRETER,
            Some(_) => IL_CONTINUE,
        };
        let fait = liberer(canevas, ou).and_then(|()| {
            let Some(s) = sien else { return Ok(()) };
            let jete = Souvenir {
                jete_de: Some(nom.clone()),
                ..s
            };
            retenir(canevas, &de_cote(ou), Some(&jete))?;
            retenir(canevas, &nom, None)
        });
        if let Err(e) = fait {
            crate::dire_erreur!(
                "[Glucose] document jeté : son partage n'est pas mis de côté ({e})"
            );
        }
        dit
    }

    /// Combien de ces jetés ont un partage que seul le code gardé ici arrête.
    pub(crate) fn partages_a_arreter<'a>(&self, jetes: impl Iterator<Item = &'a Path>) -> usize {
        let sien = |ou: &Path| lire(&self.disque.canevas, &de_cote(ou));
        jetes.filter_map(sien).filter(l_arrete).count()
    }

    /// Repris, même sous un autre nom, il retrouve sa salle.
    pub(crate) fn sa_salle_revient(&mut self, ou: &Path, place: &Path) {
        let canevas = &self.disque.canevas;
        let Some(s) = lire(canevas, &de_cote(ou)) else {
            return;
        };
        let nom = place.display().to_string();
        let fait = (lire(canevas, &nom))
            .map_or(Ok(()), |autre| mettre_de_cote(canevas, &nom, &autre))
            .and_then(|()| retenir(canevas, &nom, Some(&rendu(s))))
            .and_then(|()| retenir(canevas, &de_cote(ou), None));
        if let Err(e) = fait {
            crate::dire_erreur!("[Glucose] document repris : son partage ne l'a pas suivi ({e})");
        }
    }

    /// Effacé pour de bon : son code n'ouvre plus rien d'ici.
    pub(crate) fn oublier_la_salle_de_cote(&mut self, ou: &Path) {
        if lire(&self.disque.canevas, &de_cote(ou)).is_none() {
            return;
        }
        if let Err(e) = retenir(&self.disque.canevas, &de_cote(ou), None) {
            crate::dire_erreur!("[Glucose] document effacé : son code n'est pas oublié ({e})");
        }
    }
}
