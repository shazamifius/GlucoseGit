//! **La boîte noire** : ce qui se passe, écrit au fil de l'eau, et qui survit à la fin qu'elle
//! doit expliquer (fiche 45).
//!
//! # Pourquoi, en plus de la chronique
//!
//! La chronique agrège une session et l'écrit dans **un seul** fichier, que la session suivante
//! écrase : une session qui avait mal fini se perdait, sauf à copier son fichier avant de
//! relancer. Et une agrégation ne montre pas le temps : un téléphone qui chauffe coûte de plus en
//! plus cher pour le même travail, ce qu'aucun centile de fin de session ne dit. La demande du
//! 29/09 : voir *« où en est Glucose sur les très anciens téléphones, lorsqu'il commence à
//! chauffer, lorsqu'il s'éteint à cause de la batterie »*.
//!
//! # L'épisode, sans horloge
//!
//! L'unité est l'**épisode** : une suite d'images d'un même geste. Il s'écrit quand le geste
//! change — aucune période n'est choisie. L'état de la machine se relève chaque fois que le fil
//! d'écriture se réveille, et ne s'écrit que s'il a changé.
//!
//! # Survivre à la fin
//!
//! Chaque session a son fichier, auquel on ne fait qu'ajouter. Le fil d'écriture suit la règle du
//! scribe ([`crate::persist::scribe`]) : il dort tant que rien n'arrive, écrit tout ce qui attend,
//! **synchronise le disque**, et se rendort — la fréquence des synchronisations suit la vitesse du
//! disque, sans constante. Un programme qui plante, un appareil qui s'éteint : ce qui a été
//! synchronisé reste.
//!
//! # Ce qu'elle n'enregistre jamais
//!
//! Comme la chronique : aucun contenu ([`enregistrement`]). Et elle n'existe que dans
//! l'application : les épreuves ne l'ouvrent que dans un dossier à elles.

pub mod bilan;
pub mod enregistrement;
pub mod fichiers;
pub mod panique;
pub mod pilote;
pub mod plantage;
pub mod sondes;
pub mod sortie;

use crate::chronique::{Chronique, Geste, Histogramme};
use enregistrement::Enregistrement;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Mutex;
use std::thread::JoinHandle;
use std::time::Instant;

/// Le dossier du journal technique, dans celui de l'application ([`fichiers`]).
pub use fichiers::DOSSIER;

/// Ce qu'on confie au fil d'écriture.
enum Ordre {
    Ligne(String),
    /// Répondre quand tout ce qui précède est sur le disque.
    Synchroniser(Sender<()>),
}

/// La boîte noire d'une session.
pub struct BoiteNoire {
    vers: Option<Sender<Ordre>>,
    fil: Option<JoinHandle<()>>,
    depart: Instant,
    episode: Option<Episode>,
    /// La pire image de la session jusqu'ici.
    pire_us: u32,
    /// Les records de la mémoire jusqu'ici (MEMOIRE-1) : l'empreinte la plus haute, et ce que
    /// la machine laissait au plus bas.
    memoire: (Option<u64>, Option<u64>),
    chemin: PathBuf,
    /// Ce qu'une image de cette session attend de l'écran : [`ATTENTE_DE_L_ECRAN`] dès qu'une
    /// carte présente par une chaîne d'images, rien avant (🐞 164).
    attente: &'static [&'static str],
}

/// **Les postes d'une image où elle attend l'écran, sans rien dessiner** (🐞 164) : demander une
/// image libre à la chaîne (`acquerir`, qui bloque sous `fifo` jusqu'au balayage :
/// `present/gpu/succession.rs`) et la lui rendre (`present`, où un téléphone attend — 10 ms de
/// médiane sur le sien, en bêta 12). Une image sans eux, c'est son travail : ce que la charte juge.
///
/// Ils ne valent que pour une chaîne d'images, celle de la carte graphique : sans elle, le
/// `present` du processeur remet un tampon au système, un travail qui ne se retire pas.
pub const ATTENTE_DE_L_ECRAN: [&str; 2] = ["acquerir", "present"];

