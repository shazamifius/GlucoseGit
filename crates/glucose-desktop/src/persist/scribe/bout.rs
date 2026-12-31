//! **Écrire au bout du fichier** — le seul endroit où le scribe y ajoute des octets.
//!
//! **Tout ou rien** (🐞 278) : une écriture refusée au milieu ne laisse ni ses premiers octets, ni une chaîne avancée d'un pas
//! que le fichier n'a pas. La suivante s'écrit à sa place exacte, comme si celle-ci n'avait pas eu lieu.

#[cfg(test)]
use super::chute::{tomber_a, Lieu};
use super::refus::Refus;
use super::Plume;
use crate::persist::objets::{Objets, Source};
use glucose_core::hash::sha256;
use glucose_core::persist::histoire::{self, nature, ouvrir::Tranche, Chaine, Geste};
use std::io::{Seek, SeekFrom, Write};
#[cfg(test)]
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

/// La place d'un disque qu'on a débranché : il prend encore les octets en mémoire, et refuse de les pousser.
#[cfg(test)]
pub(super) const COUPE: usize = usize::MAX;
/// De la place, mais une poussée que ce disque ne connaît pas : un partage réseau, vu d'un Mac (🐞 288).
#[cfg(test)]
pub(super) const INCONNUE: usize = usize::MAX - 1;

#[cfg(test)]
thread_local! {
    /// **Les épreuves seules** : la place qui reste sur le disque, pour ce fil. `None` : bien assez.
    pub(super) static PLACE: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
    /// Combien d'octets une poussée accepte : un dossier réseau plein prend tout en mémoire, et refuse ici.
    pub(super) static POUSSEE: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
}

/// **Où en est le fichier** : tout ce qu'une écriture avance, et de quoi y revenir.
#[derive(Clone, Copy)]
pub(super) struct Point {
    pub fin: u64,
    pub chaine: Chaine,
    pub dernier_geste: Chaine,
    pub a_relever: bool,
    pub schema_dit: u16,
    pub poids: super::poids::Compte,
}

/// **Les épreuves seules** : combien d'écritures ce fichier a tentées.
#[cfg(test)]
static ESSAIS: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

#[cfg(test)]
pub fn essais_au_bout(chemin: &Path) -> usize {
    ESSAIS
        .lock()
        .unwrap()
        .iter()
        .filter(|c| *c == chemin)
        .count()
}

impl Plume {
    pub(super) fn point(&self) -> Point {
        Point {
            fin: self.fin,
            chaine: self.chaine,
            dernier_geste: self.dernier_geste,
            a_relever: self.a_relever,
            schema_dit: self.schema_dit,
            poids: self.poids.compte(),
        }
    }

    pub(super) fn revenir_a(&mut self, p: Point) {
        (self.fin, self.chaine) = (p.fin, p.chaine);
        self.dernier_geste = p.dernier_geste;
        (self.a_relever, self.schema_dit) = (p.a_relever, p.schema_dit);
        self.poids.reprendre(p.poids);
        // Sans cela, ce que le disque a refusé resterait à pousser, et derrière la fin.
        let _ = self.fichier.set_len(p.fin);
    }

    pub(super) fn geste(&mut self, g: &Geste) -> Result<(), String> {
        self.entree(nature::GESTE, &histoire::contenu_geste(g))
    }

