//! **La copie des lettres** : ce que la salle a déjà donné ne se redemande pas.
//!
//! Chaque morceau s'écrit ici à son numéro, **encore scellé** : qui lit ce fichier sans le code n'y lit rien. La salle rend le
//! scellé en base64 ; il se garde en octets, un quart plus léger. Au retour, le fil relit cette copie par le chemin des morceaux reçus, puis ne demande que la suite. La boucle reçoit les
//! mêmes lettres, dans le même ordre : elle ne sait pas d'où elles viennent.
//!
//! **Est-ce la même salle ?** Une salle s'efface et se remplit sous le même code. Le dernier morceau gardé se redemande d'abord :
//! son scellé porte un nonce tiré au hasard, et la salle ne fait qu'ajouter. Le même, au même numéro : tout ce qui précède l'est
//! aussi. Un autre, ou aucun : la copie se vide, et l'on repart de zéro.
//!
//! **Elle n'est jamais la seule à savoir quelque chose.** Coupée, abîmée, tenue par une autre fenêtre, sur un disque plein : elle
//! s'arrête au dernier morceau juste, ou ne sert pas.

use super::Fil;
use crate::persist::verrou;
use glucose_core::encodage::{base64, base64_ecrire};
use glucose_core::hash::sha256;
use std::fs::OpenOptions;
use std::io::{BufReader, ErrorKind, Read, Seek, SeekFrom, Write};
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

/// Ce qui ouvre le fichier : son nom, et la version de ce qui suit.
const ENTETE: &[u8; 8] = b"GLETTR\x00\x01";
/// Devant chaque morceau : son empreinte, son numéro, la longueur de son nom et celle de son scellé.
const TETE: usize = 8 + 8 + 4 + 4;
/// Un nom ou un scellé plus long ne vient pas d'une salle : elle refuse avant.
const TROP_LONG: usize = 1 << 22;
const EXTENSION: &str = "lettres";

/// Un morceau numéroté : son nom et son scellé, en octets.
type Morceau = (String, Vec<u8>);

/// Le scellé en octets, tel que l'ouvrirait qui le reçoit. Ce qui n'est pas du base64 ne s'ouvre pas, et rien ne s'ouvre pas non
/// plus : le même morceau illisible, au même numéro.
fn en_octets(o: &str) -> Vec<u8> {
    base64(o).unwrap_or_default()
}

/// **La copie d'une salle**, tenue par cette seule fenêtre.
pub(super) struct Copie {
    fichier: verrou::Tenu,
    chemin: PathBuf,
    /// Là où finit le dernier morceau juste.
    fin: u64,
    dernier: u64,
    /// Le dernier morceau, à comparer à celui de la salle.
    temoin: Option<Morceau>,
}

/// Le fichier de cette salle, dans ce dossier.
fn chemin_de(dossier: &Path, salle: &str) -> PathBuf {
    dossier.join(format!("{salle}.{EXTENSION}"))
}

fn empreinte(numero_et_suite: &[&[u8]]) -> [u8; 8] {
    let h = sha256(&numero_et_suite.concat());
    std::array::from_fn(|i| h[i])
}

/// Lit exactement cela, ou dit que le fichier s'arrête avant.
fn lire_tout(r: &mut impl Read, n: usize) -> std::io::Result<Option<Vec<u8>>> {
    let mut octets = vec![0; n];
    match r.read_exact(&mut octets) {
        Ok(()) => Ok(Some(octets)),
        Err(e) if e.kind() == ErrorKind::UnexpectedEof => Ok(None),
        Err(e) => Err(e),
    }
}

/// Ce que dit la tête d'un morceau : son empreinte, son numéro, et ses deux longueurs.
struct Tete {
    empreinte: [u8; 8],
    n: u64,
    nom: usize,
    scelle: usize,
}

impl Tete {
    /// La tête suivante ; rien si le fichier finit là, ou n'en porte pas une.
    fn lire(r: &mut impl Read) -> std::io::Result<Option<Self>> {
        let Some(t) = lire_tout(r, TETE)? else {
            return Ok(None);
        };
        let huit = |i: usize| -> [u8; 8] { std::array::from_fn(|k| t[i + k]) };
        let quatre = |i: usize| u32::from_le_bytes(std::array::from_fn(|k| t[i + k])) as usize;
        let tete = Self {
            empreinte: huit(0),
            n: u64::from_le_bytes(huit(8)),
            nom: quatre(16),
            scelle: quatre(20),
        };
        Ok((tete.nom <= TROP_LONG && tete.scelle <= TROP_LONG).then_some(tete))
    }

    fn corps(&self) -> usize {
        self.nom + self.scelle
    }

    /// Le morceau qui suit cette tête ; rien s'il est coupé ou abîmé.
    fn morceau(&self, r: &mut impl Read) -> std::io::Result<Option<Morceau>> {
        let Some(corps) = lire_tout(r, self.corps())? else {
            return Ok(None);
        };
        if empreinte(&[&self.n.to_le_bytes(), &corps]) != self.empreinte {
            return Ok(None);
        }
        let (nom, scelle) = corps.split_at(self.nom);
        let nom = String::from_utf8(nom.to_vec()).ok();
        Ok(nom.map(|nom| (nom, scelle.to_vec())))
    }
}

