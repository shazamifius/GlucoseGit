//! **Le registre des accès, côté fil** (REGISTRE-1, fiche 625 § 6) : ce que cet appareil en tient, ce qu'il en demande à la
//! salle, et ce qu'il lui envoie. La loi — ce qui vaut, ce qui se joint — vit dans le noyau (`glucose_core::salle::registre`).
//!
//! **Un seul signal** : `a_jour` porte `registre` quand la salle sait en tenir un. Le relais d'avant n'en dit rien, et rien ne lui
//! part : il répondrait par un refus, que l'utilisateur lirait.
//!
//! **Il se relit en entier à chaque connexion.** C'est peu, chaque entrée est un geste fait à la main ; et ce que la salle n'a pas
//! se voit alors sans rien compter : un changement fait hors ligne, ou une salle remise à un état plus ancien.
//!
//! **Il se garde sur le disque**, scellé comme dans la salle : l'accès repris hors ligne doit survivre à un Glucose fermé avant
//! que le réseau revienne. Ce qui ne s'y lit pas y reste, et plus aucune IA n'a rien tant qu'il est là.

use super::mots::message;
use super::{Fil, Lien};
use crate::agents::json::Json;
use crate::persist::atomic::{copier_d_un_bloc, poser_un_secret_d_un_bloc};
use crate::plateforme::hasard;
use crate::plateforme::websocket::Canal;
use glucose_core::salle::code::Code;
use glucose_core::salle::registre::{ouvrir, sceller, Empreinte, Registre, Reglage};
use std::collections::{BTreeMap, BTreeSet};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Ce qui ouvre le fichier : ce qu'il est, et la version de ce qui suit. Puis une entrée par ligne : son nom, son scellé, et
/// [`PAS_VUE`] si la salle ne l'a encore jamais rendue.
const ENTETE: &str = "glucose registre 1";
const PAS_VUE: &str = "a-envoyer";
const EXTENSION: &str = "registre";

/// Une entrée, comme elle se garde et s'envoie.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Gardee {
    octets: Vec<u8>,
    scelle: String,
    /// La salle l'a rendue, un jour.
    vue: bool,
}

/// **Où en est ce registre avec sa salle.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fraicheur {
    /// Pas relié, ou la salle n'a pas encore tout dit : un accès y est peut-être repris.
    Attend,
    /// Reliée, et elle ne sait pas en tenir un : c'est un relais d'avant.
    SansRegistre,
    /// Tout ce que la salle en garde est ici.
    AJour,
}

/// **Ce qu'on a pu en lire.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lecture {
    Entiere,
    /// Une ligne de cet appareil ne s'ouvre pas, ou son fichier ne se lit pas : la salle, elle, a le sien.
    IciAbimee,
    /// Une entrée que la salle garde ne s'ouvre pas.
    SalleAbimee,
}

/// **De quoi voir s'il a changé** sans le relire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Repere {
    entrees: usize,
    lecture: Lecture,
    connexion: u64,
}

/// **Le registre d'un canevas, tel que cet appareil le tient.**
#[derive(Debug)]
pub struct Tenu {
    cle: [u8; 32],
    salle: String,
    fichier: Option<PathBuf>,
    entrees: BTreeMap<String, Gardee>,
    /// Les lignes du fichier qui ne s'ouvrent pas, gardées comme elles sont.
    illisibles: BTreeSet<String>,
    /// Le fichier est là, et n'a pas pu se lire : rien ne s'y écrit.
    disque_muet: bool,
    fraicheur: Fraicheur,
    /// Combien de fois la salle s'est dite à jour : chaque connexion a son numéro.
    connexion: u64,
    /// À cette connexion : une entrée rendue ne s'ouvre pas ; les noms rendus, ou partis ; le dernier numéro.
    abimee: bool,
    dits: BTreeSet<String>,
    dernier: u64,
    /// Le numéro depuis lequel on a demandé la suite.
    demande: u64,
}

impl Tenu {
    /// **Le registre de ce canevas**, pour qui l'administre ; `dossier` : là où chaque canevas a le sien.
    pub fn ouvrir(code: &Code, dossier: Option<&Path>) -> Option<Self> {
        let salle = code.salle();
        let mut tenu = Self {
            cle: code.porte()?.cle_du_registre(),
            fichier: dossier.map(|d| d.join(format!("{salle}.{EXTENSION}"))),
            salle,
            entrees: BTreeMap::new(),
            illisibles: BTreeSet::new(),
            disque_muet: false,
            fraicheur: Fraicheur::Attend,
            connexion: 0,
            abimee: false,
            dits: BTreeSet::new(),
            dernier: 0,
            demande: 0,
        };
        if let Err(e) = tenu.relire_le_disque() {
            crate::dire_erreur!("[Glucose] registre des accès : {e}");
        }
        Some(tenu)
    }

