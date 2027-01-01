//! **Ce qu'on écrit n'attend jamais une image** (🐞 562, fiche 721). Une photo se lisait, se vérifiait et s'écrivait à sa
//! place dans la file : les mots tapés après elle attendaient derrière, en mémoire. Android tuait Glucose, ils étaient perdus.
//!
//! Une image confiée se met donc **à part**. À chaque tour, l'histoire et la frappe vont d'abord sur le disque ; puis les
//! images s'y écrivent une à une, et la première chose qui arrive les interrompt entre deux. Le geste qui pose une photo ne
//! porte que sa clé : ses octets se lisent où qu'ils soient dans le fichier. Une image **promise** ([`Octets::Promis`]) laisse
//! passer les autres, et réveille le scribe quand elle est là.
//!
//! Celles que le disque a **refusées** se réessaient de même (🐞 578) : la place revenue, elles repartaient toutes d'un coup, et
//! les mots tapés à ce moment-là attendaient derrière. Un **tour d'essais** les reprend une à une, derrière les neuves.
//!
//! # Tué entre le geste et ses octets
//!
//! Le nœud serait là, sans sa photo, que son fichier d'origine a encore. Chaque fichier confié se note donc **avant** le geste
//! qui le pose, à côté de la frappe : sa clé, son chemin, son poids, sa date. À la réouverture, celui qui n'a pas changé se
//! confie de nouveau. Rien de cela n'entre au document : un chemin d'ici ne se partage pas, et ne se lit pas sur sa foi (🐞 223).

use super::octets::Octets;
use super::refus::{Attendu, Attentes, Demande, Image, Refus};
use super::{Ordre, Plume};
use crate::persist::atomic::remplacer_par_le_voisin;
use glucose_core::hash::sha256;
use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::Weak;
use std::time::UNIX_EPOCH;

/// Les images confiées que le disque n'a pas encore vues, chacune à son rang d'arrivée.
#[derive(Default)]
pub(super) struct Neuves {
    file: VecDeque<(u64, Image)>,
    rang: u64,
}

impl Neuves {
    pub(super) fn a(&self, cle: &str) -> bool {
        self.file.iter().any(|(_, i)| i.cle == cle)
    }

    fn ajouter(&mut self, image: Image) {
        self.rang += 1;
        self.file.push_back((self.rang, image));
    }

    /// Plus aucune, jusqu'à ce rang, n'attend son tour : qui attend « tout ce qui précède » n'attend pas les suivantes.
    pub(super) fn passees(&self, rang: u64) -> bool {
        self.file.front().is_none_or(|(r, _)| *r > rang)
    }

    /// La plus ancienne dont les octets sont là. Celle qui se fait attendre laisse passer les autres.
    fn prendre(&mut self) -> Option<Image> {
        let la = |i: &Image| !matches!(&i.octets, Octets::Promis(p) if p.attendue());
        let rang = self.file.iter().position(|(_, i)| la(i))?;
        self.file.remove(rang).map(|(_, image)| image)
    }
}

/// De quoi réveiller le scribe. Il ne retient pas sa file ouverte : fermé, Glucose n'attend personne.
pub(super) type Rappel = Weak<Sender<Vec<Ordre>>>;

impl Plume {
    /// **Met cette image à part**, et note d'où elle vient.
    pub(super) fn mettre_a_part(&mut self, image: Image) {
        let a = &self.attente;
        if a.neuves.a(&image.cle) || a.photos.iter().any(|p| p.cle == image.cle) {
            return; // La même, déjà en file.
        }
        self.retrouver_a_l_abri(&image.cle, &image.octets);
        match &image.octets {
            Octets::Chemin(fichier) => {
                self.dues
                    .noter(&self.fichier_de_saisie, &image.cle, fichier)
            }
            Octets::Promis(p) => {
                let rappel = Weak::clone(&self.rappel);
                p.une_fois_la(move || {
                    if let Some(vers) = rappel.upgrade() {
                        let _ = vers.send(Vec::new());
                    }
                });
            }
            _ => {}
        }
        self.attente.neuves.ajouter(image);
    }