    pub(super) fn entree(&mut self, nature: u8, contenu: &[u8]) -> Result<(), String> {
        #[cfg(test)]
        tomber_a(Lieu::Avant);
        self.dire_le_schema(histoire::schema_de_l_entree(nature, contenu))?;
        let mut chaine = self.chaine;
        let e = chaine.encadrer(nature, contenu);
        self.ajouter(&[&e])?;
        #[cfg(test)]
        tomber_a(Lieu::Apres);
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
    pub(super) fn sceller(&mut self, cle: &str, octets: &[u8]) -> Result<(), Refus> {
        // Zéro octet n'est jamais une image : sceller le vide, c'est perdre l'image sans le
        // dire (COLLER-2). L'erreur se dit, et l'image reste à sceller.
        if octets.is_empty() {
            return Err(Refus::Lui(format!(
                "image non incorporée, {cle} : aucun octet"
            )));
        }
        let empreinte = sha256(octets);
        if !self.objets.contains_key(&empreinte) {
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
            self.attente.neufs.push(empreinte);
        }
        #[cfg(test)]
        tomber_a(Lieu::Lien);
        let mut chaine = self.chaine;
        let lien = chaine.encadrer(nature::LIEN, &histoire::contenu_lien(cle, &empreinte));
        self.ajouter(&[&lien]).map_err(Refus::Disque)?;
        self.chaine = chaine;
        self.attente.a_pousser.push((cle.to_string(), empreinte));
        Ok(())
    }

    /// Ajoute ces morceaux à la suite du fichier, tous ou aucun.
    fn ajouter(&mut self, morceaux: &[&[u8]]) -> Result<(), String> {
        #[cfg(test)]
        let place = PLACE.get();
        #[cfg(test)]
        ESSAIS.lock().unwrap().push(self.chemin.clone());
        let ecrit = self.ecrire_au_bout(morceaux);
        match ecrit {
            Ok(longueur) => self.fin += longueur,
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

    /// Pousse le fichier sur le disque. Ratée, elle a pu perdre ce qu'elle portait, et le système ne le redira pas : qui
    /// l'appelle revient en arrière ([`super::refus`]).
    pub(super) fn pousser(&mut self) -> Result<(), String> {
        // Ce qu'on tient alors est une copie : la pousser ne dirait rien du document.
        if let Some(r) = &self.attente.remplace {
            return Err(r.raison.clone());
        }
        #[cfg(test)]
        let trop = POUSSEE
            .get()
            .is_some_and(|n| self.fin - self.attente.sur.fin > n);
        #[cfg(not(test))]
        let trop = false;
        let fait = pousser_ce_fichier(&self.fichier, trop)
            .map_err(|e| format!("{} : {e}", self.chemin.display()));
        self.poussee_ratee = fait.is_err();
        self.attente.poussee = fait.as_ref().err().cloned();
        if fait.is_ok() {
            self.tout_est_pousse();
        }
        fait
    }

    /// Le fichier, jusqu'ici, est sur le disque.
    pub(super) fn tout_est_pousse(&mut self) {
        self.poids.pousse();
        self.attente.pousse(self.point());
    }

    /// **Jusqu'où relire le fichier**, une fois tout poussé : au-delà, une photo s'écrira peut-être pendant qu'on le lit. Plus
    /// long que ce qu'on y a mis, un autre programme l'a récrit : il se relit entier.
    pub(super) fn dire_jusqu_ou_lire(&self) {
        let d_un_autre = std::fs::metadata(&self.chemin).is_ok_and(|m| m.len() > self.fin);
        let la = if d_un_autre { u64::MAX } else { self.fin };
        self.a_lire.store(la, Ordering::Release);
    }

    /// **Une image se lit dans le document une fois poussée**, jamais avant : ratée, sa tranche n'existerait plus, et sa
    /// source d'avant serait oubliée. Alors seulement ce qu'elle avait à l'abri s'en va.
    pub(super) fn montrer_les_scellees(&mut self, objets: &Objets) {
        while let Some((cle, empreinte)) = self.attente.scellees.pop_front() {
            if let Some(t) = self.objets.get(&empreinte) {
                let source = Source::Tranche {
                    empreinte,
                    offset: t.offset,
                    longueur: t.longueur,
                };
                objets.poser(&cle, source);
            }
            self.abri.oublier_l_image(&cle);
        }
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
            #[cfg(test)]
            tomber_a(Lieu::Milieu);
            longueur += m.len() as u64;
        }
        Ok(longueur)
    }
}

fn pousser_ce_fichier(fichier: &std::fs::File, trop: bool) -> std::io::Result<()> {
    if trop {
        return Err(std::io::ErrorKind::StorageFull.into());
    }
    #[cfg(test)]
    if PLACE.get() == Some(COUPE) {
        return Err(std::io::ErrorKind::BrokenPipe.into());
    }
    crate::persist::pousser::son_contenu(fichier)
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