/// L'épisode en cours : un geste, depuis quand, ce que ses images coûtent — et chacun de leurs
/// postes, dans l'ordre où la chronique les a nommés (POSTES-1).
struct Episode {
    geste: Geste,
    debut_ms: u64,
    durees: Histogramme,
    /// Les mêmes images, sans l'attente de l'écran (🐞 164).
    travail: Histogramme,
    /// Depuis quand la main attendait chaque image qu'elle a demandée (🐞 165).
    retard: Histogramme,
    /// Les images qui suivaient une frappe, et seulement elles (🐞 185).
    frappe: Histogramme,
    /// Le plus long texte que ces frappes ont trouvé, en caractères.
    caracteres_max: u64,
    postes: Vec<(&'static str, Histogramme)>,
}

/// **Les postes qui expliquent qu'une image ordinaire dépasse le plancher** (POSTES-1) : le plus
/// petit ensemble — du plus cher au moins cher — sans lequel elle y tiendrait, c'est-à-dire dont
/// les médianes couvrent son **excès**.
///
/// Couvrir sa médiane entière, ma première règle, les prenait presque tous : les marques de
/// mesure se ferment l'une l'autre, donc les postes d'une image se somment à sa durée. Aucun
/// nombre n'est choisi : l'excès est la médiane moins le plancher de la charte.
fn postes_qui_expliquent(
    postes: &[(&'static str, Histogramme)],
    exces_us: u32,
) -> Vec<(&'static str, u32, u32)> {
    let mut tries: Vec<(&'static str, u32, u32)> = postes
        .iter()
        .map(|(nom, h)| (*nom, h.centile(0.5), h.centile(0.99)))
        .filter(|(_, median, _)| *median > 0)
        .collect();
    tries.sort_by_key(|(_, median, _)| std::cmp::Reverse(*median));
    let mut couvert = 0u64;
    tries
        .into_iter()
        .take_while(|(_, median, _)| {
            let avant = couvert;
            couvert += u64::from(*median);
            avant < u64::from(exces_us)
        })
        .collect()
}

impl BoiteNoire {
    /// **Ouvre la boîte noire d'une session** dans `dossier` — celui de l'application —, après
    /// avoir relu la session d'avant, dont le bilan est rendu.
    pub fn ouvrir(dossier: &Path) -> std::io::Result<(Self, Option<bilan::Bilan>)> {
        Self::ouvrir_avec(
            dossier,
            crate::plateforme::journal::plantages_depuis,
            crate::plateforme::sortie::lire,
        )
    }

    /// [`Self::ouvrir`], avec ce que le système a noté donné par qui l'appelle : les épreuves
    /// donnent le leur.
    fn ouvrir_avec(
        dossier: &Path,
        systeme: impl FnOnce(u64) -> Vec<crate::plateforme::journal::Evenement>,
        sorties: impl FnOnce() -> Vec<crate::plateforme::sortie::Sortie>,
    ) -> std::io::Result<(Self, Option<bilan::Bilan>)> {
        let boite = fichiers::preparer(dossier)?;
        let demarrage = sondes::demarrage_de_l_appareil_ms();
        let precedente = bilan::ranger(&boite, demarrage, systeme, sorties);
        let epoque = sondes::maintenant_ms();
        let nom = fichiers::nom_de_session(epoque, std::process::id());
        let chemin = boite.join(nom);
        let mut o = OpenOptions::new();
        o.create(true).append(true);
        // Tenue seule : un autre Glucose qui se lance la sait vivante, et ne la prend pas pour
        // une session interrompue.
        let fichier =
            crate::persist::verrou::ouvrir_seul(&mut o, &chemin).map_err(std::io::Error::other)?;
        let depart = Instant::now();
        let (vers, recu) = channel();
        let fil = std::thread::Builder::new()
            .name("boite-noire".into())
            .spawn(move || ecrire(fichier, recu, depart))?;
        let b = Self {
            vers: Some(vers),
            fil: Some(fil),
            depart,
            episode: None,
            pire_us: 0,
            memoire: (None, None),
            attente: &[],
            chemin,
        };
        b.envoyer(Enregistrement::Debut {
            epoque_ms: epoque,
            version: env!("CARGO_PKG_VERSION"),
            systeme: std::env::consts::OS,
            architecture: std::env::consts::ARCH,
            demarrage_appareil_ms: demarrage,
        });
        if let Some(p) = &precedente {
            b.envoyer(Enregistrement::Precedente {
                instant_ms: 0,
                fin: p.fin.nom(),
                appareil_redemarre: p.appareil_redemarre,
                duree_ms: p.duree_ms,
                batterie_pct: p.machine.batterie_pct,
                en_charge: p.machine.en_charge,
            });
            if let (Some(plantage), Some(v)) = (&p.plantage, &b.vers) {
                let _ = v.send(Ordre::Ligne(enregistrement::ligne_de_plantage(0, plantage)));
            }
            if let Some(fermeture) = p.sortie {
                b.envoyer(Enregistrement::Sortie {
                    instant_ms: 0,
                    fermeture,
                });
            }
        }
        Ok((b, precedente))
    }

    /// Le fichier de la session.
    pub fn chemin(&self) -> &Path {
        &self.chemin
    }

    fn instant_ms(&self) -> u64 {
        self.depart.elapsed().as_millis().min(u128::from(u64::MAX)) as u64
    }

    fn envoyer(&self, e: Enregistrement) {
        if let Some(v) = &self.vers {
            // Un fil tombé ne peut plus rien écrire : l'envoi raté n'a rien de plus à dire.
            let _ = v.send(Ordre::Ligne(e.ligne()));
        }
    }

    /// **Une image rendue**, pendant ce geste, qui a coûté `duree_us` — et chacun de ses postes,
    /// leurs noms et leurs durées dans l'ordre de la chronique.
    pub fn image(&mut self, geste: Geste, duree_us: u32, (noms, us): (&[&'static str], &[u32])) {
        let maintenant = self.instant_ms();
        if self.episode.as_ref().is_some_and(|e| e.geste != geste) {
            self.clore_l_episode(maintenant);
        }
        let episode = self.episode.get_or_insert_with(|| Episode {
            geste,
            debut_ms: maintenant,
            durees: Histogramme::nouveau(),
            travail: Histogramme::nouveau(),
            retard: Histogramme::nouveau(),
            frappe: Histogramme::nouveau(),
            caracteres_max: 0,
            postes: Vec::new(),
        });
        episode.durees.ajouter(duree_us);
        let attente: u32 = noms
            .iter()
            .zip(us)
            .filter(|(nom, _)| self.attente.contains(nom))
            .map(|(_, us)| *us)
            .fold(0, u32::saturating_add);
        episode.travail.ajouter(duree_us.saturating_sub(attente));
        // Les noms ne font que s'ajouter, dans la chronique : un rang garde son poste.
        for (rang, (nom, us)) in noms.iter().zip(us).enumerate() {
            if rang == episode.postes.len() {
                episode.postes.push((nom, Histogramme::nouveau()));
            }
            episode.postes[rang].1.ajouter(*us);
        }
        if duree_us > self.pire_us {
            self.pire_us = duree_us;
            self.envoyer(Enregistrement::Pire {
                instant_ms: maintenant,
                duree_us,
                geste: geste.nom(),
            });
        }
    }

    /// **L'image qui vient d'être rendue, la main l'attendait depuis `us`** (🐞 165).
    pub fn retard_de_la_main(&mut self, us: u32) {
        if let Some(e) = self.episode.as_mut() {
            e.retard.ajouter(us);
        }
    }

    /// **L'image qui vient d'être rendue suivait une frappe** (🐞 185), dans un texte de
    /// `caracteres` ; `duree_us` va de la touche à la fin de l'image (🐞 431). Elle compte à part, et le curseur qui clignote n'y entre jamais.
    pub fn frappe(&mut self, duree_us: u32, caracteres: u64) {
        if let Some(e) = self.episode.as_mut() {
            e.frappe.ajouter(duree_us);
            e.caracteres_max = e.caracteres_max.max(caracteres);
        }
    }

    fn clore_l_episode(&mut self, maintenant: u64) {
        let Some(e) = self.episode.take() else {
            return;
        };
        let median_us = e.durees.centile(0.5);
        self.envoyer(Enregistrement::Episode {
            instant_ms: e.debut_ms,
            duree_ms: maintenant.saturating_sub(e.debut_ms),
            geste: e.geste.nom(),
            images: e.durees.compte(),
            median_us,
            p99_us: e.durees.centile(0.99),
            pire_us: e.durees.pire(),
            travail_us: (e.travail.centile(0.5), e.travail.centile(0.99)),
            retard_main_us: (e.retard.compte() > 0)
                .then(|| (e.retard.centile(0.5), e.retard.pire())),
            frappe: (e.frappe.compte() > 0).then(|| enregistrement::Frappe {
                frappes: e.frappe.compte(),
                median_us: e.frappe.centile(0.5),
                p99_us: e.frappe.centile(0.99),
                pire_us: e.frappe.pire(),
                caracteres_max: e.caracteres_max,
            }),
        });
        // **POSTES-1 — un épisode plus lent que le plancher dit où son temps est parti.** Sur
        // une machine qu'on ne possède pas — un téléphone, 19 ms par image en déplaçant la vue
        // —, la durée seule ne désignait aucun coupable. Au-dessous du plancher, rien : il n'y a
        // rien à expliquer, et le poids d'une session reste celui d'aujourd'hui.
        //
        // C'est son **travail** qui se juge, sans l'attente de l'écran (🐞 164) : à 60 Hz sous `fifo`, une image dure 16,7 ms
        // quoi qu'elle coûte, et chaque épisode d'un téléphone écrivait ses postes, l'attente en tête (fiche 593).
        let plancher = u32::try_from(crate::cadence::BUDGET_TOTAL.as_micros()).unwrap_or(u32::MAX);
        let exces = e.travail.centile(0.5).saturating_sub(plancher);
        let mut postes = e.postes;
        postes.retain(|(nom, _)| !self.attente.contains(nom));
        for (nom, median_us, p99_us) in postes_qui_expliquent(&postes, exces) {
            self.envoyer(Enregistrement::Poste(enregistrement::Poste {
                instant_ms: e.debut_ms,
                geste: e.geste.nom(),
                nom,
                median_us,
                p99_us,
            }));
        }
    }

    /// **Un signe de vie du pavé**, à l'instant où il a eu lieu — il peut attendre l'image
    /// suivante pour arriver ici, son heure ne change pas.
    pub fn signe_du_pave(&self, signe: crate::plateforme::pave::Signe) {
        let instant = signe.quand.saturating_duration_since(self.depart);
        self.envoyer(Enregistrement::Pave {
            instant_ms: instant.as_millis().min(u128::from(u64::MAX)) as u64,
            quoi: signe.quoi,
            valeur: signe.valeur,
        });
    }

    /// **La carte graphique qui présente** (fiche 60), à l'instant où elle s'ouvre.
    /// Sa façon de présenter dit aussi ce que ses images attendront de l'écran (🐞 164).
    pub fn carte(&mut self, carte: enregistrement::Carte) {
        self.attente = match carte.presentation {
            Some(_) => &ATTENTE_DE_L_ECRAN,
            None => &[],
        };
        self.envoyer(Enregistrement::Carte {
            instant_ms: self.instant_ms(),
            carte,
        });
    }

    /// **Glucose passe en arrière-plan, ou en revient** (BOITE-ANDROID, fiche 65). Passer
    /// derrière attend que la ligne soit sur le disque : le système peut tuer l'application
    /// l'instant d'après, sans rien dire.
    pub fn plan(&self, arriere: bool) {
        let instant_ms = self.instant_ms();
        if arriere {
            self.envoyer(Enregistrement::ArrierePlan { instant_ms });
            self.synchroniser();
        } else {
            self.envoyer(Enregistrement::PremierPlan { instant_ms });
        }
    }

    /// **Ce que Glucose occupe, et ce que la machine laisse** (MEMOIRE-1, fiche 66), écrit
    /// quand c'est un record — l'empreinte la plus haute de la session, ou ce qui reste le plus
    /// bas —, ou quand on le demande (`forcer`, après une alerte du système).
    ///
    /// La règle de [`Enregistrement::Pire`] : aucune période n'est choisie. Une session qui
    /// tient sa mémoire écrit quelques lignes au début, puis plus rien ; une session qui gonfle
    /// les écrit marche après marche — exactement ce qu'un téléphone figé n'a pas pu dire.
    pub fn memoire(&mut self, occupation: enregistrement::Occupation, forcer: bool) {
        let (haut, bas) = self.memoire;
        let plus_haut = occupation
            .processus_mo
            .is_some_and(|p| haut.is_none_or(|h| p > h));
        let plus_bas = occupation
            .disponible_mo
            .is_some_and(|d| bas.is_none_or(|b| d < b));
        if plus_haut {
            self.memoire.0 = occupation.processus_mo;
        }
        if plus_bas {
            self.memoire.1 = occupation.disponible_mo;
        }
        if forcer || plus_haut || plus_bas {
            self.envoyer(Enregistrement::Memoire {
                instant_ms: self.instant_ms(),
                occupation,
            });
        }
    }

    /// **Le système demande de rendre de la mémoire** (MEMOIRE-2). Sans attendre le disque :
    /// derrière une autre application, la ligne `arriere_plan`, elle, l'a attendu — c'est elle
    /// qui dit comment la session finit.
    pub fn alerte_memoire(&self, arriere_plan: bool) {
        self.envoyer(Enregistrement::AlerteMemoire {
            instant_ms: self.instant_ms(),
            arriere_plan,
        });
    }

    /// Attend que tout ce qui a été confié soit sur le disque.
    pub fn synchroniser(&self) {
        let (reponse, attente) = channel();
        if let Some(v) = &self.vers {
            if v.send(Ordre::Synchroniser(reponse)).is_ok() {
                let _ = attente.recv();
            }
        }
    }

    /// **La fin propre** : l'épisode en cours, puis la ligne qui dit que la session a fini
    /// comme on la ferme.
    pub fn clore(mut self) {
        let maintenant = self.instant_ms();
        self.clore_l_episode(maintenant);
        self.envoyer(Enregistrement::Fin {
            instant_ms: maintenant,
        });
    }

    /// **Le témoin des paniques** : chacune — de n'importe quel fil — laisse une ligne qui dit
    /// où elle a eu lieu. Pour l'application seulement : le crochet vaut pour tout le processus.
    pub fn temoigner_des_paniques(&self) {
        let Some(v) = &self.vers else {
            return;
        };
        if let Ok(mut t) = TEMOIN.lock() {
            *t = Some((v.clone(), self.depart));
        }
        static UNE_FOIS: std::sync::Once = std::sync::Once::new();
        UNE_FOIS.call_once(|| {
            let precedent = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |info| {
                temoigner(info);
                precedent(info);
            }));
        });
    }
}

/// Ce que le témoin des paniques tient : où écrire, et depuis quand la session dure.
static TEMOIN: Mutex<Option<(Sender<Ordre>, Instant)>> = Mutex::new(None);

fn temoigner(info: &std::panic::PanicHookInfo<'_>) {
    let Ok(t) = TEMOIN.lock() else {
        return;
    };
    let (Some((v, depart)), Some(lieu)) = (t.as_ref(), info.location()) else {
        return;
    };
    let instant = depart.elapsed().as_millis().min(u128::from(u64::MAX)) as u64;
    let principal = std::thread::current().name() == Some("main");
    let ligne = enregistrement::ligne_de_panique(instant, lieu.file(), lieu.line(), principal);
    let _ = v.send(Ordre::Ligne(ligne));
}

impl Drop for BoiteNoire {
    fn drop(&mut self) {
        let maintenant = self.instant_ms();
        self.clore_l_episode(maintenant);
        // Le témoin tient une copie de l'envoyeur : tant qu'elle vit, le fil ne s'arrêterait
        // jamais. On la reprend d'abord.
        if let Ok(mut t) = TEMOIN.lock() {
            if t.as_ref().is_some_and(|(_, d)| *d == self.depart) {
                *t = None;
            }
        }
        // Lâcher l'envoyeur réveille le fil une dernière fois : il écrit ce qui reste,
        // synchronise, et s'arrête.
        self.vers = None;
        if let Some(f) = self.fil.take() {
            let _ = f.join();
        }
    }
}

/// **Le fil d'écriture.** Il dort tant que rien n'arrive ; réveillé, il écrit tout ce qui
/// attend, l'état de la machine s'il a changé, puis synchronise le disque.
fn ecrire(mut fichier: crate::persist::verrou::Tenu, recu: Receiver<Ordre>, depart: Instant) {
    let mut machine = None;
    while let Ok(premier) = recu.recv() {
        let mut lot = String::new();
        let mut attendent = Vec::new();
        for ordre in std::iter::once(premier).chain(recu.try_iter()) {
            match ordre {
                Ordre::Ligne(l) => lot.push_str(&l),
                Ordre::Synchroniser(r) => attendent.push(r),
            }
        }
        let etat = sondes::etat_de_la_machine();
        if machine != Some(etat) {
            machine = Some(etat);
            let instant_ms = depart.elapsed().as_millis().min(u128::from(u64::MAX)) as u64;
            lot.push_str(
                &Enregistrement::Machine {
                    instant_ms,
                    batterie_pct: etat.batterie_pct,
                    en_charge: etat.en_charge,
                }
                .ligne(),
            );
        }
        if fichier.write_all(lot.as_bytes()).is_err() {
            return;
        }
        let _ = crate::persist::pousser::son_contenu(&fichier);
        for r in attendent {
            let _ = r.send(());
        }
    }
}

impl Chronique {
    /// **Ouvre la boîte noire** de la session dans le dossier de l'application, et rend le bilan
    /// de la session d'avant. Appelée par l'application seule : les épreuves créent des
    /// centaines de chroniques, et aucune ne doit écrire chez l'utilisateur.
    pub fn ouvrir_la_boite_noire(&mut self, dossier: &Path) -> Option<bilan::Bilan> {
        match BoiteNoire::ouvrir(dossier) {
            Ok((b, precedente)) => {
                self.boite = Some(b);
                precedente
            }
            Err(e) => {
                crate::dire_erreur!("[Glucose] boîte noire non ouverte : {e}");
                None
            }
        }
    }

    /// Glucose passe en arrière-plan, ou en revient — pour la boîte noire si elle est ouverte.
    pub fn noter_le_plan(&self, arriere: bool) {
        if let Some(b) = &self.boite {
            b.plan(arriere);
        }
    }

    /// Ce que Glucose occupe et ce que la machine laisse, pour la boîte noire si elle est
    /// ouverte (MEMOIRE-1).
    pub fn noter_la_memoire(&mut self, occupation: enregistrement::Occupation, forcer: bool) {
        if let Some(b) = self.boite.as_mut() {
            b.memoire(occupation, forcer);
        }
    }

    /// Ce que la machine fait, pour la boîte noire si elle est ouverte (CHARGE-1).
    pub fn noter_la_charge(&self, charge: enregistrement::Charge) {
        if let Some(b) = &self.boite {
            b.envoyer(Enregistrement::Charge {
                instant_ms: b.instant_ms(),
                charge,
            });
        }
    }

    /// Ce que le lancement a rouvert, pour la boîte noire si elle est ouverte (REPRISE-1).
    pub fn noter_la_reprise(&self, reprise: enregistrement::Reprise) {
        if let Some(b) = &self.boite {
            b.envoyer(Enregistrement::Reprise {
                instant_ms: b.instant_ms(),
                reprise,
            });
        }
    }

    /// Le système demande de rendre de la mémoire, pour la boîte noire si elle est ouverte
    /// (MEMOIRE-2).
    pub fn noter_l_alerte_memoire(&self, arriere_plan: bool) {
        if let Some(b) = &self.boite {
            b.alerte_memoire(arriere_plan);
        }
    }

    /// Un signe de vie du pavé, pour la boîte noire si elle est ouverte.
    pub fn signe_du_pave(&mut self, signe: crate::plateforme::pave::Signe) {
        if let Some(b) = &self.boite {
            b.signe_du_pave(signe);
        }
    }

    /// La carte graphique qui présente, pour la boîte noire si elle est ouverte (fiche 60).
    pub fn noter_la_carte(&mut self, carte: enregistrement::Carte) {
        if let Some(b) = self.boite.as_mut() {
            b.carte(carte);
        }
    }

    /// La boîte noire de la session, si elle est ouverte.
    pub fn boite_noire(&self) -> Option<&BoiteNoire> {
        self.boite.as_ref()
    }

    /// **La fin propre** de la boîte noire, à la fermeture de l'application.
    pub fn clore_la_boite_noire(&mut self) {
        if let Some(b) = self.boite.take() {
            b.clore();
        }
    }
}

#[cfg(test)]
#[path = "boite_noire/attente_tests.rs"]
mod attente_tests;
#[cfg(test)]
mod tests;
