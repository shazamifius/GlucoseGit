//! **Le détourage, vu du geste** (DETOURER-1 à 3, fiche 121) : « Détourer » (la forme principale,
//! par l'IA) et « Retirer le fond uni » (exact, sans IA). Le calcul vit dans le noyau
//! ([`glucose_core::detourage`]) ; ce module lit la sélection, attend les pixels, confie le
//! travail à un fil, et pose le résultat.
//!
//! # Trois temps, l'écran vivant
//!
//! 1. **Les pixels natifs** de chaque image choisie sont attendus comme ceux de « Retirer les
//!    bordures » (ETAGES-1) : réclamés au magasin, l'écran continue de vivre.
//! 2. **Un fil par image**, l'une après l'autre (chacune prend déjà tous les cœurs qu'on lui
//!    laisse), réveille la boucle — sans qu'elle ait à repasser voir. Le curseur dit,
//!    pendant ce temps, qu'un travail se fait (`Progress`, le signe du système) : aucun message.
//! 3. **Le résultat se pose d'un seul geste**, une seule entrée d'annulation : chaque image reçoit
//!    une clé neuve, dont le magasin adopte les pixels et promet les octets au scribe (COLLER-3).
//!    Les octets d'avant restent dans le document : `Ctrl+Z` rend l'image d'origine, et une autre
//!    pose de la même photo n'a pas changé. Le co-working envoie les octets neufs avec le geste
//!    (B1, fiche 119).
//!
//! Une image changée, retirée ou verrouillée pendant le calcul n'est pas touchée : le geste ne
//! pose que ce qu'il a calculé sur ce qui est encore là.

use crate::app::GlucoseApp;
use crate::persist::objets::{Promesse, Source};
use crate::renderer::magasin::Original;
use std::collections::VecDeque;
use std::sync::mpsc::{self, TryRecvError};

/// Ce que le geste retire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Maniere {
    /// Tout sauf la forme principale, par le modèle (DETOURER-1, 2).
    FormePrincipale,
    /// La couleur du bord, exactement (DETOURER-3).
    FondUni,
}

/// Une image à détourer : où elle est, et la clé de ses octets au moment du geste.
struct Cible {
    id: String,
    src: String,
}

/// Une image détourée, prête à se poser.
struct Fait {
    id: String,
    src: String,
    rvba: Vec<u8>,
    taille: (u32, u32),
}

/// **Un détourage en cours** : l'original d'une image attendu, puis un fil pour elle, et la suivante.
pub struct Detourage {
    board: String,
    maniere: Maniere,
    /// Celles qui attendent leur tour. Leurs pixels ne se copient qu'à ce moment-là : une seule copie à la fois (🐞 546).
    cibles: VecDeque<Cible>,
    fil: Option<mpsc::Receiver<Option<Fait>>>,
    faits: Vec<Fait>,
    trop_grandes: usize,
    /// Celles dont le calcul est mort avant de répondre.
    perdues: usize,
}

impl Detourage {
    /// Le fil travaille : la boucle n'a pas à repasser, il la réveillera.
    pub fn au_travail(&self) -> bool {
        self.fil.is_some()
    }
}

impl GlucoseApp {
    /// **Détoure les images choisies**, ou retire leur fond uni — le menu d'une image, la palette.
    /// Un seul détourage à la fois : le suivant attend que celui-ci soit posé.
    pub(crate) fn detourer_la_selection(&mut self, maniere: Maniere) {
        if self.attentes.detourage.is_some() {
            return;
        }
        let board = self.store.project.active_board_id.clone();
        let cibles: VecDeque<Cible> = self
            .store
            .selected_image_ids
            .iter()
            .filter_map(|id| self.store.image(&board, id))
            .filter(|img| !img.locked)
            .filter_map(|img| {
                Some(Cible {
                    id: img.id.clone(),
                    src: img.src.clone()?,
                })
            })
            .collect();
        if cibles.is_empty() {
            return;
        }
        self.attentes.detourage = Some(Detourage {
            board,
            maniere,
            cibles,
            fil: None,
            faits: Vec::new(),
            trop_grandes: 0,
            perdues: 0,
        });
        self.update_cursor();
        self.poursuivre_le_detourage();
    }

    /// **Fait avancer le détourage** — à chaque image et à chaque réveil : une image après l'autre, chacune sur son fil, puis
    /// tout se pose. Un fil mort sans répondre a perdu la sienne, et la suivante part (🐞 546).
    pub(crate) fn poursuivre_le_detourage(&mut self) {
        if self.la_main_tient() {
            return;
        }
        loop {
            let Some(d) = self.attentes.detourage.as_mut() else {
                return;
            };
            if let Some(fil) = &d.fil {
                match fil.try_recv() {
                    Ok(rendu) => d.faits.extend(rendu),
                    Err(TryRecvError::Disconnected) => d.perdues += 1,
                    Err(TryRecvError::Empty) => return,
                }
                d.fil = None;
            }
            if !d.cibles.is_empty() {
                if self.lancer_l_image_suivante() {
                    return;
                }
                continue;
            }
            if let Some(fini) = self.attentes.detourage.take() {
                self.dire_ce_qui_garde_son_fond(&fini);
                self.poser_le_detourage(fini);
            }
            self.update_cursor();
            return;
        }
    }

