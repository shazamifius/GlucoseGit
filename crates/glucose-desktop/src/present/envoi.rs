//! **Ce qui part vers la carte, par des tampons qui restent** (ENVOI-1, fiche 43).
//!
//! # Le défaut que ce module répare
//!
//! La carte s'ouvre avec l'allocateur au plus juste (`MemoryHints::MemoryUsage`, ETAGES-1) :
//! il ne réserve rien d'avance, et c'est ce qui rend la mémoire graphique aux applications
//! d'à côté. Mais ses blocs de mémoire visible du processeur font alors quatre mébioctets, et
//! `Queue::write_texture` range chaque envoi dans un tampon de transfert **neuf** : tout envoi
//! plus gros qu'un bloc reçoit une allocation dédiée, créée puis rendue au pilote à chaque
//! fois.
//!
//! Mesuré sur sa RTX (`bench_envoi`) : la couche du dessus entière — une Time Machine ouverte
//! en fait partir toutes les lignes, 11 Mo — coûtait **5,27 ms** au lieu de 1,20 ; un niveau de
//! photo neuf de 9 Mo, **3,69 ms** au lieu de 0,97. Sur le terrain, avec les images en vol,
//! `blit` et `soumettre` en portaient 10 et 9 à chaque image, panneau immobile.
//!
//! # Ce qui le remplace
//!
//! Des tampons de transfert qui **restent** : chacun a la taille de ce qu'il a porté la
//! première fois, et sert de nouveau dès que la carte a fini de le lire (`StagingBelt` de
//! wgpu, sans taille de tranche choisie — zéro : un tampon est ce qu'il porte). L'allocation
//! se paie une fois ; ensuite, un envoi ne coûte que la copie de ses octets. Ces tampons vivent
//! dans la mémoire du système, pas dans celle de la carte : la raison d'ETAGES-1 tient.
//!
//! Les copies s'enregistrent dans une commande à part, confiée à la carte d'un bloc
//! ([`Envoi::soumettre`]) **avant** la commande de l'image qui s'en sert, dans la même soumission :
//! la carte exécute les commandes d'une soumission dans l'ordre.

use crate::boite_noire::guet::{Appel, LE_GUET};
use std::collections::VecDeque;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// **Ce que Glucose attend une carte qui ne répond plus** avant de rendre la main : ce que `wgpu` attend lui-même une image de la
/// surface (`FRAME_TIMEOUT_MS`).
const PATIENCE: std::time::Duration = std::time::Duration::from_secs(1);

/// La variable d'instrument : après tant d'envois, la carte se perd, pour essayer ce chemin sans pilote malade.
const PERDRE: &str = "GLUCOSE_PERDRE_LA_CARTE";

/// Où une copie vers une texture peut commencer dans un tampon : au début d'un texel, soit
/// quatre octets pour les textures RGBA de huit bits que Glucose envoie.
const DEBUT_D_UN_TEXEL: wgpu::BufferSize = match wgpu::BufferSize::new(4) {
    Some(n) => n,
    None => unreachable!(),
};

/// Les envois d'une image, préparés dans des tampons qui restent.
pub struct Envoi {
    peripherique: wgpu::Device,
    file: wgpu::Queue,
    tapis: wgpu::util::StagingBelt,
    /// Les copies de l'image en cours, s'il y en a.
    copies: Option<wgpu::CommandEncoder>,
    /// Ce qu'on lui a confié et qu'on ne sait pas encore fini, le plus ancien d'abord.
    confie: VecDeque<wgpu::SubmissionIndex>,
    /// La carte est perdue : il n'y a plus rien à en attendre.
    perdue: Arc<AtomicBool>,
    /// La carte a refusé de la place : une texture, un tampon (🐞 532).
    sans_place: Arc<AtomicBool>,
    /// Elle n'a rien rendu en [`PATIENCE`] : jusqu'à ce qu'elle rende, on regarde sans attendre (🐞 510).
    muette: bool,
    /// Pour l'essai : combien d'envois avant de perdre la carte ([`PERDRE`]).
    perdre_apres: Option<usize>,
}

