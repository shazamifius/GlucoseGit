//! **Les IA d'un canevas partagé**, telles que son registre les dit à cet appareil : ce que montrent la fenêtre, les marques des
//! membranes, et la question qui compare ce que deux IA atteignent.

use crate::salle::lien::registre::Tenu;
use glucose_core::salle::registre::{Empreinte, Etat, Reglage};
use glucose_core::store::journal::signer_d_internet;

/// **Une IA du canevas.** Repris, un accès n'y est plus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ia {
    pub cle: Empreinte,
    /// Ceux qui valent, chacun sous son nom ; aucun, si rien ne se lit ici de ce qui la concerne.
    pub reglages: Vec<(Empreinte, Reglage)>,
}

impl Ia {
    fn premier(&self) -> Option<&Reglage> {
        self.reglages.first().map(|(_, r)| r)
    }

    pub fn client_id(&self) -> Option<&String> {
        self.premier().map(|r| &r.client_id)
    }

    /// « Nova (meta.ai) ».
    pub fn signature(&self) -> String {
        self.premier()
            .map_or_else(|| "une IA".into(), |r| signer_d_internet(&r.nom, &r.hote))
    }

    pub fn hote(&self) -> &str {
        self.premier().map_or("", |r| &r.hote)
    }

    /// Deux administrateurs l'ont réglée sans se voir.
    pub fn croisee(&self) -> bool {
        self.reglages.len() > 1
    }

    /// Les noms des réglages qu'on a sous les yeux : ceux qu'un neuf remplace.
    pub fn vus(&self) -> Vec<Empreinte> {
        self.reglages.iter().map(|(nom, _)| *nom).collect()
    }
}

/// Les IA de ce registre, la plus ancienne d'abord.
pub(in crate::app::porte_publique) fn lire(tenu: &Tenu) -> Vec<Ia> {
    let registre = tenu.registre();
    let ia = |cle: Empreinte| {
        let reglages = match registre.etat(&cle) {
            Etat::Vaut(r) => r.into_iter().map(|(nom, r)| (nom, r.clone())).collect(),
            Etat::Illisible => Vec::new(),
            Etat::Reprise | Etat::Inconnue => return None,
        };
        Some(Ia { cle, reglages })
    };
    let mut ias: Vec<Ia> = registre.cles().into_iter().filter_map(ia).collect();
    ias.sort_by_key(|ia| ia.premier().map_or(u64::MAX, |r| r.depuis));
    ias
}
