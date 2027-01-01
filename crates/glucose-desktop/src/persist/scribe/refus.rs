//! **Ce que le disque a refusé attend son tour** (🐞 278, fiche 530 § 8) : plein, retiré, coupé un instant, il refuse une
//! écriture ; elle reste ici, et repart dès qu'il accepte de nouveau. **Tant que quelque chose attend, rien n'est
//! « enregistré »**, et un canevas partagé ne promet pas à sa salle ce que le fichier n'a pas (🐞 270).
//!
//! # Deux files
//!
//! **Les textes** — gestes, vues, jalons, notes, frappe — gardent leur ordre : le premier refusé arrête les suivants. Une
//! entrée sautée faisait passer la suivante, intacte, pour abîmée : à la réouverture, tout ce qui suivait ne se montrait plus.
//!
//! **Les images** attendent à part : trop grosse pour la place qui reste, une photo n'arrête personne. Le geste qui la pose
//! ne porte que sa clé ; ses octets se lisent où qu'ils soient dans le fichier.
//!
//! # Rien n'est écrit avant d'être poussé
//!
//! Le système peut prendre des octets, échouer à les pousser, et répondre « fait » la fois suivante. Ce qui s'est écrit
//! depuis la dernière poussée réussie se garde donc ici : si elle échoue, le fichier **revient** à ce qu'elle avait
//! poussé, et ces ordres reprennent la tête de leur file. Des ordres, pas des octets : une photo déposée y tient son
//! chemin, jamais son poids.

use super::bout::Point;
use super::chute::{tenter, Chute, Remplace, NE_S_ECRIT_PAS};
use super::neuves::Neuves;
use super::octets::{lire_les_octets, poids, Octets};
use super::{Ordre, Plume, Synchronise};
use crate::persist::objets::Objets;
use crate::plateforme::Reveil;
use glucose_core::persist::histoire::{nature, Chaine, Saisie};
use std::collections::VecDeque;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// De quoi réveiller la boucle quand le disque refuse, puis quand il accepte : l'écran le dit tant que cela dure.
static REVEIL: OnceLock<Reveil> = OnceLock::new();

pub fn brancher(reveil: Reveil) {
    let _ = REVEIL.set(reveil);
}

pub(super) fn reveiller() {
    if let Some(reveil) = REVEIL.get() {
        reveil();
    }
}

/// Entre deux essais, quand personne n'écrit plus rien : le temps qu'on libère de la place ou qu'on rebranche une clé.
const RESSAI: Duration = Duration::from_secs(1);
/// Une image refusée a rempli le disque avant de s'en retirer : ses essais s'espacent, du simple au double, jusque-là.
const RESSAI_LOURD: Duration = Duration::from_secs(60);

/// Pourquoi un ordre ne s'est pas écrit.
pub(super) enum Refus {
    /// Le disque : le même ordre s'y écrira plus tard.
    Disque(String),
    /// Lui-même : une image vide, illisible, jamais arrivée. L'attendre n'y changerait rien.
    Lui(String),
}

/// Ce que la file du scribe donne.
pub(super) enum Venu {
    Ordres(Vec<Ordre>),
    /// Rien, mais il y a de quoi réessayer.
    Rien,
    /// Plus personne n'écrira.
    Fin,
}

/// Une image à sceller, telle qu'on l'a confiée.
pub(super) struct Image {
    pub cle: String,
    pub octets: Octets,
}

