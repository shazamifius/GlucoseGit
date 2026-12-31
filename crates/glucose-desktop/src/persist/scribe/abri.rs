//! **Ce qui attend un disque qui refuse se met à l'abri sur un autre** (🐞 278, fiche 530 § 8) : en mémoire seulement, il
//! se perdait avec Glucose, tué ou relancé. Le dossier de Glucose est souvent ailleurs que la clé ou le dossier réseau qui
//! refuse ; s'il est sur le même disque, il refuse aussi, et l'écran continue de dire « en mémoire ».
//!
//! À côté de la frappe en cours du document : **un fichier pour ses textes**, récrit d'un bloc quand leur file change, sous
//! une seule somme ; et **un par image**, écrit une fois. À l'abri, une image se relit de là : son fichier d'origine peut
//! s'effacer, et la mémoire est rendue. Chacun part quand le document a ce qu'il garde. À la réouverture,
//! [`crate::persist::ecriture::attente`] les rend.

use super::chute::tenter;
use super::neuves::chemin_des_dues;
use super::octets::{lire_les_octets, poids, Octets};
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
/// Ni l'état ajusté à l'ouverture : relu comme un instantané ordinaire, un disque trop juste l'abandonnerait, et les gestes
/// qui partent de lui se rejoueraient d'un autre.
const AJUSTE: u8 = 0x7e;

