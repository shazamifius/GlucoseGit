//! **Ce qui attend un disque qui refuse se met à l'abri sur un autre** (🐞 278, fiche 530 § 8) : en mémoire seulement, il
//! se perdait avec Glucose, tué ou relancé. Le dossier de Glucose est souvent ailleurs que la clé ou le dossier réseau qui
//! refuse ; s'il est sur le même disque, il refuse aussi, et l'écran continue de dire « en mémoire ».
//!
//! À côté de la frappe en cours du document : **un fichier pour ses textes**, récrit d'un bloc quand leur file change, sous
//! une seule somme ; et **un par image**, écrit une fois. À l'abri, une image se relit de là : son fichier d'origine peut
//! s'effacer, et la mémoire est rendue. Chacun part quand le document a ce qu'il garde. À la réouverture,
//! [`crate::persist::ecriture::attente`] les rend.

use super::octets::{lire_les_octets, Octets};
use super::{Ordre, Plume};
use crate::persist::objets::lire_une_tranche;
use glucose_core::hash::sha256;
use glucose_core::persist::histoire::{self, nature, Chaine};
use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const TEXTES: [u8; 8] = *b"ATTENTE1";
const IMAGE: [u8; 8] = *b"ATTENTEI";
/// La frappe n'est pas une entrée de l'histoire ; aucune nature ne porte ce nombre.
const FRAPPE: u8 = 0x7f;

/// Ce que l'abri tient déjà.
#[derive(Default)]
pub(super) struct Abri {
    textes: bool,
    photos: HashMap<String, PathBuf>,
    /// Celles qui ont eu leur chance : trop grosses pour ici aussi, elles la retrouvent avec le document.
    essayees: HashSet<String>,
}

impl Abri {
    /// Le document a cette image, poussée sur son disque.
    pub(super) fn oublier_l_image(&mut self, cle: &str) {
        self.essayees.remove(cle);
        if let Some(fichier) = self.photos.remove(cle) {
            let _ = std::fs::remove_file(fichier);
        }
    }

    pub(super) fn oublier_les_images(&mut self) {
        for (_, fichier) in self.photos.drain() {
            let _ = std::fs::remove_file(fichier);
        }
    }
}

/// Le fichier des textes de ce document, à côté de celui de sa frappe.
pub fn chemin_des_textes(frappe: &Path) -> PathBuf {
    frappe.with_extension("attente")
}

/// Et celui d'une image.
pub fn chemin_d_une_image(frappe: &Path, cle: &str) -> PathBuf {
    let e = sha256(cle.as_bytes());
    let nom: String = e[..8].iter().map(|o| format!("{o:02x}")).collect();
    frappe.with_extension(format!("{nom}.image"))
}

impl Plume {
    /// **Garde à l'abri ce qui attend** ; rend si tout y est. `lourd` : c'est l'heure de réessayer les images qu'il a refusées.
    pub(super) fn s_abriter(&mut self, lourd: bool) -> bool {
        if std::mem::take(&mut self.attente.changee) {
            self.attente.changee = self.abriter_les_textes().is_err();
        }
        let images = self.abriter_les_images(lourd);
        !self.attente.changee && images && self.attente.saisie_due.is_none()
    }

    fn abriter_les_textes(&mut self) -> std::io::Result<()> {
        let chemin = chemin_des_textes(&self.fichier_de_saisie);
        if self.attente.textes.is_empty() {
            if std::mem::take(&mut self.abri.textes) {
                let _ = std::fs::remove_file(chemin);
            }
            return Ok(());
        }
        let document = self.chemin.to_string_lossy();
        let mut corps = (document.len() as u32).to_le_bytes().to_vec();
        corps.extend(document.as_bytes());
        corps.extend(self.dernier_geste.0);
        for ordre in &self.attente.textes {
            enregistrer(ordre, &mut corps);
        }
        let mut octets = TEXTES.to_vec();
        octets.extend(&sha256(&corps)[..8]);
        octets.extend(corps);
        std::fs::create_dir_all(&self.saisies)?;
        crate::persist::atomic::ecrire_d_un_bloc(&chemin, &octets)?;
        self.abri.textes = true;
        // « À l'abri » se dit de ce qui se relit.
        match std::fs::read(&chemin)? == octets {
            true => Ok(()),
            false => Err(std::io::ErrorKind::InvalidData.into()),
        }
    }