impl Copie {
    /// **La copie de cette salle**, vide si rien n'y est encore ; aucune si une autre fenêtre la tient, ou si le disque refuse.
    pub(super) fn ouvrir(dossier: &Path, salle: &str) -> Option<Self> {
        std::fs::create_dir_all(dossier).ok()?;
        let chemin = chemin_de(dossier, salle);
        let mut o = OpenOptions::new();
        o.create(true).truncate(false);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
        let mut copie = Self {
            fichier: verrou::ouvrir_seul(&mut o, &chemin).ok()?,
            chemin,
            fin: 0,
            dernier: 0,
            temoin: None,
        };
        if copie.retrouver_la_fin().is_none() {
            copie.vider().ok()?;
        }
        Some(copie)
    }

    /// Saute de tête en tête jusqu'au dernier morceau entier ; ce qui le suit s'oublie. Rien si le fichier n'est pas une copie, ou
    /// si ce dernier morceau est abîmé.
    fn retrouver_la_fin(&mut self) -> Option<()> {
        let taille = self.fichier.metadata().ok()?.len();
        let mut r = BufReader::new(&*self.fichier);
        r.seek(SeekFrom::Start(0)).ok()?;
        (lire_tout(&mut r, ENTETE.len()).ok()?? == ENTETE).then_some(())?;
        let (mut ici, mut dernier) = (ENTETE.len() as u64, None);
        while let Some(t) = Tete::lire(&mut r).ok()? {
            let apres = ici + (TETE + t.corps()) as u64;
            if t.n != self.dernier + 1 || apres > taille {
                break;
            }
            r.seek_relative(t.corps() as i64).ok()?;
            dernier = Some(ici);
            (self.dernier, ici) = (t.n, apres);
        }
        self.fin = ici;
        if let Some(debut) = dernier {
            r.seek(SeekFrom::Start(debut)).ok()?;
            self.temoin = Some(Tete::lire(&mut r).ok()??.morceau(&mut r).ok()??);
        }
        self.fichier.set_len(self.fin).ok()
    }

    /// Plus rien n'y est gardé.
    fn vider(&mut self) -> std::io::Result<()> {
        self.fichier.set_len(0)?;
        self.fichier.seek(SeekFrom::Start(0))?;
        self.fichier.write_all(ENTETE)?;
        (self.fin, self.dernier, self.temoin) = (ENTETE.len() as u64, 0, None);
        Ok(())
    }

    /// Garde ce morceau s'il est le suivant. Rend `false` quand le disque refuse : la copie en reste là.
    fn garder(&mut self, n: u64, l: &str, o: &str) -> bool {
        if n != self.dernier + 1 {
            return true;
        }
        let numero = n.to_le_bytes();
        let scelle = en_octets(o);
        let taille = |t: &[u8]| (t.len() as u32).to_le_bytes();
        let e = empreinte(&[&numero, l.as_bytes(), &scelle]);
        let (du_nom, du_scelle) = (taille(l.as_bytes()), taille(&scelle));
        let tete = [&e[..], &numero, &du_nom, &du_scelle].concat();
        let octets = [&tete[..], l.as_bytes(), &scelle].concat();
        let ecrit = (self.fichier.seek(SeekFrom::Start(self.fin)))
            .and_then(|_| self.fichier.write_all(&octets));
        if ecrit.is_err() {
            let _ = self.fichier.set_len(self.fin);
            return false;
        }
        (self.fin, self.dernier) = (self.fin + octets.len() as u64, n);
        self.temoin = Some((l.to_string(), scelle));
        true
    }

    /// **Les morceaux de ces numéros**, dans l'ordre, tant que `dire` en veut. Rend le numéro du dernier juste : un morceau abîmé
    /// arrête là, et la copie s'y coupe.
    fn relire(
        &mut self,
        numeros: RangeInclusive<u64>,
        mut dire: impl FnMut(u64, Morceau) -> bool,
    ) -> std::io::Result<u64> {
        let mut r = BufReader::new(self.fichier.try_clone()?);
        let mut ici = ENTETE.len() as u64;
        r.seek(SeekFrom::Start(ici))?;
        for n in 1..=(*numeros.end()).min(self.dernier) {
            let tete = Tete::lire(&mut r)?.filter(|t| t.n == n);
            let morceau = match &tete {
                Some(t) if numeros.contains(&n) => t.morceau(&mut r)?,
                Some(t) => {
                    r.seek_relative(t.corps() as i64)?;
                    Some(Default::default())
                }
                None => None,
            };
            let (Some(t), Some(m)) = (tete, morceau) else {
                self.fichier.set_len(ici)?;
                (self.fin, self.dernier, self.temoin) = (ici, n - 1, None);
                break;
            };
            ici += (TETE + t.corps()) as u64;
            if numeros.contains(&n) && !dire(n, m) {
                return Ok(n);
            }
        }
        Ok(self.dernier)
    }
}