/// Ce que l'abri tient déjà.
#[derive(Default)]
pub(super) struct Abri {
    textes: bool,
    photos: HashMap<String, PathBuf>,
    /// Celles qui ont eu leur chance : trop grosses pour ici aussi, elles la retrouvent avec le document.
    essayees: HashSet<String>,
    /// Celui de l'ancien nom : il s'efface une fois le neuf écrit.
    ancien: Option<PathBuf>,
    /// Écrire les textes a fait tomber le scribe (🐞 286).
    tombe: bool,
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
        // Une photo attend seule : le fichier des textes est là quand même, il dit de quel document elle est.
        let doit = !self.attente.textes.is_empty() || !self.attente.photos.is_empty();
        let change = std::mem::take(&mut self.attente.changee);
        let du = doit != self.abri.textes || self.abri.ancien.is_some();
        if change || du {
            let fait = tenter(|| self.abriter_les_textes(doit));
            self.abri.tombe = fait.is_err();
            self.attente.changee = matches!(fait, Ok(Err(_)));
        }
        let images = tenter(|| self.abriter_les_images(lourd)).unwrap_or(false);
        // Le nom pris, ce que le fichier a déjà n'est pas ici non plus.
        let a = &self.attente;
        !a.changee && !self.abri.tombe && images && a.saisie_due.is_none() && a.pris.is_none()
    }

    fn abriter_les_textes(&mut self, doit: bool) -> std::io::Result<()> {
        let chemin = chemin_des_textes(&self.fichier_de_saisie);
        if !doit {
            let la = std::mem::take(&mut self.abri.textes).then_some(chemin);
            for fichier in la.into_iter().chain(self.abri.ancien.take()) {
                let _ = std::fs::remove_file(fichier);
            }
            return Ok(());
        }
        let document = self.chemin.to_string_lossy();
        let mut corps = (document.len() as u32).to_le_bytes().to_vec();
        corps.extend(document.as_bytes());
        corps.extend(self.dernier_geste.0);
        #[cfg(test)]
        super::chute::tomber_a(super::chute::Lieu::Abri);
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
            true => {
                if let Some(ancien) = self.abri.ancien.take() {
                    let _ = std::fs::remove_file(ancien);
                }
                Ok(())
            }
            false => Err(std::io::ErrorKind::InvalidData.into()),
        }
    }

    fn abriter_les_images(&mut self, lourd: bool) -> bool {
        // Trop grosse pour ici aussi, elle répond pour les plus grosses.
        let (mut toutes, mut trop) = (true, u64::MAX);
        for image in &mut self.attente.photos {
            if self.abri.photos.contains_key(&image.cle) {
                continue;
            }
            let premiere_fois = self.abri.essayees.insert(image.cle.clone());
            let chemin = chemin_d_une_image(&self.fichier_de_saisie, &image.cle);
            let pese = poids(&image.octets);
            let garde = ((premiere_fois || lourd) && pese < trop)
                .then(|| ecrire_une_image(&chemin, &image.cle, &image.octets))
                .flatten();
            match garde {
                Some(octets) => {
                    image.octets = octets;
                    self.abri.photos.insert(image.cle.clone(), chemin);
                }
                None => {
                    toutes = false;
                    if premiere_fois || lourd {
                        trop = trop.min(pese.max(1));
                    }
                }
            }
        }
        toutes
    }

    /// **Le document a changé de nom** : ce qu'il a à l'abri le suit. Le nom se tire de celui de sa frappe ; `avant`, l'ancien.
    pub(super) fn suivre_a_l_abri(&mut self, avant: &Path) {
        if *avant == self.fichier_de_saisie {
            return;
        }
        oublier(&self.fichier_de_saisie); // Celui du document que le nôtre vient de remplacer.
        self.dues.suivre(avant, &self.fichier_de_saisie);
        if std::mem::take(&mut self.abri.textes) {
            self.abri.ancien = Some(chemin_des_textes(avant));
        }
        for image in &mut self.attente.photos {
            let Some(ici) = self.abri.photos.get_mut(&image.cle) else {
                continue;
            };
            let la_bas = chemin_d_une_image(&self.fichier_de_saisie, &image.cle);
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
    #[cfg(test)]
    super::chute::tomber_a(super::chute::Lieu::Abri);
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

/// **Ce document n'est plus** (supprimé, remplacé par un autre) : ce qu'il avait à l'abri n'entrera pas dans le suivant.
pub fn oublier(frappe: &Path) {
    let _ = std::fs::remove_file(chemin_des_textes(frappe));
    let _ = std::fs::remove_file(chemin_des_dues(frappe));
    for fichier in fichiers_des_images(frappe) {
        let _ = std::fs::remove_file(fichier);
    }
}

/// Quelque chose attend-il d'entrer dans ce document, sous ce nom-là ?
pub fn quelque_chose_attend(frappe: &Path) -> bool {
    chemin_des_textes(frappe).exists() || chemin_des_dues(frappe).exists()
}

/// **Les images que ce document a à l'abri** : leur clé, et d'où les relire. Leurs octets ne sont pas lus.
pub fn images_a_l_abri(frappe: &Path) -> Vec<(String, Octets)> {
    let fichiers = fichiers_des_images(frappe).into_iter();
    fichiers
        .filter_map(|f| lire_l_entete_d_une_image(f).ok())
        .collect()
}

fn fichiers_des_images(frappe: &Path) -> Vec<PathBuf> {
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
        Ordre::Ajuste(contenu) => (AJUSTE, contenu.clone()),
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

/// Le document à qui sont ces textes, puis le reste ; la somme vérifiée.
fn entete_des_textes(octets: &[u8]) -> Option<(&[u8], &[u8])> {
    let reste = octets.strip_prefix(&TEXTES)?;
    let (somme, corps) = reste.split_first_chunk::<8>()?;
    if sha256(corps)[..8] != somme[..] {
        return None;
    }
    let (l, reste) = corps.split_first_chunk::<4>()?;
    reste.split_at_checked(u32::from_le_bytes(*l) as usize)
}

/// **À quel document est cet abri**, au lancement.
pub fn son_document(abri: &Path) -> Option<PathBuf> {
    let octets = std::fs::read(abri).ok()?;
    let (document, _) = entete_des_textes(&octets)?;
    Some(PathBuf::from(std::str::from_utf8(document).ok()?))
}

/// **Relit les textes à l'abri.** `None` : ce n'en est pas, ou un octet y a changé.
pub fn lire_les_textes(octets: &[u8]) -> Option<Textes> {
    let (_document, reste) = entete_des_textes(octets)?;
    let (point, mut reste) = reste.split_first_chunk::<8>()?;
    let mut ordres = Vec::new();
    while let Some((&nature, suite)) = reste.split_first() {
        let (l, suite) = suite.split_first_chunk::<8>()?;
        let (contenu, suite) =
            suite.split_at_checked(usize::try_from(u64::from_le_bytes(*l)).ok()?)?;
        ordres.push(match nature {
            FRAPPE => Ordre::Saisie(histoire::saisie::lire(contenu).map(|(_, s)| s)),
            AJUSTE => Ordre::Ajuste(contenu.to_vec()),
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