    /// **L'image suivante part sur son fil**, si ses pixels natifs sont tenus ; sinon ils sont redemandés, et l'on repassera.
    /// Rend faux si elle sort du lot : trop grande, ou inconnue du magasin.
    fn lancer_l_image_suivante(&mut self) -> bool {
        let Some(d) = self.attentes.detourage.as_mut() else {
            return true;
        };
        let magasin = &mut self.renderer.magasin;
        let etat = d.cibles.front().and_then(|c| magasin.original(&c.src));
        if etat == Some(Original::EnRoute) {
            return true;
        }
        let Some(cible) = d.cibles.pop_front() else {
            return false;
        };
        if etat == Some(Original::TropGrand) {
            d.trop_grandes += 1;
        }
        let entree = magasin.cache.get(&cible.src);
        let Some(natif) = entree.and_then(|e| e.pyramide.native()) else {
            return false;
        };
        let (pixels, taille) = (natif.data().to_vec(), (natif.width(), natif.height()));
        let (envoi, recu) = mpsc::channel();
        let reveil = self.lancement.reveil.clone();
        let maniere = d.maniere;
        let lance = std::thread::Builder::new()
            .name("glucose-detourage".into())
            .spawn(move || {
                // Réveille la boucle à la fin, même si le calcul meurt : l'envoi est lâché avant lui.
                let _fin = Reveil(reveil);
                let envoi = envoi;
                let _ = envoi.send(detourer_une_image(maniere, cible, pixels, taille));
            });
        if lance.is_err() {
            d.perdues += 1;
            return false;
        }
        d.fil = Some(recu);
        true
    }

    /// Une image qui garde son fond le dit : trop grande pour la mémoire, ou son calcul n'a pas fini.
    fn dire_ce_qui_garde_son_fond(&mut self, d: &Detourage) {
        let dits = [
            (
                d.trop_grandes,
                trop_grandes_pour_detourer as fn(usize) -> String,
            ),
            (d.perdues, calcul_mort),
        ];
        let dits = dits.into_iter().filter(|(n, _)| *n > 0);
        let dit: Vec<String> = dits.map(|(n, dire)| dire(n)).collect();
        if !dit.is_empty() {
            self.ui.show_toast(dit.join(". "));
        }
    }

    /// **Pose les images détourées d'un seul geste.**
    fn poser_le_detourage(&mut self, d: Detourage) {
        let horloge = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        self.store.begin_live_edit();
        for (k, fait) in d.faits.into_iter().enumerate() {
            let encore = self
                .store
                .image(&d.board, &fait.id)
                .is_some_and(|img| !img.locked && img.src.as_deref() == Some(fait.src.as_str()));
            if !encore {
                continue;
            }
            let cle = format!("detouree:{horloge}:{k}");
            let (promesse, parole) = Promesse::nouvelle();
            self.disque.objets.poser(&cle, Source::Promise(promesse));
            if !self
                .renderer
                .magasin
                .adopter(&cle, fait.rvba, fait.taille, parole)
            {
                continue;
            }
            self.store
                .update_image(&d.board, &fait.id, |img| img.src = Some(cle));
        }
        self.store.end_live_edit();
        self.sonder();
    }
}

/// Le réveil de la boucle, donné en partant.
struct Reveil(Option<crate::app::lancement::Mandataire>);

impl Drop for Reveil {
    fn drop(&mut self) {
        if let Some(proxy) = &self.0 {
            let _ = proxy.send_event(());
        }
    }
}

fn calcul_mort(n: usize) -> String {
    match n {
        1 => "Une image n'a pas pu être détourée : elle garde son fond".into(),
        n => format!("{n} images n'ont pas pu être détourées : elles gardent leur fond"),
    }
}

fn trop_grandes_pour_detourer(n: usize) -> String {
    match n {
        1 => "Image trop grande pour la mémoire de cet appareil : elle garde son fond".into(),
        n => format!(
            "{n} images trop grandes pour la mémoire de cet appareil : elles gardent leur fond"
        ),
    }
}

/// **Une image détourée**, sur le fil : ses pixels natifs (prémultipliés) rendus droits, puis le
/// geste du noyau. `None` : rien à poser (un fond déjà transparent, un modèle illisible).
fn detourer_une_image(
    maniere: Maniere,
    cible: Cible,
    mut rvba: Vec<u8>,
    taille: (u32, u32),
) -> Option<Fait> {
    depremultiplier(&mut rvba);
    let (l, h) = (taille.0 as usize, taille.1 as usize);
    let rvba = match maniere {
        Maniere::FondUni => glucose_core::detourage::fond_uni::retirer(&rvba, (l, h))?,
        Maniere::FormePrincipale => {
            let modele = glucose_core::detourage::embarque()?;
            let fils = glucose_core::detourage::fils_disponibles();
            glucose_core::detourage::detourer(modele, &rvba, (l, h), fils)
        }
    };
    Some(Fait {
        id: cible.id,
        src: cible.src,
        rvba,
        taille,
    })
}

/// Les pixels du magasin sont prémultipliés ; le détourage lit des couleurs droites.
fn depremultiplier(rvba: &mut [u8]) {
    for p in rvba.as_chunks_mut::<4>().0 {
        let a = u16::from(p[3]);
        if a != 0 && a != 255 {
            for c in &mut p[..3] {
                *c = ((u16::from(*c) * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
}

#[cfg(test)]
#[path = "detourer/tests.rs"]
mod tests;