/// Ce qui attend, et de quoi revenir en arrière.
pub(super) struct Attente {
    pub textes: VecDeque<Ordre>,
    pub photos: VecDeque<Image>,
    /// Celles que le disque n'a pas encore vues ([`super::neuves`]).
    pub neuves: Neuves,
    /// La saisie à garder une fois tout écrit, accrochée au point où elle est arrivée.
    pub saisie_due: Option<Option<(Chaine, Saisie)>>,
    /// Écrit depuis la dernière poussée réussie, les images neuves que le fichier y a gagnées, et où elle l'avait laissé.
    pub depuis: Vec<Ordre>,
    pub neufs: Vec<[u8; 32]>,
    pub sur: Point,
    /// Les images qu'il porte et qui ne s'y lisent pas encore : écrites, puis poussées.
    pub a_pousser: Vec<(String, [u8; 32])>,
    pub scellees: VecDeque<(String, [u8; 32])>,
    /// Pourquoi : la poussée, les textes, les images — celles-ci avec le poids de la plus petite refusée.
    pub poussee: Option<String>,
    /// Un autre programme a pris le nom du fichier ([`super::remplace`]) : ce qui s'y écrit ne sera plus à personne.
    pub pris: Option<String>,
    /// Le fichier est lâché, le temps d'être remplacé : rien ne s'y écrit ([`super::chute`]).
    pub remplace: Option<Remplace>,
    /// Après une faute, rien ne se rejoue avant ; et combien durera le prochain repos.
    repos: Option<Instant>,
    apres: Duration,
    /// Le dernier tour n'est pas allé au bout : même sans rien en file, rien n'est sûr.
    pub tour_tombe: bool,
    textes_refuses: Option<String>,
    images_refusees: Option<(u64, String)>,
    /// Combien d'images refusées ont été réessayées, et jusqu'où va le tour d'essais en cours ([`super::neuves`]).
    pub essais: u64,
    pub jusqu_a: u64,
    /// Ce tour est fini et il en reste : à l'abri de retenter ce qu'il avait refusé.
    pub essayees: bool,
    /// Un instantané refusé s'est abandonné : il se redemandera.
    instantane_du: bool,
    /// Ce qui s'est déjà dit : rien, une image qui attend, des textes.
    dit: u8,
    prochaine: Instant,
    pause: Duration,
    /// La file des textes n'est plus celle que l'abri tient.
    pub changee: bool,
}

impl Attente {
    pub(super) fn nouvelle(sur: Point) -> Self {
        Self {
            textes: VecDeque::new(),
            photos: VecDeque::new(),
            neuves: Neuves::default(),
            saisie_due: None,
            depuis: Vec::new(),
            neufs: Vec::new(),
            sur,
            a_pousser: Vec::new(),
            scellees: VecDeque::new(),
            poussee: None,
            pris: None,
            remplace: None,
            repos: None,
            apres: RESSAI,
            tour_tombe: false,
            textes_refuses: None,
            images_refusees: None,
            essais: 0,
            jusqu_a: 0,
            essayees: false,
            instantane_du: false,
            dit: 0,
            prochaine: Instant::now(),
            pause: RESSAI,
            changee: false,
        }
    }

    /// Combien d'écritures attendent le disque, la frappe à garder comprise.
    pub(super) fn combien(&self) -> usize {
        let un = usize::from;
        let a_part = un(self.saisie_due.is_some()) + un(self.pris.is_some());
        let a_part = a_part + un(self.remplace.is_some()) + un(self.tour_tombe);
        // Rien n'y reste d'un tour à l'autre, sauf un retour en arrière lui-même tombé.
        self.textes.len() + self.photos.len() + self.depuis.len() + a_part
    }

    /// Ce niveau de refus ne s'est-il pas encore dit ?
    pub(super) fn c_est_nouveau(&mut self, niveau: u8) -> bool {
        niveau > std::mem::replace(&mut self.dit, niveau)
    }

    /// Une faute : on souffle avant de rejouer.
    pub(super) fn se_reposer(&mut self) {
        self.repos = Some(Instant::now() + self.apres);
        self.apres = (self.apres * 2).min(RESSAI_LOURD);
    }

    pub(super) fn en_repos(&self) -> bool {
        self.repos.is_some_and(|fin| Instant::now() < fin)
    }

    /// On demande maintenant.
    pub(super) fn lever_le_repos(&mut self) {
        self.repos = None;
    }

    /// Le moment de réessayer ce qui pèse est-il venu ?
    pub(super) fn c_est_l_heure(&self) -> bool {
        Instant::now() >= self.prochaine
    }

    /// Tout, jusqu'à ce point, est sur le disque.
    pub(super) fn pousse(&mut self, sur: Point) {
        self.sur = sur;
        self.neufs.clear();
        self.depuis.clear();
        self.scellees.extend(self.a_pousser.drain(..));
        if self.photos.is_empty() && !self.instantane_du {
            self.pause = RESSAI;
        }
    }

    pub(super) fn reporter(&mut self) {
        self.prochaine = Instant::now() + self.pause;
        self.pause = (self.pause * 2).min(RESSAI_LOURD);
    }

    /// **Chaque image refusée retrouve sa chance**, une à une, entre deux tours. Rend l'essai où toutes l'auront eue.
    pub(super) fn reessayer(&mut self) -> u64 {
        self.images_refusees = None;
        self.jusqu_a = self.jusqu_a.max(self.essais + self.photos.len() as u64);
        self.jusqu_a
    }

    pub(super) fn a_reessayer(&self) -> bool {
        self.essais < self.jusqu_a && !self.photos.is_empty()
    }