    /// Ce qu'on nous demande : l'histoire seule n'attend aucune image.
    pub(super) fn demande(
        &mut self,
        reponse: Sender<Result<(), String>>,
        quoi: Attendu,
    ) -> Demande {
        let (rang, essais) = match quoi {
            Attendu::Textes => (0, 0),
            Attendu::Document | Attendu::Tout => {
                (self.attente.neuves.rang, self.attente.reessayer())
            }
        };
        Demande {
            reponse,
            quoi,
            rang,
            essais,
        }
    }

    /// **Écrit la suivante**, si une est prête ; rend si c'était le cas.
    pub(super) fn sceller_la_suivante(&mut self, dire: impl Fn(&str)) -> bool {
        let Some(image) = self.attente.neuves.prendre() else {
            return false;
        };
        self.sceller_ou_attendre(image, dire);
        true
    }

    /// **Les écrit toutes maintenant**, dans l'ordre, en attendant les promises : Glucose se ferme, plus personne n'écrit.
    pub(super) fn sceller_toutes(&mut self) {
        while let Some((_, image)) = self.attente.neuves.file.pop_front() {
            self.sceller_ou_attendre(image, |_| {});
        }
        self.attente.reessayer();
        while self.reessayer_une(|_| {}) {}
    }

    /// **Réessaie la suivante de celles que le disque a refusées**, si leur tour d'essais n'est pas fini. Une seule remplit le
    /// disque pour rien : les plus grosses qu'elle s'en passent.
    fn reessayer_une(&mut self, dire: impl Fn(&str)) -> bool {
        if !self.attente.a_reessayer() {
            return false;
        }
        let Some(image) = self.attente.photos.pop_front() else {
            return false;
        };
        self.attente.essais += 1;
        match self.sceller_une(&image) {
            Ok(()) => self.scellee(image),
            Err(Refus::Lui(e)) => dire(&e),
            Err(Refus::Disque(_)) => self.attente.photos.push_back(image),
        }
        let a = &mut self.attente;
        if !a.a_reessayer() {
            a.essais = a.jusqu_a;
            if !a.photos.is_empty() {
                a.reporter();
                a.essayees = true;
            }
        }
        true
    }

    fn sceller_ou_attendre(&mut self, image: Image, dire: impl Fn(&str)) {
        match self.sceller_une(&image) {
            Ok(()) => self.scellee(image),
            Err(Refus::Lui(e)) => dire(&e),
            Err(Refus::Disque(_)) => self.refusee(image),
        }
    }

    /// Plus aucune image n'est entre deux : ce qui disait d'où elles venaient s'efface.
    pub(super) fn oublier_les_dues(&mut self) {
        let a = &self.attente;
        if a.neuves.file.is_empty() && a.photos.is_empty() && a.a_pousser.is_empty() {
            self.dues.oublier(&self.fichier_de_saisie);
        }
    }

    /// Écrit des images tant que rien d'autre n'arrive et que personne n'attend la réponse ; rend ce qui est arrivé, et si une
    /// image s'est écrite.
    pub(super) fn entre_deux(
        &mut self,
        recu: &std::sync::mpsc::Receiver<Vec<Ordre>>,
        attentes: &Attentes,
        dire: impl Fn(&str),
    ) -> (Option<Vec<Ordre>>, bool) {
        let a = &mut self.attente;
        if !a.photos.is_empty() && !a.a_reessayer() && a.c_est_l_heure() {
            a.reessayer();
        }
        let mut une = false;
        while self.sceller_la_suivante(&dire) || self.reessayer_une(&dire) {
            une = true;
            if let Ok(ordres) = recu.try_recv() {
                return (Some(ordres), une);
            }
            if attentes.iter().any(|d| self.attente.mure(d)) {
                break;
            }
        }
        (None, une)
    }
}

/// **Les fichiers confiés**, notés à la suite d'un petit fichier. Il ne s'écrit pas ? La photo s'écrira quand même, et un
/// disque qui refuse le dira pour elle.
#[derive(Default)]
pub(super) struct Dues {
    fichier: Option<File>,
    a_pousser: bool,
}