    fn abriter_les_images(&mut self, lourd: bool) -> bool {
        let mut toutes = true;
        for image in &mut self.attente.photos {
            if self.abri.photos.contains_key(&image.cle) {
                continue;
            }
            let premiere_fois = self.abri.essayees.insert(image.cle.clone());
            let chemin = chemin_d_une_image(&self.fichier_de_saisie, &image.cle);
            let garde = (premiere_fois || lourd)
                .then(|| ecrire_une_image(&chemin, &image.cle, &image.octets))
                .flatten();
            match garde {
                Some(octets) => {
                    image.octets = octets;
                    self.abri.photos.insert(image.cle.clone(), chemin);
                }
                None => toutes = false,
            }
        }
        toutes
    }

    /// **Le document a changé de nom** : ce qu'il a à l'abri le suit. Le nom se tire de celui de sa frappe ; `avant`, l'ancien.
    pub(super) fn suivre_a_l_abri(&mut self, avant: &Path) {
        if *avant == self.fichier_de_saisie {
            return;
        }
        if std::mem::take(&mut self.abri.textes) {
            let _ = std::fs::remove_file(chemin_des_textes(avant));
        }
        self.attente.changee = true;
        for image in &mut self.attente.photos {
            let Some(ici) = self.abri.photos.get_mut(&image.cle) else {
                continue;
            };
            let la_bas = chemin_d_une_image(&self.fichier_de_saisie, &image.cle);
            let _ = std::fs::remove_file(&la_bas); // Celle d'un autre document, que son fichier vient de remplacer.
            if crate::persist::atomic::renommer_sans_ecraser(ici, &la_bas).is_err() {
                continue;
            }
            ici.clone_from(&la_bas);
            if let Octets::Tranche { fichier, .. } = &mut image.octets {
                *fichier = la_bas;
            }
        }
    }

    /// Une image qu'on nous confie est peut-être déjà à l'abri, d'un lancement d'avant : elle en partira une fois écrite.
    pub(super) fn retrouver_a_l_abri(&mut self, cle: &str, octets: &Octets) {
        let ici = chemin_d_une_image(&self.fichier_de_saisie, cle);
        if matches!(octets, Octets::Tranche { fichier, .. } if *fichier == ici) {
            self.abri.photos.insert(cle.to_string(), ici);
        }
    }
}

/// Rend d'où la relire désormais. Rien ne change si elle ne se lit pas, ou si ce disque refuse aussi.
fn ecrire_une_image(chemin: &Path, cle: &str, octets: &Octets) -> Option<Octets> {
    let octets = lire_les_octets(cle, octets).ok()?;
    let empreinte = sha256(&octets);
    let mut entete = IMAGE.to_vec();
    entete.extend(empreinte);
    entete.extend((cle.len() as u32).to_le_bytes());
    entete.extend(cle.as_bytes());
    std::fs::create_dir_all(chemin.parent()?).ok()?;
    crate::persist::atomic::ecrire_en_flux(chemin, |w| {
        w.write_all(&entete)?;
        w.write_all(&octets)
    })
    .ok()?;
    let (offset, longueur) = (entete.len() as u64, octets.len() as u64);
    // Son fichier d'origine peut s'effacer : celui-ci se relit avant de le remplacer.
    lire_une_tranche(chemin, &empreinte, offset, longueur)?;
    Some(Octets::Tranche {
        fichier: chemin.to_path_buf(),
        empreinte,
        offset,
        longueur,
    })
}