    /// Les images qui précédaient cette demande ont-elles toutes eu leur tour ?
    pub(super) fn mure(&self, d: &Demande) -> bool {
        self.neuves.passees(d.rang) && (self.essais >= d.essais || !self.a_reessayer())
    }

    /// Pourquoi quelque chose attend.
    fn pourquoi(&self) -> String {
        let images = self.images_refusees.as_ref().map(|(_, e)| e);
        let remplace = self.remplace.as_ref().map(|r| &r.raison);
        let tour = self.tour_tombe.then(|| NE_S_ECRIT_PAS.to_string());
        let raison = (self.pris.as_ref())
            .or(remplace)
            .or(self.poussee.as_ref())
            .or(self.textes_refuses.as_ref())
            .or(images);
        raison
            .cloned()
            .or(tour)
            .unwrap_or_else(|| "le disque refuse".into())
    }

    /// Tout ce qu'on a confié est-il écrit ?
    pub(super) fn tout(&self) -> Result<(), String> {
        self.rien_n_attend(self.combien())
    }

    /// Et le document seul, sans le texte en cours de frappe, qui se garde à côté ?
    fn le_document(&self) -> Result<(), String> {
        self.rien_n_attend(self.combien() - usize::from(self.saisie_due.is_some()))
    }

    /// La réponse à qui attendait cela ; `textes` : si l'histoire y est, au bout de ce tour.
    pub(super) fn repondre(
        &self,
        quoi: Attendu,
        textes: &Result<(), String>,
    ) -> Result<(), String> {
        match quoi {
            Attendu::Textes => textes.clone(),
            Attendu::Document => self.le_document(),
            Attendu::Tout => self.tout(),
        }
    }

    fn rien_n_attend(&self, combien: usize) -> Result<(), String> {
        match combien {
            0 => Ok(()),
            _ => Err(self.pourquoi()),
        }
    }
}

/// **Ce que doit avoir le disque** pour répondre à qui attend la fin d'un tour.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Attendu {
    /// L'histoire : elle se lit sans les images.
    Textes,
    /// Le document, images comprises. Le texte en cours de frappe, gardé à part, n'en est pas : son dossier peut le refuser
    /// quand le document, lui, est écrit (🐞 289).
    Document,
    /// Tout, la frappe aussi.
    Tout,
}

/// Quelqu'un attend que le disque ait cela, images comprises jusqu'à ce rang ([`Neuves::passees`]) ; zéro, sans elles.
pub(super) struct Demande {
    pub reponse: Sender<Result<(), String>>,
    pub quoi: Attendu,
    pub rang: u64,
    /// Et celles que le disque avait refusées, jusqu'à cet essai ([`Attente::reessayer`]).
    pub essais: u64,
}

pub(super) type Attentes = Vec<Demande>;

fn est_un_instantane(ordre: &Ordre) -> bool {
    matches!(ordre, Ordre::Entree { nature, .. } if *nature == nature::INSTANTANE)
}

impl Plume {
    /// Les prochains ordres. Ce qui a été refusé se réessaie de lui-même : sans cela, le scribe dormait jusqu'au geste
    /// suivant, et Glucose tué entre-temps perdait ce que le disque aurait pris.
    /// `presse` : une image vient de s'écrire, le tour suivant la pousse.
    pub(super) fn attendre(&self, recu: &Receiver<Vec<Ordre>>, presse: bool) -> Venu {
        let a = &self.attente;
        if presse {
            return match recu.try_recv() {
                Ok(ordres) => Venu::Ordres(ordres),
                Err(TryRecvError::Empty) => Venu::Rien,
                Err(TryRecvError::Disconnected) => Venu::Fin,
            };
        }
        let pause = match (a.combien(), a.photos.len()) {
            (0, _) => return recu.recv().map_or(Venu::Fin, Venu::Ordres),
            (n, images) if n == images => a.prochaine.saturating_duration_since(Instant::now()),
            _ => RESSAI,
        };
        let repos = a
            .repos
            .map(|fin| fin.saturating_duration_since(Instant::now()));
        let pause = pause.max(repos.unwrap_or_default());
        match recu.recv_timeout(pause) {
            Ok(ordres) => Venu::Ordres(ordres),
            Err(RecvTimeoutError::Timeout) => Venu::Rien,
            Err(RecvTimeoutError::Disconnected) => Venu::Fin,
        }
    }