impl Dues {
    fn noter(&mut self, frappe: &Path, cle: &str, fichier: &Path) {
        let Some((poids, date)) = poids_et_date(fichier) else {
            return;
        };
        if self.fichier.is_none() {
            let _ = frappe.parent().map(std::fs::create_dir_all);
            let ici = chemin_des_dues(frappe);
            self.fichier = OpenOptions::new().create(true).append(true).open(ici).ok();
        }
        let mut corps = poids.to_le_bytes().to_vec();
        corps.extend(date.to_le_bytes());
        corps.extend((cle.len() as u32).to_le_bytes());
        corps.extend(cle.as_bytes());
        corps.extend(fichier.to_string_lossy().as_bytes());
        let mut ligne = (corps.len() as u32).to_le_bytes().to_vec();
        ligne.extend(&sha256(&corps)[..8]);
        ligne.extend(corps);
        if let Some(f) = &mut self.fichier {
            self.a_pousser |= f.write_all(&ligne).is_ok();
        }
    }

    /// Sur le disque avant les gestes qui les posent : une coupure de courant ne garde pas ceux-ci sans celles-là.
    pub(super) fn pousser(&mut self) {
        if let (true, Some(f)) = (std::mem::take(&mut self.a_pousser), &self.fichier) {
            let _ = crate::persist::pousser::son_contenu(f);
        }
    }

    pub(super) fn oublier(&mut self, frappe: &Path) {
        if self.fichier.take().is_some() {
            self.a_pousser = false;
            let _ = std::fs::remove_file(chemin_des_dues(frappe));
        }
    }

    /// Le document a changé de nom : ce fichier le suit.
    pub(super) fn suivre(&mut self, avant: &Path, frappe: &Path) {
        if self.fichier.is_some() {
            let _ = remplacer_par_le_voisin(&chemin_des_dues(avant), &chemin_des_dues(frappe));
        }
    }
}

fn poids_et_date(fichier: &Path) -> Option<(u64, u128)> {
    let m = std::fs::metadata(fichier).ok()?;
    let date = m.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    Some((m.len(), date.as_nanos()))
}

/// Le fichier de celles de ce document, à côté de celui de sa frappe.
pub fn chemin_des_dues(frappe: &Path) -> PathBuf {
    frappe.with_extension("dues")
}

/// **Les fichiers confiés qui n'ont pas eu le temps d'entrer**, tels qu'ils étaient : un autre, venu depuis sous le même nom,
/// n'est pas la photo qu'il avait posée. Une fin déchirée s'ignore.
pub fn encore_dues(frappe: &Path) -> Vec<(String, PathBuf)> {
    let octets = std::fs::read(chemin_des_dues(frappe)).unwrap_or_default();
    let mut reste = octets.as_slice();
    let mut dues = Vec::new();
    while let Some((due, suite)) = lire_une_due(reste) {
        reste = suite;
        dues.extend(due.filter(|(_, fichier, vu)| poids_et_date(fichier) == Some(*vu)));
    }
    dues.into_iter().map(|(cle, f, _)| (cle, f)).collect()
}

type Due = (String, PathBuf, (u64, u128));

fn lire_une_due(octets: &[u8]) -> Option<(Option<Due>, &[u8])> {
    let (l, reste) = octets.split_first_chunk::<4>()?;
    let (somme, reste) = reste.split_first_chunk::<8>()?;
    let (corps, suite) = reste.split_at_checked(u32::from_le_bytes(*l) as usize)?;
    if sha256(corps)[..8] != somme[..] {
        return None;
    }
    Some((lire_le_corps(corps), suite))
}

fn lire_le_corps(corps: &[u8]) -> Option<Due> {
    let (poids, reste) = corps.split_first_chunk::<8>()?;
    let (date, reste) = reste.split_first_chunk::<16>()?;
    let (l, reste) = reste.split_first_chunk::<4>()?;
    let (cle, fichier) = reste.split_at_checked(u32::from_le_bytes(*l) as usize)?;
    let texte = |o: &[u8]| String::from_utf8(o.to_vec()).ok();
    let vu = (u64::from_le_bytes(*poids), u128::from_le_bytes(*date));
    Some((texte(cle)?, texte(fichier)?.into(), vu))
}