/// Où le fil en est de la copie.
#[derive(Default)]
pub(super) enum EtatDeLaCopie {
    /// Pas de copie : tout se demande, rien ne se garde.
    #[default]
    Sans,
    /// Le dernier morceau gardé est redemandé : rien n'est encore dit à la boucle.
    AVerifier(Copie),
    /// La copie est celle de cette salle : ce qui arrive s'y ajoute.
    Suivie(Copie),
}

/// Pourquoi le fil se relie à nouveau, la copie coupée ou vidée.
const RELIRE: &str = "la copie d'ici ne vaut plus : le partage redonne la suite";

impl Fil {
    /// **Trouve la copie de cette salle**, avant la première connexion : seul celui qui part de zéro s'en sert.
    pub(super) fn prendre_la_copie(&mut self) {
        let dossier = self.copies.take().filter(|_| self.dernier == 0);
        let copie = dossier.and_then(|d| Copie::ouvrir(&d, &self.salle));
        self.copie = match copie {
            Some(c) if c.temoin.is_some() => EtatDeLaCopie::AVerifier(c),
            Some(c) => EtatDeLaCopie::Suivie(c),
            None => EtatDeLaCopie::Sans,
        };
    }

    /// Le numéro depuis lequel demander : la copie redemande son dernier morceau.
    pub(super) fn depuis_ou_demander(&self) -> u64 {
        match &self.copie {
            EtatDeLaCopie::AVerifier(c) => c.dernier - 1,
            _ => self.dernier,
        }
    }

    /// **La salle a répondu : ce morceau, ou « à jour » sans lui.** La copie est la sienne : elle se relit. Sinon elle se vide.
    /// Une connexion neuve suit une copie coupée ou vidée : la réponse à la première demande, encore en chemin, passerait pour la
    /// réponse à la seconde. Rend `false` pour un morceau à laisser : un geste d'un autre, parti avant la réponse, qui le redonne.
    pub(super) fn verifier_la_copie(
        &mut self,
        recu: Option<(u64, &str, &str)>,
    ) -> Result<bool, String> {
        let mut copie = match std::mem::take(&mut self.copie) {
            EtatDeLaCopie::AVerifier(c) => c,
            autre => {
                self.copie = autre;
                return Ok(true);
            }
        };
        if recu.is_some_and(|r| r.0 != copie.dernier) {
            self.copie = EtatDeLaCopie::AVerifier(copie);
            return Ok(false);
        }
        let recu = recu.map(|(_, l, o)| (l.to_string(), en_octets(o)));
        if recu != copie.temoin {
            if copie.vider().is_ok() {
                self.copie = EtatDeLaCopie::Suivie(copie);
            }
            return Err(RELIRE.into());
        }
        let garde = copie.dernier;
        let relu = copie.relire(1..=garde, |n, (l, o)| {
            self.dernier = n;
            self.lire_le_morceau(n, &l, &base64_ecrire(&o), false);
            !self.signaux.arrete()
        });
        if relu.is_ok() {
            self.copie = EtatDeLaCopie::Suivie(copie);
        }
        crate::dire!(
            "[Glucose] canevas partagé : {} morceaux relus d'ici",
            self.dernier
        );
        if self.dernier == garde || self.signaux.arrete() {
            return Ok(true);
        }
        Err(RELIRE.into())
    }

    /// Ce morceau vient de la salle : la copie le garde.
    pub(super) fn garder_le_morceau(&mut self, n: u64, l: &str, o: &str) {
        if let EtatDeLaCopie::Suivie(c) = &mut self.copie {
            if !c.garder(n, l, o) {
                self.copie = EtatDeLaCopie::Sans;
            }
        }
    }

    /// **La salle ne nous redonnerait plus ces lettres** (effacée, ou elle nous refuse) : la copie s'en va.
    pub(super) fn jeter_la_copie(&mut self) {
        let (EtatDeLaCopie::AVerifier(c) | EtatDeLaCopie::Suivie(c)) =
            std::mem::take(&mut self.copie)
        else {
            return;
        };
        let Copie {
            fichier, chemin, ..
        } = c;
        // Vidé d'abord : ce qui ne se retire pas ne garde rien non plus.
        let _ = fichier.set_len(0);
        drop(fichier);
        let _ = std::fs::remove_file(chemin);
    }
}

/// **Retire les copies dont plus aucun document n'est là** ; `gardees` : les salles des documents qu'on a encore. Une autre fenêtre
/// peut rejoindre une salle sans document : la copie qu'elle tient reste.
pub fn balayer(dossier: &Path, gardees: &[String]) {
    for e in std::fs::read_dir(dossier).into_iter().flatten().flatten() {
        let chemin = e.path();
        let est_une_copie = chemin.extension().is_some_and(|x| x == EXTENSION);
        let gardee = |s: &str| gardees.iter().any(|g| g == s);
        let connue = (chemin.file_stem().and_then(|s| s.to_str())).is_some_and(gardee);
        if est_une_copie && !connue && !verrou::tenu_ailleurs(&chemin) {
            let _ = std::fs::remove_file(&chemin);
        }
    }
}

#[cfg(test)]
#[path = "copie_tests.rs"]
mod tests;