/// **Les images que ce document a à l'abri** : leur clé, et d'où les relire. Leurs octets ne sont pas lus.
pub fn images_a_l_abri(frappe: &Path) -> Vec<(String, Octets)> {
    let (Some(dossier), Some(nom)) = (frappe.parent(), frappe.file_stem()) else {
        return Vec::new();
    };
    let debut = format!("{}.", nom.to_string_lossy());
    let fichiers = std::fs::read_dir(dossier).into_iter().flatten().flatten();
    fichiers
        .map(|f| f.path())
        .filter(|f| {
            let nom = f.file_name().unwrap_or_default().to_string_lossy();
            nom.starts_with(&debut) && nom.ends_with(".image")
        })
        .filter_map(|f| lire_l_entete_d_une_image(f).ok())
        .collect()
}

fn lire_l_entete_d_une_image(fichier: PathBuf) -> std::io::Result<(String, Octets)> {
    let faux = || std::io::Error::from(std::io::ErrorKind::InvalidData);
    let mut f = std::fs::File::open(&fichier)?;
    let taille = f.metadata()?.len();
    let (mut signature, mut empreinte, mut l) = ([0; 8], [0; 32], [0; 4]);
    f.read_exact(&mut signature)?;
    f.read_exact(&mut empreinte)?;
    f.read_exact(&mut l)?;
    let offset = 44 + u64::from(u32::from_le_bytes(l));
    let longueur = taille.checked_sub(offset).ok_or_else(faux)?;
    if signature != IMAGE {
        return Err(faux());
    }
    let mut cle = String::new();
    f.take(offset - 44).read_to_string(&mut cle)?;
    let octets = Octets::Tranche {
        fichier,
        empreinte,
        offset,
        longueur,
    };
    Ok((cle, octets))
}

fn enregistrer(ordre: &Ordre, w: &mut Vec<u8>) {
    let (n, contenu) = match ordre {
        Ordre::Entree { nature, contenu } => (*nature, contenu.clone()),
        Ordre::Geste(g) => (nature::GESTE, histoire::contenu_geste(g)),
        // Le point ne sert à rien ici : elle s'accrochera où elle tombera.
        Ordre::Saisie(s) => {
            let ecrite = (s.as_ref()).map(|s| histoire::saisie::ecrire(Chaine([0; 8]), s));
            (FRAPPE, ecrite.unwrap_or_default())
        }
        _ => return,
    };
    w.push(n);
    w.extend((contenu.len() as u64).to_le_bytes());
    w.extend(contenu);
}

/// Les textes d'un document, gardés à l'abri.
pub struct Textes {
    /// Le dernier geste que le document avait alors.
    pub point: Chaine,
    pub ordres: Vec<Ordre>,
}

/// **Relit les textes à l'abri.** `None` : ce n'en est pas, ou un octet y a changé.
pub fn lire_les_textes(octets: &[u8]) -> Option<Textes> {
    let reste = octets.strip_prefix(&TEXTES)?;
    let (somme, corps) = reste.split_first_chunk::<8>()?;
    if sha256(corps)[..8] != somme[..] {
        return None;
    }
    let (l, reste) = corps.split_first_chunk::<4>()?;
    let (_document, reste) = reste.split_at_checked(u32::from_le_bytes(*l) as usize)?;
    let (point, mut reste) = reste.split_first_chunk::<8>()?;
    let mut ordres = Vec::new();
    while let Some((&nature, suite)) = reste.split_first() {
        let (l, suite) = suite.split_first_chunk::<8>()?;
        let (contenu, suite) =
            suite.split_at_checked(usize::try_from(u64::from_le_bytes(*l)).ok()?)?;
        ordres.push(match nature {
            FRAPPE => Ordre::Saisie(histoire::saisie::lire(contenu).map(|(_, s)| s)),
            nature => Ordre::Entree {
                nature,
                contenu: contenu.to_vec(),
            },
        });
        reste = suite;
    }
    Some(Textes {
        point: Chaine(*point),
        ordres,
    })
}
