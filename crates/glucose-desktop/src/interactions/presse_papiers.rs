//! **Quel presse-papiers** : celui du système pour l'application, un à soi pour chaque fil
//! d'épreuve.
//!
//! Les épreuves jouent `Ctrl+C`, `Ctrl+X` et `Ctrl+V` sur le vrai [`crate::app::GlucoseApp`].
//! Par le presse-papiers du système, chaque `cargo test` remplaçait ce que l'utilisateur venait
//! de copier — et un collage lisait ce qu'il y avait mis. Le presse-papiers du système se prend
//! donc au lancement de l'application, comme son dossier (`main.rs`) ; sans cela, chaque fil a
//! le sien, en mémoire, et deux épreuves qui tournent ensemble ne se lisent pas l'une l'autre.
//!
//! **Sous Android**, `arboard` ne sait rien faire : celui du système passe par la porte que Java
//! branche au lancement (fiche 171) ; sans elle, celui de Glucose seul (fiche 54).

pub(crate) use crate::plateforme::presse_papiers::{Lu, Prise};
use crate::plateforme::selection::Image;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};

static DU_SYSTEME: AtomicBool = AtomicBool::new(false);

/// **L'application prend le presse-papiers du système**, pour tout le processus.
pub fn prendre_celui_du_systeme() {
    DU_SYSTEME.store(true, Ordering::Relaxed);
    crate::plateforme::presse_papiers::tenir();
}

/// Ce que porte le presse-papiers à soi d'un fil. Écrire l'une de ses formes efface les
/// autres, comme dans celui du système.
#[derive(Default)]
struct Contenu {
    texte: Option<String>,
    /// Un lot de nœuds (fiche 51 § 2) : comme celui du système, écrire un texte seul l'efface.
    lot: Option<Vec<u8>>,
    /// L'image seule d'une sélection copiée (COPIER-1), en PNG.
    image: Option<Vec<u8>>,
    /// **Une panne voulue** (🐞 151) : la lecture de cette forme (`None` : de chacune) échoue de
    /// cette cause, comme un système qui refuse — ce qu'une épreuve fait dire au geste.
    #[cfg(test)]
    panne: Option<(Option<&'static str>, String)>,
}

thread_local! {
    /// Le presse-papiers à soi d'un fil.
    static A_SOI: RefCell<Contenu> = RefCell::new(Contenu::default());
}

/// **Oublie le presse-papiers à soi de ce fil** : une partie du singe ne colle pas ce qu'une
/// autre a copié (fiche 230 § 2).
#[cfg(test)]
pub(crate) fn oublier_le_sien() {
    A_SOI.with(|c| *c.borrow_mut() = Contenu::default());
}

/// **Le presse-papiers à soi de ce fil tombe en panne** : la lecture de `forme` (« texte »,
/// « image », « fichiers », « lot » ; `None` : de chacune) échoue de cette cause ; « écriture », celle d'un texte.
#[cfg(test)]
pub(crate) fn tomber_en_panne(forme: Option<&'static str>, cause: &str) {
    A_SOI.with(|c| c.borrow_mut().panne = Some((forme, cause.to_string())));
}

/// La panne voulue d'une épreuve pour cette forme, s'il y en a une ; hors épreuve, jamais.
fn panne(_forme: &str) -> Result<(), String> {
    #[cfg(test)]
    if let Some((f, cause)) = A_SOI.with(|c| c.borrow().panne.clone()) {
        if f.is_none_or(|f| f == _forme) {
            return Err(cause);
        }
    }
    Ok(())
}

/// Un presse-papiers ouvert : celui du système passe par sa porte
/// ([`crate::plateforme::presse_papiers`] — Wayland, X11, Windows ou macOS, elle choisit).
pub enum Acces {
    Systeme,
    ASoi,
}

/// **Ouvre le presse-papiers** — celui du système si l'application l'a pris, et si le système
/// en a un que Glucose sait lire.
pub fn ouvrir() -> Result<Acces, String> {
    if DU_SYSTEME.load(Ordering::Relaxed) {
        let systeme = crate::plateforme::presse_papiers::disponible().map(|()| Acces::Systeme);
        // Sans la porte de Java, celui de Glucose seul : copier et coller entre ses nœuds.
        #[cfg(target_os = "android")]
        return Ok(systeme.unwrap_or(Acces::ASoi));
        #[cfg(not(target_os = "android"))]
        return systeme;
    }
    Ok(Acces::ASoi)
}

impl Acces {
    /// **Une autre application sert-elle ce qu'on lit ?** Alors on ne l'attend pas sur le fil qui dessine
    /// (🐞 305). Celui d'une épreuve est là ; celui d'Android, c'est le système qui le sert.
    pub fn se_fait_attendre(&self) -> bool {
        matches!(self, Acces::Systeme) && cfg!(not(target_os = "android"))
    }

