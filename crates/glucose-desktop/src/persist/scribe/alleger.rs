//! **Alléger le fichier** (fiche 331) : le scribe récrit le document à côté de lui, compare,
//! range l'original, puis prend le fichier neuf à sa place — sur son propre fil.
//!
//! # Pourquoi le scribe
//!
//! Il tient le fichier (son verrou) et il est seul à y écrire : pendant qu'il récrit, les
//! gestes tapés attendent dans sa file, puis s'écrivent à la suite du fichier **neuf**. Rien ne
//! s'écrit dans l'ancien après qu'il a été lu, rien ne se perd entre les deux. L'écran ne se fige
//! pas : le fil qui dessine ne fait que confier.
//!
//! # L'ordre, et ce qu'une coupure laisse
//!
//! 1. Tout ce qui a été confié est poussé sur le disque.
//! 2. Le fichier neuf s'écrit à côté (un voisin caché), et se pousse sur le disque.
//! 3. Il est relu **en entier** et comparé à l'original (`histoire::comparer`) : une différence,
//!    et il s'efface — l'original n'a pas été touché. Pas plus léger que l'original (déjà
//!    allégé) : il s'efface aussi, et rien n'est rangé.
//! 4. L'original est copié entier dans `recuperation/`, poussé sur le disque.
//! 5. Les images se lisent dans cette copie, octet pour octet la même, le temps du remplacement.
//! 6. Le voisin prend la place de l'original (un renommage), le scribe le reprend sous son
//!    verrou, relit sa fin, sa chaîne, ses images, et le poids de ses instantanés.
//! 7. Les images reviennent au document, à leur nouvelle place.
//!
//! Une coupure avant 6 laisse l'original à sa place, intact (et un voisin caché, effacé ou
//! laissé). Après, le neuf, déjà prouvé. Jamais un fichier à moitié.
//!
//! # Le verrou, un instant lâché
//!
//! Sous Windows, on ne renomme pas par-dessus un fichier qu'on tient sans partage : l'ancien est
//! lâché avant le renommage, puis le neuf repris. Entre les deux, une autre fenêtre pourrait le
//! prendre ; le scribe le dit alors comme à l'ouverture (« tenu ailleurs »), et n'écrit plus.

use super::{poids, verrou, Objets, Plume, Synchronise};
use glucose_core::persist::histoire::{self, Recrit};
use std::fs::{File, OpenOptions};
use std::io::{BufReader, BufWriter, Write};
use std::path::PathBuf;

/// Ce qu'un allègement a fait.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Allege {
    pub recrit: Recrit,
    /// Où l'original est gardé, entier — rien, s'il était déjà aussi léger que sa récriture :
    /// il n'a pas été remplacé.
    pub copie: Option<PathBuf>,
}

impl Plume {
    /// Récrit, compare, range, remplace, reprend. Une erreur avant le remplacement laisse tout
    /// tel quel.
    pub(super) fn alleger(&mut self, objets: &Objets) -> Result<Allege, String> {
        self.exiger_son_nom()?;
        self.synchroniser()?;
        self.montrer_les_scellees(objets);
        let chemin = self.chemin.clone();
        let dire = |e: std::io::Error| format!("{} : {e}", chemin.display());
        let voisin = super::super::atomic::temp_sibling(&chemin);
        let recrit = match self.recrire_a_cote(&voisin) {
            Ok(r) => r,
            Err(e) => {
                let _ = std::fs::remove_file(&voisin);
                return Err(e);
            }
        };
        // Déjà aussi léger (allégé hier, ou rien à replacer) : le remplacer ne gagnerait rien
        // et en rangerait une copie entière de plus.
        if recrit.apres >= recrit.avant {
            let _ = std::fs::remove_file(&voisin);
            return Ok(Allege {
                recrit,
                copie: None,
            });
        }
        let copie = super::super::recuperation::ranger_une_copie(
            &mut self.fichier,
            &self.chemin,
            &self.saisies,
            super::super::copies::Raison::Allegement,
        )
        .map_err(|e| {
            let _ = std::fs::remove_file(&voisin);
            format!("l'original n'a pas pu être gardé ({e}) : rien n'est changé")
        })?;
        objets.porter(Some(copie.clone()));
        // Lâché, pour que le renommage passe partout ; le voisin, lui, se partage.
        self.fichier = File::open(&voisin).map_err(dire)?;
        if let Err(e) = super::super::atomic::remplacer_par_le_voisin(&voisin, &self.chemin) {
            // Le voisin encore là : le renommage n'a pas eu lieu, l'original reste. Sinon, seule
            // la poussée de l'entrée du dossier a échoué : le neuf, prouvé, est à sa place.
            if voisin.exists() {
                let _ = std::fs::remove_file(&voisin);
                self.reprendre(objets)?;
                return Err(dire(e));
            }
        }
        self.reprendre(objets)?;
        Ok(Allege {
            recrit,
            copie: Some(copie),
        })
    }