/// **Ce que la couche graphique refuse se dit, et ne ferme pas Glucose** : sans cela, la moindre erreur de validation le tuerait par un
/// `panic!` au fond de la pile. Une place refusée se retient dans `sans_place`.
pub fn ecouter_les_refus(peripherique: &wgpu::Device, sans_place: Arc<AtomicBool>) {
    peripherique.on_uncaptured_error(Arc::new(move |e| retenir_le_refus(&e, &sans_place)));
}

fn retenir_le_refus(e: &wgpu::Error, sans_place: &AtomicBool) {
    crate::dire_erreur!("[Glucose] la couche graphique a refusé une commande : {e}");
    if matches!(e, wgpu::Error::OutOfMemory { .. }) {
        sans_place.store(true, Ordering::Release);
    }
}

impl Envoi {
    pub fn nouveau(peripherique: &wgpu::Device, file: &wgpu::Queue) -> Self {
        let perdue = Arc::new(AtomicBool::new(false));
        let dite = Arc::clone(&perdue);
        peripherique.set_device_lost_callback(move |raison, quoi| {
            crate::dire_erreur!("[Glucose] la carte graphique est perdue ({raison:?}) : {quoi}");
            dite.store(true, Ordering::Release);
        });
        let sans_place = Arc::new(AtomicBool::new(false));
        ecouter_les_refus(peripherique, Arc::clone(&sans_place));
        Self {
            peripherique: peripherique.clone(),
            file: file.clone(),
            tapis: wgpu::util::StagingBelt::new(peripherique.clone(), 0),
            copies: None,
            confie: VecDeque::new(),
            perdue,
            sans_place,
            muette: false,
            perdre_apres: std::env::var(PERDRE).ok().and_then(|n| n.parse().ok()),
        }
    }

    /// **La carte est-elle perdue ?** Le pilote l'a arrêtée : plus aucune image ne viendra d'elle.
    pub fn perdue(&self) -> bool {
        self.perdue.load(Ordering::Acquire)
    }

    /// **A-t-elle refusé de la place ?** `wgpu` rend alors un objet vide que rien ne distingue d'un vrai : ce qui devait y entrer ne se
    /// montrera pas, et passe pour posé.
    pub fn manque_de_place(&self) -> bool {
        self.sans_place.load(Ordering::Acquire)
    }

    /// **La carte suit-elle ?** Attend qu'il lui reste moins de `combien` travaux, et dit non si elle n'en rend aucun.
    ///
    /// L'acquisition d'une image borne ce qui est en vol, mais pas quand la surface la refuse : les copies partaient quand même,
    /// et l'image suivante se redemandait aussitôt (🐞 483). Une carte qui peine en recevait toujours plus, et sur un téléphone, une
    /// carte arrêtée arrête l'appareil. En temps normal le plus ancien est fini depuis longtemps, et rien n'attend.
    pub fn suit(&mut self, combien: usize) -> bool {
        self.suit_par(combien, |carte, travail, patience| {
            let attente = wgpu::PollType::Wait {
                submission_index: Some(travail),
                timeout: Some(patience),
            };
            LE_GUET.pendant(Appel::Attendre, || carte.poll(attente))
        })
    }

    /// Le même, l'attente donnée. **Une carte perdue pendant qu'on l'attend ne ferme pas Glucose** : `wgpu` ne rend pas cette perte
    /// comme une erreur, il panique (`handle_error_fatal`, wgpu 30). Dès lors plus rien ne s'attend, et la surface dit ses refus.
    ///
    /// **Une carte bloquée coûte une seconde, une fois** (🐞 510) : l'attente retient le fil de la fenêtre, et tant que la carte se
    /// tait, le clavier et l'enregistrement passent avant elle.
    fn suit_par(
        &mut self,
        combien: usize,
        attendre: impl Fn(
            &wgpu::Device,
            wgpu::SubmissionIndex,
            std::time::Duration,
        ) -> Result<wgpu::PollStatus, wgpu::PollError>,
    ) -> bool {
        // Dans un navigateur, rien n'attend la carte : il rythme les images lui-même.
        if self.perdue() {
            self.confie.clear();
        }
        while self.confie.len() >= combien.max(1) && !cfg!(target_arch = "wasm32") {
            let Some(travail) = self.confie.front().cloned() else {
                break;
            };
            let patience = [PATIENCE, std::time::Duration::ZERO][usize::from(self.muette)];
            let carte = &self.peripherique;
            let attente = catch_unwind(AssertUnwindSafe(|| attendre(carte, travail, patience)));
            self.muette = matches!(attente, Ok(Err(wgpu::PollError::Timeout)));
            match attente {
                Ok(Err(wgpu::PollError::Timeout)) => return false,
                Ok(_) => drop(self.confie.pop_front()),
                Err(_) => {
                    self.perdue.store(true, Ordering::Release);
                    self.confie.clear();
                }
            }
        }
        true
    }