    /// Porte-t-il un texte ? Sans le lire (🐞 445) ; `None` si le système ne le dit pas.
    pub fn porte_un_texte(&self) -> Option<bool> {
        match self {
            Acces::Systeme => crate::plateforme::presse_papiers::porte_un_texte(),
            Acces::ASoi => Some(A_SOI.with(|c| c.borrow().texte.is_some())),
        }
    }

    /// **Porte-t-il de quoi coller** : un texte, une image, des fichiers, un lot de Glucose ? Sans le lire ; `None` si le système ne
    /// le dit pas (fiche 744).
    pub fn porte_quelque_chose(&self) -> Option<bool> {
        match self {
            Acces::Systeme => crate::plateforme::presse_papiers::porte_quelque_chose(),
            Acces::ASoi => Some(A_SOI.with(|c| {
                let c = c.borrow();
                c.texte.is_some() || c.lot.is_some() || c.image.is_some()
            })),
        }
    }

    /// Le texte qu'il porte ; aucun : `Ok(None)` ; un échec, sa cause (🐞 151).
    pub fn texte(&mut self) -> Lu<String> {
        match self {
            Acces::Systeme => crate::plateforme::presse_papiers::lire_le_texte(),
            Acces::ASoi => panne("texte").map(|()| A_SOI.with(|c| c.borrow().texte.clone())),
        }
    }

    /// L'image qu'il porte ; aucune : `Ok(None)` ; un échec, sa cause.
    pub fn image(&mut self) -> Lu<Image> {
        match self {
            Acces::Systeme => crate::plateforme::presse_papiers::lire_l_image(),
            Acces::ASoi => {
                panne("image")?;
                let Some(png) = A_SOI.with(|c| c.borrow().image.clone()) else {
                    return Ok(None);
                };
                crate::plateforme::image_collee::lire(png).map(Some)
            }
        }
    }

    /// Y écrit ce texte.
    pub fn ecrire(&mut self, texte: String) -> Result<(), String> {
        match self {
            Acces::Systeme => crate::plateforme::presse_papiers::ecrire_le_texte(texte),
            Acces::ASoi => {
                panne("écriture")?;
                A_SOI.with(|c| {
                    *c.borrow_mut() = Contenu {
                        texte: Some(texte),
                        ..Contenu::default()
                    }
                });
                Ok(())
            }
        }
    }

    /// **Y confie la sélection**, sous toutes ses formes (COPIER-1, fiche 59) : celui du système
    /// les porte toutes ; celui d'une épreuve garde le lot, le texte et l'image seule — ce qu'un
    /// collage relit.
    pub fn ecrire_la_selection(
        &mut self,
        formes: crate::plateforme::selection::Formes,
    ) -> Result<Prise, String> {
        match self {
            Acces::Systeme => crate::plateforme::presse_papiers::ecrire_la_selection(formes),
            Acces::ASoi => {
                // Chaque forme remplacée, la panne d'une épreuve gardée : écrire ne répare pas
                // le système.
                A_SOI.with(|c| {
                    let mut c = c.borrow_mut();
                    c.texte = formes.texte;
                    c.lot = Some(formes.lot);
                    c.image = formes.image.map(|i| i.png);
                });
                Ok(Prise::Entiere)
            }
        }
    }

    /// **Les fichiers qu'il porte**, copiés dans un gestionnaire de fichiers (fiche 100) : un
    /// `Ctrl+V` les pose comme s'ils étaient déposés. Celui d'une épreuve n'en porte jamais.
    pub fn fichiers(
        &mut self,
    ) -> Result<Vec<crate::plateforme::disque_d_ici::CheminDAutrui>, String> {
        match self {
            Acces::Systeme => crate::plateforme::presse_papiers::lire_les_fichiers(),
            Acces::ASoi => panne("fichiers").map(|()| Vec::new()),
        }
    }

    /// Le lot de nœuds qu'il porte, s'il en porte un — à lire sur le fil du collage.
    pub fn lot(&mut self) -> Lu<crate::plateforme::presse_papiers::LotALire> {
        match self {
            Acces::Systeme => crate::plateforme::presse_papiers::lire_un_lot(),
            Acces::ASoi => panne("lot").map(|()| {
                A_SOI
                    .with(|c| c.borrow().lot.clone())
                    .map(crate::plateforme::presse_papiers::lot_deja_la)
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **Une épreuve n'a jamais le presse-papiers du système** : ce qu'elle écrit reste à son
    /// fil, et un autre fil ne le lit pas.
    #[test]
    fn test_chaque_fil_d_epreuve_a_son_presse_papiers() {
        assert!(
            matches!(ouvrir(), Ok(Acces::ASoi)),
            "jamais celui du système"
        );
        ouvrir()
            .and_then(|mut a| a.ecrire("à moi".into()))
            .expect("écrit");
        assert_eq!(
            ouvrir().and_then(|mut a| a.texte()),
            Ok(Some("à moi".to_string()))
        );
        let ailleurs = std::thread::spawn(|| ouvrir().and_then(|mut a| a.texte()))
            .join()
            .expect("fil");
        assert_eq!(
            ailleurs,
            Ok(None),
            "un autre fil ne le lit pas : il est vide"
        );
    }
}