    pub fn fraicheur(&self) -> Fraicheur {
        self.fraicheur
    }

    /// **La connexion qui a tout dit** ; aucune, si ce n'est pas le cas. Les gestes de la salle arrivent avant son registre : qui
    /// a lu ce numéro, puis pris tout ce que le fil apportait, est à jour des deux.
    pub fn connexion_a_jour(&self) -> Option<u64> {
        (self.fraicheur == Fraicheur::AJour).then_some(self.connexion)
    }

    /// Ses entrées ne font que s'ajouter, et chaque connexion a son numéro.
    pub fn repere(&self) -> Repere {
        Repere {
            entrees: self.entrees.len(),
            lecture: self.lecture(),
            connexion: self.connexion,
        }
    }

    pub fn lecture(&self) -> Lecture {
        match (self.abimee, self.disque_muet || !self.illisibles.is_empty()) {
            (true, _) => Lecture::SalleAbimee,
            (_, true) => Lecture::IciAbimee,
            _ => Lecture::Entiere,
        }
    }

    /// **Ce qu'on en sait ici** ; une entrée qui ne s'ouvre pas, d'où qu'elle vienne, ferme tout.
    pub fn registre(&self) -> Registre {
        let mut r = Self::de(self.entrees.values());
        if self.lecture() != Lecture::Entiere {
            r.abimer();
        }
        r
    }

    /// **Les clés dont un changement n'est pas encore arrivé à la salle** : tes autres appareils ne le savent pas.
    pub fn en_route(&self) -> BTreeSet<Empreinte> {
        Self::de(self.entrees.values().filter(|g| !g.vue)).cles()
    }