    /// **Envoie un rectangle de texels** : `largeur × hauteur`, lus dans `source` à raison de
    /// `rang_source` octets d'une rangée à la suivante, vers `cible` à partir de `origine`.
    ///
    /// Une copie de tampon vers texture exige des rangées alignées sur 256 octets : elles le
    /// sont dans le tampon de transfert, qui les reçoit une par une. La source, elle, garde les
    /// siennes — une couche de 2 160 pixels a des rangées de 8 640 octets.
    ///
    /// **Une carte perdue n'en reçoit plus rien** : ses tampons sont détruits avec elle, et `wgpu` ne les ouvre plus. Elle se perd
    /// quand elle veut, au milieu d'une image aussi.
    pub fn texture(
        &mut self,
        cible: &wgpu::Texture,
        origine: (u32, u32),
        (largeur, hauteur): (u32, u32),
        (source, rang_source): (&[u8], usize),
    ) {
        let rang = largeur * 4;
        let aligne = rang.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let Some(total) = wgpu::BufferSize::new(u64::from(aligne) * u64::from(hauteur)) else {
            return;
        };
        if self.perdue() {
            return;
        }
        let copies = self.copies.get_or_insert_with(|| {
            self.peripherique
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("glucose-envoi"),
                })
        });
        let tranche = self.tapis.allocate(total, DEBUT_D_UN_TEXEL);
        {
            // La vue se rend avant la commande : une tranche projetée ne se copie pas.
            let Ok(mut vue) = tranche.get_mapped_range_mut() else {
                self.perdue.store(true, Ordering::Release);
                return;
            };
            let (rang, aligne) = (rang as usize, aligne as usize);
            for y in 0..hauteur as usize {
                let depart = y * rang_source;
                vue.slice(y * aligne..y * aligne + rang)
                    .copy_from_slice(&source[depart..depart + rang]);
            }
        }
        copies.copy_buffer_to_texture(
            wgpu::TexelCopyBufferInfo {
                buffer: tranche.buffer(),
                layout: wgpu::TexelCopyBufferLayout {
                    offset: tranche.offset(),
                    bytes_per_row: Some(aligne),
                    rows_per_image: Some(hauteur),
                },
            },
            wgpu::TexelCopyTextureInfo {
                texture: cible,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: origine.0,
                    y: origine.1,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::Extent3d {
                width: largeur,
                height: hauteur,
                depth_or_array_layers: 1,
            },
        );
    }

    fn perdre_si_demande(&mut self) {
        match &mut self.perdre_apres {
            Some(0) => {
                self.perdre_apres = None;
                self.peripherique.destroy();
            }
            Some(n) => *n -= 1,
            None => {}
        }
    }

    /// **Confie à la carte tout ce qui a été préparé, puis `image`, qui s'en sert**, d'une seule
    /// soumission : chacune réveille le pilote de la carte, et sur un téléphone ce réveil se compte
    /// en millisecondes. Les tampons reviennent d'eux-mêmes quand la carte les a lus.
    pub fn soumettre(&mut self, image: Option<wgpu::CommandBuffer>) {
        if self.perdue() {
            self.copies = None;
            return;
        }
        let copies = self.copies.take().map(|copies| {
            self.tapis.finish_and_recall_on_submit(&copies);
            copies.finish()
        });
        self.perdre_si_demande();
        if copies.is_some() || image.is_some() {
            let travaux = copies.into_iter().chain(image);
            let travail = LE_GUET.pendant(Appel::Soumettre, || self.file.submit(travaux));
            if !cfg!(target_arch = "wasm32") {
                self.confie.push_back(travail);
            }
        }
    }
}

#[cfg(test)]
mod tests;