    /// Le fichier neuf, écrit à côté, poussé sur le disque, puis comparé à l'original.
    fn recrire_a_cote(&mut self, voisin: &std::path::Path) -> Result<Recrit, String> {
        let dire = |e: std::io::Error| format!("{} : {e}", voisin.display());
        let mut lu = BufReader::new(File::open(&self.chemin).map_err(|e| e.to_string())?);
        let mut ecrit = BufWriter::new(
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(voisin)
                .map_err(dire)?,
        );
        let recrit = histoire::recrire(&mut lu, &mut ecrit).map_err(|e| e.to_string())?;
        ecrit.flush().map_err(dire)?;
        let ecrit = ecrit.into_inner().map_err(|e| dire(e.into_error()))?;
        #[cfg(test)]
        dechirer_pour_l_epreuve(&self.chemin, &ecrit, recrit.apres);
        crate::persist::pousser::tout(&ecrit).map_err(dire)?;
        histoire::comparer(
            &mut BufReader::new(File::open(&self.chemin).map_err(|e| e.to_string())?),
            &mut BufReader::new(File::open(voisin).map_err(dire)?),
        )
        .map_err(|e| e.to_string())?;
        Ok(recrit)
    }

    /// **Le fichier à sa place, repris** : sous le verrou, relu pour sa fin, sa chaîne, le point
    /// d'une saisie, ses images et le poids depuis son dernier instantané.
    fn reprendre(&mut self, objets: &Objets) -> Result<(), String> {
        self.fichier = verrou::ouvrir_seul(&mut OpenOptions::new(), &self.chemin)?;
        let o = histoire::ouvrir(&mut BufReader::new(&self.fichier)).map_err(|e| e.to_string())?;
        let ancien = std::mem::replace(&mut self.dernier_geste, o.dernier_geste);
        self.fin = o.fin;
        self.chaine = o.chaine;
        self.schema_dit = o.schema_de_l_entete;
        self.a_relever =
            o.version_du_conteneur < glucose_core::persist::container::CONTAINER_VERSION;
        let (depuis, taille) = (o.octets_depuis_l_instantane, o.taille_de_l_instantane);
        self.poids.reprendre(poids::Compte::de(depuis, taille));
        self.attente.sur = self.point();
        objets.replacer(self.chemin.clone(), &o.objets);
        self.objets = o.objets;
        // Confié dans ce même tour, il attend encore d'être gardé (🐞 328).
        if let Some(Some((point, _))) = &mut self.attente.saisie_due {
            if *point == ancien {
                *point = self.dernier_geste;
            }
        }
        // Le texte en cours de frappe s'accrochait au dernier geste de l'ancien fichier : il
        // s'accroche au même, dans le neuf.
        match self.saisie.take() {
            Some((point, s)) if point == ancien => {
                let jeton: Synchronise = self.synchroniser()?;
                self.garder(Some((self.dernier_geste, s)), &jeton)
            }
            autre => {
                self.saisie = autre;
                Ok(())
            }
        }
    }
}

/// **Les épreuves seules** : un document dont le nom le demande voit son fichier récrit déchiré
/// avant d'être comparé — de quoi prouver que rien ne le remplace sans la comparaison.
#[cfg(test)]
fn dechirer_pour_l_epreuve(chemin: &std::path::Path, ecrit: &File, taille: u64) {
    if chemin.to_string_lossy().contains("a-dechirer") {
        ecrit.set_len(taille - 3).expect("déchiré");
    }
}