    fn de<'a>(entrees: impl Iterator<Item = &'a Gardee>) -> Registre {
        let mut r = Registre::default();
        for g in entrees {
            r.recevoir(g.octets.clone());
        }
        r
    }

    /// **Donne un accès, ou le change** ([`Registre::regler`]). Rien, et rien n'a changé, si la salle le refuserait ; une erreur
    /// dit que le disque ne l'a pas noté : il vaut ici, et part quand même.
    pub fn regler(
        &mut self,
        cle: &Empreinte,
        reglage: &Reglage,
        vus: &[Empreinte],
    ) -> Option<Result<(), String>> {
        let octets = self.registre().regler(cle, reglage, vus)?;
        Some(self.ecrire_ici(octets))
    }

    /// **Reprend un accès**, pour toujours. L'erreur, comme pour [`Self::regler`].
    pub fn reprendre(&mut self, cle: &Empreinte) -> Result<(), String> {
        let octets = self.registre().reprendre(cle);
        self.ecrire_ici(octets)
    }

    fn ecrire_ici(&mut self, octets: Vec<u8>) -> Result<(), String> {
        let (nom, scelle) = sceller(&self.cle, &self.salle, &octets, hasard::octets()?);
        // Le même geste, déjà écrit : la salle ne le garde qu'une fois.
        self.entrees.entry(nom).or_insert(Gardee {
            octets,
            scelle,
            vue: false,
        });
        self.garder()
    }

    /// Joint ce que le disque garde : une autre fenêtre a pu y écrire.
    fn relire_le_disque(&mut self) -> Result<(), String> {
        let Some(fichier) = self.fichier.clone() else {
            return Ok(());
        };
        self.disque_muet = true;
        let dit = |e: &dyn std::fmt::Display| format!("{} : {e}", fichier.display());
        let texte = match std::fs::read_to_string(&fichier) {
            Ok(texte) => texte,
            Err(e) if e.kind() == ErrorKind::NotFound => {
                self.disque_muet = false;
                return Ok(());
            }
            Err(e) => return Err(dit(&e)),
        };
        let mut lignes = texte.lines();
        if lignes.next() != Some(ENTETE) {
            return Err(dit(&"ne se lit pas"));
        }
        self.disque_muet = false;
        for ligne in lignes {
            if !self.une_ligne(ligne) && !self.entrees.contains_key(nom_de(ligne)) {
                self.illisibles.insert(ligne.to_string());
            }
        }
        Ok(())
    }

    fn une_ligne(&mut self, ligne: &str) -> bool {
        let mots: Vec<&str> = ligne.split(' ').collect();
        match mots[..] {
            [nom, scelle] => self.joindre(nom, scelle, true),
            [nom, scelle, PAS_VUE] => self.joindre(nom, scelle, false),
            _ => false,
        }
    }

    /// Garde cette entrée si elle s'ouvre. Dit si elle s'est ouverte.
    fn joindre(&mut self, nom: &str, scelle: &str, vue: bool) -> bool {
        if let Some(la) = self.entrees.get_mut(nom) {
            la.vue |= vue;
            return true;
        }
        let Some(octets) = ouvrir(&self.cle, &self.salle, nom, scelle) else {
            return false;
        };
        let scelle = scelle.to_string();
        let gardee = Gardee {
            octets,
            scelle,
            vue,
        };
        self.entrees.insert(nom.to_string(), gardee);
        // **La ligne abîmée guérit** : ce nom est l'empreinte de ce qu'elle disait, et le voilà rendu en entier.
        self.illisibles.retain(|ligne| nom_de(ligne) != nom);
        true
    }

    /// Écrit le fichier d'un bloc, avec ce qu'une autre fenêtre y a mis.
    fn garder(&mut self) -> Result<(), String> {
        self.relire_le_disque()?;
        let Some(fichier) = &self.fichier else {
            return Ok(());
        };
        let mut texte = format!("{ENTETE}\n");
        for (nom, g) in &self.entrees {
            let ligne = [nom, g.scelle.as_str(), PAS_VUE];
            texte.push_str(&ligne[..if g.vue { 2 } else { 3 }].join(" "));
            texte.push('\n');
        }
        for ligne in &self.illisibles {
            texte.push_str(&format!("{ligne}\n"));
        }
        let dossier = fichier.parent().map_or(Ok(()), std::fs::create_dir_all);
        dossier
            .and_then(|()| poser_un_secret_d_un_bloc(fichier, texte.as_bytes()))
            .map_err(|e| format!("{} : {e}", fichier.display()))
    }

    /// **Repart de ce que la salle garde**, quand le fichier d'ici ne se lit plus en entier : il se met de côté, et un neuf reprend ce
    /// qu'on en a pu lire et ce qu'elle a dit. Un changement fait hors ligne et jamais parti peut s'y perdre : c'est un clic.
    pub fn repartir_de_la_salle(&mut self) -> Result<(), String> {
        if self.fraicheur != Fraicheur::AJour {
            return Err("ce canevas n'est pas joignable : réessaie une fois relié".into());
        }
        if let Some(fichier) = &self.fichier {
            let a_cote = fichier.with_extension(format!("{EXTENSION}.abime"));
            copier_d_un_bloc(fichier, &a_cote)
                .and_then(|_| std::fs::remove_file(fichier))
                .map_err(|e| format!("{} : {e}", fichier.display()))?;
        }
        self.illisibles.clear();
        self.disque_muet = false;
        self.garder()
    }

    /// La salle n'existe plus : ses accès non plus.
    fn oublier(&mut self) {
        self.entrees.clear();
        self.illisibles.clear();
        if let Some(fichier) = &self.fichier {
            let _ = std::fs::remove_file(fichier);
        }
    }

    /// **« À jour »** : sait-elle tenir un registre ? Rend ce qu'il faut lui demander.
    fn salle_a_jour(&mut self, m: &Json) -> Option<String> {
        (self.abimee, self.dernier, self.demande) = (false, 0, 0);
        self.connexion += 1;
        self.dits.clear();
        if m.get("registre").and_then(Json::as_f64).is_none() {
            self.fraicheur = Fraicheur::SansRegistre;
            return None;
        }
        self.fraicheur = Fraicheur::Attend;
        Some(demander(0))
    }

    /// **Une entrée arrive.** Celle qui ne s'ouvre pas ferme tout : elle reprenait peut-être un accès.
    fn une_entree(&mut self, m: &Json) -> Result<(), String> {
        let champ = |c: &str| m.get(c).and_then(Json::as_str);
        let n = m.get("n").and_then(Json::as_f64).map_or(0, |n| n as u64);
        self.dernier = self.dernier.max(n);
        let (nom, scelle) = (
            champ("l").unwrap_or_default(),
            champ("o").unwrap_or_default(),
        );
        let deja = self.entrees.get(nom).is_some_and(|g| g.vue);
        if !self.joindre(nom, scelle, true) {
            self.abimee = true;
            return Err("une entrée du registre des accès ne s'ouvre pas".into());
        }
        self.dits.insert(nom.to_string());
        // Tant que la salle n'a pas tout dit, l'écriture attend : une par entrée userait le disque pour rien.
        match !deja && self.fraicheur == Fraicheur::AJour {
            true => self.garder(),
            false => Ok(()),
        }
    }

    /// **« Registre fini »** : une page, ou tout. Rend la suite à demander.
    fn fini(&mut self, m: &Json) -> Result<Option<String>, String> {
        if m.get("complet").and_then(Json::as_bool) == Some(true) {
            self.fraicheur = Fraicheur::AJour;
            return self.garder().map(|()| None);
        }
        // Une page qui n'avance pas se redemanderait sans fin.
        let avance = self.dernier > self.demande;
        self.demande = self.dernier;
        Ok(avance.then(|| demander(self.dernier)))
    }

    /// **Ce que la salle n'a pas**, une fois par connexion ; rien tant qu'elle n'a pas tout dit.
    fn a_envoyer(&mut self) -> Vec<String> {
        // Tout ce qui est dit est ici : autant de noms, et rien ne manque. Le fil demande à chaque tour.
        if self.fraicheur != Fraicheur::AJour || self.dits.len() == self.entrees.len() {
            return Vec::new();
        }
        let dits = &mut self.dits;
        let manquent = (self.entrees.iter()).filter(|(nom, _)| dits.insert(nom.to_string()));
        manquent
            .map(|(nom, g)| {
                message(vec![
                    ("t", Json::texte("registre")),
                    ("l", Json::texte(nom.as_str())),
                    ("o", Json::texte(g.scelle.as_str())),
                ])
            })
            .collect()
    }
}

