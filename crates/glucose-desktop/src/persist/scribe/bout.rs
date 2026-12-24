//! **Écrire au bout du fichier** — le seul endroit où le scribe y ajoute des octets.
//!
//! **Tout ou rien** (🐞 278) : une écriture refusée au milieu ne laisse ni ses premiers octets, ni une chaîne avancée d'un pas
//! que le fichier n'a pas. La suivante s'écrit à sa place exacte, comme si celle-ci n'avait pas eu lieu.

use super::refus::Refus;
use super::{Plume, Synchronise};
use crate::persist::objets::{Objets, Source};
use glucose_core::hash::sha256;
use glucose_core::persist::histoire::{self, nature, ouvrir::Tranche};
use std::io::{Seek, SeekFrom, Write};

/// La place d'un disque qu'on a débranché : il prend encore les octets en mémoire, et refuse de les pousser.
#[cfg(test)]
pub(super) const COUPE: usize = usize::MAX;

#[cfg(test)]
thread_local! {
    /// **Les épreuves seules** : la place qui reste sur le disque, pour ce fil. `None` : bien assez.
    pub(super) static PLACE: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

impl Plume {
    pub(super) fn entree(&mut self, nature: u8, contenu: &[u8]) -> Result<(), String> {
        self.dire_le_schema(histoire::schema_de_l_entree(nature, contenu))?;
        let mut chaine = self.chaine;
        let e = chaine.encadrer(nature, contenu);
        self.ajouter(&[&e])?;
        self.chaine = chaine;
        if nature == nature::GESTE {
            self.dernier_geste = self.chaine;
        }
        self.poids.compter(nature, contenu.len());
        Ok(())
    }

    /// **🐞 97 : avant une entrée qu'une version encore en usage ne saurait pas lire**, l'en-tête
    /// dit son schéma, et le dit sur le disque avant qu'elle s'y écrive : toute version d'avant
    /// refuse alors le fichier au lieu d'en rejouer une partie et d'écrire cet état ancien comme
    /// le présent. Un arrêt entre les deux laisse un en-tête qui en dit trop : un refus de plus,
    /// jamais une perte.
    fn dire_le_schema(&mut self, schema: Option<u16>) -> Result<(), String> {
        let au_moins = glucose_core::persist::SCHEMA_ECRIT_AU_MOINS;
        let Some(schema) = schema.filter(|&s| s > au_moins && s > self.schema_dit) else {
            return Ok(());
        };
        let dire = |e: std::io::Error| format!("{} : {e}", self.chemin.display());
        let octets = glucose_core::persist::container::entete_du_schema(schema);
        self.fichier.seek(SeekFrom::Start(8)).map_err(dire)?;
        self.fichier.write_all(&octets).map_err(dire)?;
        self.pousser()?;
        self.schema_dit = schema;
        self.a_relever = false;
        Ok(())
    }

    /// **Met ces octets dans le document, sous cette clé** : l'objet s'il n'y est pas déjà, puis son lien.
    pub(super) fn sceller(
        &mut self,
        cle: &str,
        octets: &[u8],
        objets: &Objets,
    ) -> Result<(), Refus> {
        // Zéro octet n'est jamais une image : sceller le vide, c'est perdre l'image sans le
        // dire (COLLER-2). L'erreur se dit, et l'image reste à sceller.
        if octets.is_empty() {
            return Err(Refus::Lui(format!(
                "image non incorporée, {cle} : aucun octet"
            )));
        }
        let empreinte = sha256(octets);
        let tranche = match self.objets.get(&empreinte) {
            Some(t) => *t,
            None => {
                let mut chaine = self.chaine;
                let entete = chaine
                    .entete_d_objet(&empreinte, octets.len() as u64)
                    .map_err(|e| Refus::Lui(e.to_string()))?;
                let debut = self.fin + entete.len() as u64;
                self.ajouter(&[&entete, octets]).map_err(Refus::Disque)?;
                self.chaine = chaine;
                let t = Tranche {
                    offset: debut,
                    longueur: octets.len() as u64,
                };
                self.objets.insert(empreinte, t);
                t
            }
        };
        let mut chaine = self.chaine;
        let lien = chaine.encadrer(nature::LIEN, &histoire::contenu_lien(cle, &empreinte));
        self.ajouter(&[&lien]).map_err(Refus::Disque)?;
        self.chaine = chaine;
        objets.poser(
            cle,
            Source::Tranche {
                empreinte,
                offset: tranche.offset,
                longueur: tranche.longueur,
            },
        );
        Ok(())
    }

    /// Ajoute ces morceaux à la suite du fichier, tous ou aucun.
    fn ajouter(&mut self, morceaux: &[&[u8]]) -> Result<(), String> {
        #[cfg(test)]
        let place = PLACE.get();
        let ecrit = self.ecrire_au_bout(morceaux);
        match ecrit {
            Ok(longueur) => {
                self.fin += longueur;
                for m in morceaux {
                    self.depuis.extend_from_slice(m);
                }
            }
            // Ce qui a pu s'écrire s'en va ; s'il reste, la prochaine entrée le recouvre, ou l'ouverture l'ignore : il ne
            // suit pas la chaîne.
            Err(_) => {
                let _ = self.fichier.set_len(self.fin);
                #[cfg(test)]
                PLACE.set(place);
            }
        }
        ecrit.map(drop)
    }

    /// Attend que le disque ait tout, et dit si **tout** ce qu'on a confié y est : ce qu'il a refusé n'y est pas (🐞 278).
    pub(super) fn synchroniser(&mut self) -> Result<Synchronise, String> {
        self.pousser()?;
        self.refus.clone().map_or(Ok(Synchronise(())), Err)
    }

    /// Pousse le fichier sur le disque. **Une poussée ratée a pu perdre ce qu'elle portait**, et le système ne le redira pas :
    /// la suivante répondrait « fait ». Ces octets s'écrivent donc de nouveau d'abord.
    fn pousser(&mut self) -> Result<(), String> {
        let dire = |e: std::io::Error| format!("{} : {e}", self.chemin.display());
        if self.a_repousser {
            let debut = self.fin - self.depuis.len() as u64;
            self.fichier.seek(SeekFrom::Start(debut)).map_err(dire)?;
            self.fichier.write_all(&self.depuis).map_err(dire)?;
        }
        let fait = pousser_ce_fichier(&self.fichier).map_err(dire);
        self.a_repousser = fait.is_err();
        if fait.is_ok() {
            self.depuis.clear();
        }
        fait
    }

    fn ecrire_au_bout(&mut self, morceaux: &[&[u8]]) -> Result<u64, String> {
        let dire = |e: std::io::Error| format!("{} : {e}", self.chemin.display());
        if self.a_relever {
            self.fichier.seek(SeekFrom::Start(8)).map_err(dire)?;
            self.fichier
                .write_all(&glucose_core::persist::container::CONTAINER_VERSION.to_le_bytes())
                .map_err(dire)?;
            self.a_relever = false;
        }
        self.fichier.seek(SeekFrom::Start(self.fin)).map_err(dire)?;
        let mut longueur = 0;
        for m in morceaux {
            #[cfg(test)]
            tenir_dans_la_place(&mut self.fichier, m).map_err(dire)?;
            self.fichier.write_all(m).map_err(dire)?;
            longueur += m.len() as u64;
        }
        Ok(longueur)
    }
}

fn pousser_ce_fichier(fichier: &std::fs::File) -> std::io::Result<()> {
    #[cfg(test)]
    if PLACE.get() == Some(COUPE) {
        return Err(std::io::ErrorKind::BrokenPipe.into());
    }
    fichier.sync_data()
}

/// **Un disque plein, en épreuve** : ce qui dépasse la place s'écrit jusqu'où il peut, puis se refuse, comme en vrai.
#[cfg(test)]
fn tenir_dans_la_place(fichier: &mut std::fs::File, m: &[u8]) -> std::io::Result<()> {
    let Some(place) = PLACE.get().filter(|p| *p != COUPE) else {
        return Ok(());
    };
    if place < m.len() {
        fichier.write_all(&m[..place])?;
        return Err(std::io::ErrorKind::StorageFull.into());
    }
    PLACE.set(Some(place - m.len()));
    Ok(())
}
