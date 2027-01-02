//! Les morceaux que la salle numérote : les compter, les garder, les lire (tiré de `lien.rs`).

use super::mots::depuis;
use super::{Fil, Nouvelle};
use crate::memoire::Memoire;
use crate::plateforme::websocket::Canal;
use glucose_core::error::CoreError;
use glucose_core::salle::lettre::{Corps, Lettre};

impl Fil {
    /// **Un morceau numéroté** : dans l'ordre, sans trou, gardé dans la copie.
    pub(super) fn un_morceau(
        &mut self,
        n: u64,
        l: &str,
        o: &str,
        canal: &mut dyn Canal,
        vive: bool,
    ) -> Result<(), String> {
        if n <= self.dernier {
            return Ok(()); // Une répétition.
        }
        if n > self.dernier + 1 {
            // Un trou : redemander depuis le dernier vu ; ce qui suit reviendra dans l'ordre.
            if self.redemande == Some(self.dernier) {
                return Ok(());
            }
            self.redemande = Some(self.dernier);
            return canal.envoyer(&depuis(self.dernier));
        }
        self.dernier = n;
        self.garder_le_morceau(n, l, o);
        self.lire_le_morceau(n, l, o, vive);
        Ok(())
    }

    /// **Le morceau suivant, de la salle ou de la copie** : une lettre entière part à la boucle, lue ; une qui ne se lit pas dit son
    /// numéro d'abord.
    pub(super) fn lire_le_morceau(&mut self, n: u64, l: &str, o: &str, vive: bool) {
        self.noter_le_morceau(l, o);
        let lu = self.reassemblage.recevoir(&self.cle, &self.salle, l, o);
        self.une_entiere |= !matches!(lu, Ok(None));
        match lu {
            Err(e) => {
                self.dire(Nouvelle::Trou(n));
                self.dire(Nouvelle::Illisible(e));
            }
            Ok(None) => {}
            Ok(Some((id, clair))) => {
                let id = self.nommer(id, n);
                let machine = self.attend_une_base;
                let place = machine.map_or(usize::MAX, |m| Memoire::place_d_un_document(m()));
                match Lettre::lire_dans(&clair, place) {
                    Ok(lettre) => {
                        if matches!(lettre.corps, Corps::Base(_)) {
                            self.attend_une_base = None;
                        }
                        self.dire(Nouvelle::Lettre {
                            n,
                            id,
                            lettre: Box::new(lettre),
                            vive,
                        });
                    }
                    Err(CoreError::PasLaPlace) => self.dire(Nouvelle::PasLaPlace),
                    Err(e) => {
                        self.dire(Nouvelle::Trou(n));
                        self.dire(lecture_ratee(&clair, e.to_string()));
                    }
                }
            }
        }
    }
}

/// **Pourquoi une lettre ne se lit pas** : l'autre appareil est plus neuf (son schéma dépasse le
/// nôtre : à lui mettre à jour, jamais à journaliser seul), ou la lettre est abîmée.
pub(super) fn lecture_ratee(clair: &[u8], erreur: String) -> Nouvelle {
    match Lettre::schema_de(clair) {
        Some(s) if s > glucose_core::persist::DOCUMENT_VERSION => Nouvelle::TropRecent(s),
        _ => Nouvelle::Illisible(erreur),
    }
}