/// Le nom de l'entrée que cette ligne porte, qu'elle s'ouvre ou non.
fn nom_de(ligne: &str) -> &str {
    ligne.split(' ').next().unwrap_or_default()
}

/// « Donne-moi le registre après ce numéro. »
fn demander(n: u64) -> String {
    message(vec![
        ("t", Json::texte("registre_depuis")),
        ("n", Json::Nombre(n as f64)),
    ])
}

/// **Le registre partagé** entre la boucle, qui le change, et le fil, qui parle à la salle.
pub type Partage = Arc<Mutex<Tenu>>;

fn pris(tenu: &Partage) -> MutexGuard<'_, Tenu> {
    tenu.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Lien {
    /// Le même, pour qui le relit d'un autre fil.
    pub fn registre_partage(&self) -> Option<Partage> {
        self.registre.clone()
    }

    /// **Le registre des accès de ce canevas** ; aucun si on ne l'administre pas. Un changement part au prochain tour du fil.
    pub fn registre(&self) -> Option<MutexGuard<'_, Tenu>> {
        self.registre.as_ref().map(pris)
    }
}

impl Fil {
    /// Prend le registre de ce canevas, gardé dans ce dossier ; le lien le tient aussi.
    pub(super) fn tenir_le_registre(&mut self, lien: &mut Lien, dossier: Option<&Path>) {
        let tenu = Tenu::ouvrir(&self.code, dossier).map(|t| Arc::new(Mutex::new(t)));
        lien.registre.clone_from(&tenu);
        self.registre = tenu;
    }

    /// Un mot de la salle au sujet du registre. Une panne d'ici se dit dans le journal, et ne coupe rien.
    pub(super) fn sur_le_registre(
        &mut self,
        sorte: &str,
        m: &Json,
        canal: &mut dyn Canal,
    ) -> Result<(), String> {
        let Some(tenu) = &self.registre else {
            return Ok(());
        };
        let mut tenu = pris(tenu);
        let suite = match sorte {
            "a_jour" => Ok(tenu.salle_a_jour(m)),
            "registre" => tenu.une_entree(m).map(|()| None),
            _ => tenu.fini(m),
        };
        drop(tenu);
        self.boite.reveiller();
        match suite {
            Ok(None) => Ok(()),
            Ok(Some(demande)) => canal.envoyer(&demande),
            Err(e) => {
                crate::dire_erreur!("[Glucose] registre des accès : {e}");
                Ok(())
            }
        }
    }

    pub(super) fn faire_partir_le_registre(&self, canal: &mut dyn Canal) -> Result<(), String> {
        let partent = self.registre.as_ref().map(|t| pris(t).a_envoyer());
        (partent.unwrap_or_default().iter()).try_for_each(|m| canal.envoyer(m))
    }

    /// **La connexion est tombée** : un autre appareil peut reprendre un accès sans qu'on le sache.
    pub(super) fn registre_hors_ligne(&self) {
        if let Some(tenu) = &self.registre {
            pris(tenu).fraicheur = Fraicheur::Attend;
        }
    }

    pub(super) fn oublier_le_registre(&self) {
        if let Some(tenu) = &self.registre {
            pris(tenu).oublier();
        }
    }
}

#[cfg(test)]
pub(crate) mod epreuve;
#[cfg(test)]
mod tests;