    /// **Écrit cet ordre, après ceux qui attendent déjà.** L'erreur est la sienne : ce que le disque refuse, la fin du tour
    /// le dira.
    pub(super) fn a_la_suite(&mut self, ordre: Ordre) -> Result<(), String> {
        self.retenir_ce_qui_compte(&ordre);
        if let Ordre::Sceller { cle, octets } = ordre {
            self.mettre_a_part(Image { cle, octets });
            return Ok(());
        }
        let a = &mut self.attente;
        // De deux frappes à garder, la dernière dit tout.
        if let (Ordre::Saisie(_), Some(Ordre::Saisie(_))) = (&ordre, a.textes.back()) {
            a.textes.pop_back();
        }
        a.textes.push_back(ordre);
        a.changee = true;
        // D'autres attendent : le tour réessaiera une fois pour tous.
        if a.textes.len() == 1 {
            self.ecrire_les_textes();
        }
        Ok(())
    }

    /// **Écrit les textes qui attendent, dans l'ordre**, jusqu'au premier refusé.
    pub(super) fn ecrire_les_textes(&mut self) {
        self.revenir_si_la_poussee_a_rate();
        if self.attente.en_repos() {
            return;
        }
        self.attente.textes_refuses = None;
        let mut toujours = false;
        while let Some(ordre) = self.attente.textes.pop_front() {
            let ecrit = match ordre {
                // Accrochée ici, au dernier geste écrit avant elle : elle a pu attendre avec lui.
                Ordre::Saisie(s) => {
                    self.attente.saisie_due = Some(s.map(|s| (self.dernier_geste, s)));
                    self.attente.changee = true;
                    continue;
                }
                ref autre => self.sous_filet(|p| p.ecrire_un_texte(autre)),
            };
            let tombe = ecrit.is_err();
            match ecrit.unwrap_or_else(|Chute| Err(NE_S_ECRIT_PAS.to_string())) {
                Ok(()) => self.attente.depuis.push(ordre),
                // Il pèse le document entier, et tout est déjà dans les gestes : il ne les arrête pas.
                Err(_) if est_un_instantane(&ordre) && !self.poussee_ratee => {
                    self.attente.instantane_du = true;
                    self.attente.reporter();
                }
                Err(e) => {
                    self.attente.textes.push_front(ordre);
                    self.attente.textes_refuses = Some(e);
                    if tombe {
                        toujours = true;
                        self.attente.se_reposer();
                    }
                    break;
                }
            }
            self.attente.changee = true;
        }
        // Une fois, au bout : qui le lit pendant un nouvel essai le croirait écrit.
        self.tombe.store(toujours, Ordering::Release);
        self.revenir_si_la_poussee_a_rate();
    }

    fn ecrire_un_texte(&mut self, ordre: &Ordre) -> Result<(), String> {
        match ordre {
            Ordre::Entree { nature, contenu } => self.entree(*nature, contenu),
            Ordre::Geste(g) => self.geste(g),
            Ordre::Ajuste(contenu) => self.entree(nature::INSTANTANE, contenu),
            _ => Ok(()),
        }
    }

    /// Le disque refuse cette image : elle attend, et n'arrête personne.
    pub(super) fn refusee(&mut self, image: Image) {
        if self.attente.photos.is_empty() {
            self.attente.reporter();
        }
        self.attente.photos.push_back(image);
    }

    pub(super) fn sceller_une(&mut self, image: &Image) -> Result<(), Refus> {
        if self.poussee_ratee {
            return Err(Refus::Disque(self.attente.pourquoi()));
        }
        self.une_image_sous_filet(&image.cle, |p| p.sceller_celle_ci(image))
    }

    fn sceller_celle_ci(&mut self, image: &Image) -> Result<(), Refus> {
        let poids = poids(&image.octets);
        if let Some((_, e)) = (self.attente.images_refusees.as_ref()).filter(|(p, _)| poids >= *p) {
            return Err(Refus::Disque(e.clone()));
        }
        let octets = match lire_les_octets(&image.cle, &image.octets) {
            Ok(o) => o,
            // Sur la même clé débranchée que le document, peut-être : elle reviendra avec lui.
            Err(e) if !self.attente.textes.is_empty() || !self.chemin.exists() => {
                return Err(Refus::Disque(e))
            }
            Err(e) => return Err(Refus::Lui(e)),
        };
        let fait = self.sceller(&image.cle, &octets);
        if let Err(Refus::Disque(e)) = &fait {
            self.attente.images_refusees = Some((octets.len() as u64, e.clone()));
        }
        fait
    }

    pub(super) fn scellee(&mut self, Image { cle, octets }: Image) {
        self.attente.depuis.push(Ordre::Sceller { cle, octets });
    }

