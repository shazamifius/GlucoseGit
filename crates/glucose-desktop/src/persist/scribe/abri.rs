//! **Ce qui attend un disque qui refuse se met à l'abri sur un autre** (🐞 278, fiche 530 § 8) : en mémoire seulement, il
//! se perdait avec Glucose, tué ou relancé. Le dossier de Glucose est souvent ailleurs que la clé ou le dossier réseau qui
//! refuse ; s'il est sur le même disque, il refuse aussi, et l'écran continue de dire « en mémoire ».
//!
//! Un petit fichier par document, à côté de sa frappe en cours : le point de la chaîne où le document s'arrête, puis chaque
//! ordre refusé, dans l'ordre, chacun sous sa somme. Il s'allonge avec la file, et s'efface quand elle est vide. À la
//! réouverture, [`crate::persist::ecriture::attente`] le rend au document avant de le lire.

use super::octets::{lire_les_octets, Octets};
use super::{chemin_de_saisie, Ordre, Plume};
use glucose_core::hash::sha256;
use glucose_core::persist::histoire::{self, nature, Chaine};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const SIGNATURE: [u8; 8] = *b"ATTENTE1";
/// Les deux ordres qui ne sont pas des entrées de l'histoire ; aucune nature ne porte ces nombres.
const IMAGE: u8 = 0x7e;
const FRAPPE: u8 = 0x7f;

/// Le fichier ouvert, et combien d'ordres de la file il tient.
pub(super) struct Abri {
    fichier: File,
    chemin: PathBuf,
    point: Chaine,
    pub(super) tenus: usize,
}

/// Le fichier de ce document.
pub fn chemin_de_l_abri(saisies: &Path, document: &Path) -> PathBuf {
    chemin_de_saisie(saisies, document).with_extension("attente")
}

impl Plume {
    /// **Garde à l'abri ce qui attend** ; rend si tout y est.
    pub(super) fn s_abriter(&mut self) -> bool {
        if self.refuses.is_empty() {
            if let Some(a) = self.abri.take() {
                let _ = std::fs::remove_file(a.chemin);
            }
            return true;
        }
        self.allonger_l_abri().is_ok()
    }

    fn allonger_l_abri(&mut self) -> std::io::Result<()> {
        let chemin = chemin_de_l_abri(&self.saisies, &self.chemin);
        let mut abri = match self.abri.take() {
            Some(a) if a.point == self.chaine && a.chemin == chemin => a,
            // Le document a avancé, ou changé de nom : ce que l'abri tient n'est plus ce qui suit sa fin.
            autre => {
                let neuf = self.ouvrir_l_abri(chemin)?;
                if let Some(a) = autre.filter(|a| a.chemin != neuf.chemin) {
                    let _ = std::fs::remove_file(a.chemin);
                }
                neuf
            }
        };
        let mut octets = Vec::new();
        for ordre in self.refuses.iter_mut().skip(abri.tenus) {
            tenir_ses_octets(ordre);
            enregistrer(ordre, &mut octets);
        }
        if !octets.is_empty() {
            abri.fichier.write_all(&octets)?;
            abri.fichier.sync_data()?;
        }
        abri.tenus = self.refuses.len();
        self.abri = Some(abri);
        Ok(())
    }

    /// Un abri neuf, vide, à la place de l'ancien d'un seul coup : tué entre les deux, l'un ou l'autre est là. Le neuf porte
    /// déjà tout ce qui attend.
    fn ouvrir_l_abri(&mut self, chemin: PathBuf) -> std::io::Result<Abri> {
        let mut octets = SIGNATURE.to_vec();
        octets.extend(self.chaine.0);
        for ordre in &mut self.refuses {
            tenir_ses_octets(ordre);
            enregistrer(ordre, &mut octets);
        }
        std::fs::create_dir_all(&self.saisies)?;
        crate::persist::atomic::ecrire_d_un_bloc(&chemin, &octets)?;
        Ok(Abri {
            fichier: OpenOptions::new().append(true).open(&chemin)?,
            chemin,
            point: self.chaine,
            tenus: self.refuses.len(),
        })
    }
}

/// Une image se lit maintenant : le fichier dont elle vient, ou l'atelier qui l'encode, ne survivront pas à Glucose.
fn tenir_ses_octets(ordre: &mut Ordre) {
    let Ordre::Sceller { cle, octets } = ordre else {
        return;
    };
    if !matches!(octets, Octets::Memoire(_)) {
        let vide = Octets::Memoire(Arc::default());
        let lus = lire_les_octets(cle, std::mem::replace(octets, vide));
        *octets = Octets::Memoire(lus.unwrap_or_default());
    }
}

fn enregistrer(ordre: &Ordre, w: &mut Vec<u8>) {
    let (n, contenu) = match ordre {
        Ordre::Entree { nature, contenu } => (*nature, contenu.clone()),
        Ordre::Geste(g) => (nature::GESTE, histoire::contenu_geste(g)),
        Ordre::Sceller {
            cle,
            octets: Octets::Memoire(o),
        } => {
            let mut c = (cle.len() as u32).to_le_bytes().to_vec();
            c.extend(cle.as_bytes());
            c.extend(o.iter());
            (IMAGE, c)
        }
        // Le point ne sert à rien ici : elle s'accrochera où elle tombera.
        Ordre::Saisie(s) => {
            let ecrite = s
                .as_ref()
                .map(|s| histoire::saisie::ecrire(Chaine([0; 8]), s));
            (FRAPPE, ecrite.unwrap_or_default())
        }
        _ => return,
    };
    w.push(n);
    w.extend((contenu.len() as u64).to_le_bytes());
    w.extend(&sha256(&contenu)[..8]);
    w.extend(contenu);
}

/// **Relit un abri** : le point où il s'accroche, et ses ordres jusqu'au premier qui n'est pas entier — celui qu'un arrêt a
/// coupé. `None` : ce n'en est pas un.
pub fn lire_l_abri(octets: &[u8]) -> Option<(Chaine, Vec<Ordre>)> {
    let reste = octets.strip_prefix(&SIGNATURE)?;
    let (point, mut reste) = reste.split_first_chunk::<8>()?;
    let mut ordres = Vec::new();
    while let Some((ordre, suite)) = un_ordre(reste) {
        ordres.push(ordre);
        reste = suite;
    }
    Some((Chaine(*point), ordres))
}

fn un_ordre(octets: &[u8]) -> Option<(Ordre, &[u8])> {
    let (&n, reste) = octets.split_first()?;
    let (longueur, reste) = reste.split_first_chunk::<8>()?;
    let (somme, reste) = reste.split_first_chunk::<8>()?;
    let (contenu, suite) =
        reste.split_at_checked(usize::try_from(u64::from_le_bytes(*longueur)).ok()?)?;
    if sha256(contenu)[..8] != somme[..] {
        return None;
    }
    let ordre = match n {
        IMAGE => {
            let (l, reste) = contenu.split_first_chunk::<4>()?;
            let (cle, octets) = reste.split_at_checked(u32::from_le_bytes(*l) as usize)?;
            Ordre::Sceller {
                cle: String::from_utf8(cle.to_vec()).ok()?,
                octets: Octets::Memoire(Arc::new(octets.to_vec())),
            }
        }
        FRAPPE => Ordre::Saisie(histoire::saisie::lire(contenu).map(|(_, s)| s)),
        nature => Ordre::Entree {
            nature,
            contenu: contenu.to_vec(),
        },
    };
    Some((ordre, suite))
}