    /// **La fin d'un tour** : les textes qui attendent se réessaient, le fichier se pousse sur le disque, et alors seulement la frappe se
    /// range — une validation est sur le disque avant que le texte qu'elle remplace ne s'efface. Une image qui attend n'y
    /// change rien. Rend si **les textes** y sont ; `dire` : ce qui vient d'arriver, une fois.
    pub(super) fn finir_le_tour(
        &mut self,
        objets: &Objets,
        dire: impl Fn(&str),
        maintenant: bool,
    ) -> Result<(), String> {
        #[cfg(test)]
        super::chute::tomber_a(super::chute::Lieu::Tour);
        if self.rouvrir(objets).is_ok() {
            self.verifier_son_nom(objets);
        }
        self.dues.pousser();
        self.ecrire_les_textes();
        if (maintenant || self.attente.c_est_l_heure())
            && self.attente.textes.is_empty()
            && std::mem::take(&mut self.attente.instantane_du)
        {
            self.poids.redevoir();
        }
        let fin = self.synchroniser();
        self.montrer_les_scellees(objets);
        self.oublier_les_dues();
        let rangee = match (&fin, self.attente.saisie_due.take()) {
            // Celle qui fait tomber ne s'attend pas : la touche suivante la dira mieux.
            (Ok(jeton), Some(s)) => match tenter(|| self.garder(s.clone(), jeton)) {
                Ok(fait) => fait.inspect_err(|_| self.attente.saisie_due = Some(s)),
                Err(Chute) => {
                    dire("ce que tu tapes n'est pas gardé en cas de coupure");
                    Ok(())
                }
            },
            (_, s) => {
                self.attente.saisie_due = s;
                Ok(())
            }
        };
        let raison = (fin.as_ref().err().cloned())
            .or(rangee.err())
            .or(self.attente.tout().err());
        // Une photo attend : dit. Que les textes attendent à leur tour est une autre nouvelle.
        let niveau = u8::from(raison.is_some()) + u8::from(fin.is_err());
        if let (Some(e), true) = (&raison, self.attente.c_est_nouveau(niveau)) {
            dire(e);
        }
        if niveau == 0 {
            self.attente.apres = RESSAI;
        }
        // L'histoire se relit par le nom du fichier : pris, elle serait celle d'un autre.
        match &self.attente.pris {
            Some(e) => Err(e.clone()),
            None => fin.map(drop),
        }
    }

    /// **Attend que le disque ait tout**, et rend la preuve que les textes y sont ; une image peut attendre encore.
    pub(super) fn synchroniser(&mut self) -> Result<Synchronise, String> {
        let pousse = self.pousser();
        self.revenir_si_la_poussee_a_rate();
        pousse?;
        match self.attente.textes.is_empty() {
            true => Ok(Synchronise(())),
            false => Err(self.attente.pourquoi()),
        }
    }

    /// **Une poussée ratée a pu perdre ce qu'elle portait** : le fichier revient à la dernière qui a réussi, et ce qui s'est
    /// écrit depuis reprend la tête de sa file.
    pub(super) fn revenir_si_la_poussee_a_rate(&mut self) {
        if !self.poussee_ratee {
            return;
        }
        #[cfg(test)]
        super::chute::tomber_a(super::chute::Lieu::Retour);
        self.revenir_a(self.attente.sur);
        while let Some(empreinte) = self.attente.neufs.pop() {
            self.objets.remove(&empreinte);
        }
        let a = &mut self.attente;
        a.a_pousser.clear();
        let en_file = a.photos.len();
        if let Some(s) = a.saisie_due.take() {
            if !a.textes.iter().any(|o| matches!(o, Ordre::Saisie(_))) {
                a.textes.push_front(Ordre::Saisie(s.map(|(_, s)| s)));
            }
        }
        while let Some(ordre) = a.depuis.pop() {
            match ordre {
                Ordre::Sceller { cle, octets } => a.photos.push_front(Image { cle, octets }),
                texte => a.textes.push_front(texte),
            }
        }
        if a.photos.len() > en_file {
            a.reporter();
            a.essayees = true;
        }
        a.changee = true;
        // Au bout seulement : tombé avant, il reste dû.
        self.poussee_ratee = false;
    }

    /// Ce document s'abandonne : rien de lui n'attend plus.
    pub(super) fn abandonner(&mut self) {
        let sur = self.point();
        self.attente = Attente::nouvelle(sur);
        self.ecrit = false;
        self.attente.saisie_due = Some(None);
        self.attente.changee = true;
        self.abri.oublier_les_images();
        self.dues.oublier(&self.fichier_de_saisie);
    }
}
