//! **Les textes d'une image, confiés à d'autres fils puis attendus** (🐞 423, fiche 621).
//!
//! La cascade prévoyait ce que coûterait un texte, et le reportait s'il ne tenait pas. Elle les demande maintenant tous, **avant**
//! d'envoyer ses photos, puis envoie à la carte chaque texte qui revient, jusqu'à l'heure où l'image doit partir. Sans autre fil, la
//! même boucle les rend un par un : elle peut dépasser son heure d'un texte, jamais de deux.
//!
//! Reste ici ce qui ne peut pas attendre : la carte qu'on écrit, les menus et les questions.

use super::{part_des_textures, replis_a_rendre, SceneGpu, Tranche};
use crate::present::envoi::Envoi;
use crate::present::scene_gpu::Cle;
use crate::renderer::composants::fil_des_textes::outils::{Texte, Textes};
use crate::renderer::composants::Composant;
use crate::renderer::voies::APoser;
use crate::renderer::Confie;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

/// Les fils, et ce que cette image en attend.
pub(in crate::present::scene_gpu) struct AuxFils {
    file: Textes,
    /// Ce que l'image veut, texte par texte : ce qui revient pour un autre ne se pose plus.
    voulus: HashSet<Cle>,
    /// Les clés qu'elle attend avant de partir. Un repli n'en est pas : il ne montre rien de lui-même.
    attendues: HashSet<String>,
    /// **Ce qui manquait déjà à l'image d'avant** : un texte entre à l'écran avec une image de retard au plus, ou il est dans cette liste.
    absents: Vec<Cle>,
    /// Combien il en manque encore, que cette image n'a pas demandés : la suivante le fera, et il faut qu'elle vienne.
    a_demander: usize,
    /// Le temps d'un balayage : l'heure passée, l'envoi a jusqu'au suivant. Des centaines de textes prêts ensemble gèleraient sinon
    /// l'image qui les reçoit.
    balayage: Duration,
}

/// Ce texte se rend loin d'ici : un composant, sauf celui qu'on écrit.
pub(super) fn se_confie(t: &APoser) -> bool {
    t.gabarit.is_some() && !t.saisie
}

impl SceneGpu {
    /// Branche ce qui rend les textes. Une scène à qui on ne l'a pas branché demande leurs pixels comme ceux d'une photo.
    pub fn brancher_les_textes(&mut self, file: Textes) {
        self.textes = Some(AuxFils {
            file,
            voulus: HashSet::new(),
            attendues: HashSet::new(),
            absents: Vec::new(),
            a_demander: 0,
            balayage: Duration::ZERO,
        });
    }

    /// Ce que la cascade a encore à rendre sur ce fil.
    pub(super) fn se_rend_ici(&self, t: &APoser) -> bool {
        self.textes.is_none() || !se_confie(t)
    }

    /// **Demande tout ce qui manque**, dans l'ordre de la cascade, les replis en dernier — jusqu'à ce que la demande pèse un
    /// écran : c'est ce que les fils ont le droit de garder prêt, et l'image suivante demandera la suite.
    pub fn demander_les_textes(&mut self, confie: &Confie, a_poser: &[APoser]) {
        let (Some(mut fils), Some(habits)) = (self.textes.take(), confie.habits.as_ref()) else {
            return;
        };
        let avant = std::mem::take(&mut fils.voulus);
        fils.absents.clear();
        fils.attendues.clear();
        fils.a_demander = 0;
        fils.balayage = confie.balayage;
        let manquent = self.en_retard(a_poser, &se_confie).dans_l_ordre();
        let replis = replis_a_rendre(a_poser, &confie.a_preparer);
        let replis = (replis.into_iter())
            .filter(|t| se_confie(t) && !self.connait(&t.identite, &t.cle))
            .map(|t| (t, false));
        let mut manquent = (manquent.into_iter().map(|t| (t, true)))
            .chain(replis)
            .peekable();
        if manquent.peek().is_some() {
            let par_cle: HashMap<&str, &Composant> = (confie.composants.iter())
                .map(|c| (c.cle.as_str(), c))
                .collect();
            let (mut demandes, mut points) = (Vec::new(), 0.0);
            // Aucun écran connu avant la première image : elle demande tout.
            let ecran = f64::from(self.ecran_vu.0) * f64::from(self.ecran_vu.1);
            let ecran = if ecran > 0.0 { ecran } else { f64::INFINITY };
            for (t, attendu) in manquent {
                if attendu && avant.contains(&t.identite) && !self.detient(&t.identite) {
                    fils.absents.push(t.identite.clone());
                }
                fils.voulus.insert(t.identite.clone());
                let composant = t.cle.nom().and_then(|nom| par_cle.get(nom));
                // Ce qui n'a pas pu se rendre ne pèse rien : compté, il prendrait la place des autres à chaque image.
                let Some(composant) = composant.filter(|c| !fils.file.refuse(&c.identite, &c.cle))
                else {
                    continue;
                };
                if points > ecran {
                    fils.a_demander += usize::from(attendu);
                    continue;
                }
                points += f64::from(t.pose.largeur) * f64::from(t.pose.hauteur);
                if attendu {
                    fils.attendues.insert(composant.cle.clone());
                }
                demandes.push(Texte::demander(composant, habits, self.image));
            }
            fils.file.demander(demandes);
        } else {
            fils.file.demander([]);
        }
        let voulus = &fils.voulus;
        (fils.file).oublier_les_echecs_sauf(|t| voulus.contains(&Cle::Nom(t.to_string())));
        self.textes = Some(fils);
    }

    /// **Envoie à la carte chaque texte rendu**, en attendant ceux de l'image jusqu'à son heure. Un repli s'envoie s'il est prêt ;
    /// rien ne l'attend.
    pub(super) fn recevoir_les_textes(
        &mut self,
        (peripherique, envoi): (&wgpu::Device, &mut Envoi),
        tranche: &mut Tranche,
    ) {
        let Some(mut fils) = self.textes.take() else {
            return;
        };
        crate::perf::stage("textures");
        let (mut poses, mut dus, mut attente) = (0, None, Duration::ZERO);
        loop {
            // L'image ne finit pas avec ses textes : poser, envoyer et présenter tiennent dans sa part aussi (QUEUE-1).
            let heure = tranche.debut
                + part_des_textures(&self.queue, tranche.faites as u64, tranche.budget);
            let maintenant = Instant::now();
            if maintenant >= heure {
                // **Ce qui est déjà rendu part quand même** : l'envoi d'un texte ne coûte presque rien, et un par image en laissait
                // dehors vingt à la fois. Rien de prêt : un au moins, une scène doit finir par se compléter. Un repli ne force rien.
                // Le balayage suivant atteint, le reste attend l'image d'après, et la demande.
                let au_moins = usize::from(poses == 0 && !fils.attendues.is_empty());
                let dus = dus.get_or_insert_with(|| fils.file.prets().max(au_moins));
                let trop_tard = poses > 0 && maintenant >= heure + fils.balayage;
                if *dus == 0 || trop_tard {
                    break;
                }
                *dus -= 1;
            }
            let jusqu_a = if fils.attendues.is_empty() {
                maintenant
            } else {
                heure
            };
            let recu = fils.file.prendre(jusqu_a);
            if !fils.file.est_ici() {
                attente += maintenant.elapsed();
                // Le même sommeil que celui du tempo, pris plus tôt et utile : le même poste.
                crate::perf::stage("tempo");
            }
            let Some(recu) = recu else {
                break;
            };
            poses += 1;
            tranche.rendu += recu.pixels.duree;
            fils.attendues.remove(&recu.cle);
            let (identite, cle) = (Cle::Nom(recu.identite), Cle::Nom(recu.cle));
            // Un ancien rendu, arrivé après un plus neuf, ne le remplace pas ; ni ce que l'écran ne montre plus.
            let neuf = (self.photos.get(&identite)).is_none_or(|t| t.numero < recu.numero);
            if neuf && fils.voulus.contains(&identite) {
                let pixels = recu.pixels.pixels.as_ref();
                tranche.surface += f64::from(pixels.width()) * f64::from(pixels.height()) / 1000.0;
                self.televerser(peripherique, envoi, (&identite, &cle), pixels);
                self.noter_le_gabarit(&identite, Some(recu.pixels.gabarit));
                self.numeroter(&identite, recu.numero);
                tranche.faites += 1.0;
            }
            crate::perf::stage("textures");
        }
        // Attendre n'est pas travailler : l'image ne le compte pas dans ce qu'elle a coûté, ni le tempo.
        crate::perf::compteur("textes_attente_us", attente.as_secs_f64() * 1e6);
        let encore = fils.absents.iter().filter(|t| !self.detient(t)).count();
        crate::perf::compteur("textes_absents_encore", encore as f64);
        tranche.reportees += (fils.attendues.len() + fils.a_demander) as f64;
        self.textes = Some(fils);
    }

    /// **Un texte rendu ici est plus neuf que tout ce que les fils tiennent encore** de lui.
    pub(super) fn numeroter_ici(&mut self, identite: &Cle) {
        if let Some(numero) = self.textes.as_mut().map(|t| t.file.numeroter()) {
            self.numeroter(identite, numero);
        }
    }

    fn numeroter(&mut self, identite: &Cle, numero: u64) {
        if let Some(t) = self.photos.get_mut(identite) {
            t.numero = numero;
        }
    }

    /// Un texte est prêt, ou n'a pas encore été demandé : une image de plus servirait. Sinon la boucle dort, et le premier rendu la
    /// réveillera.
    pub(super) fn des_textes_veulent_une_image(&self) -> bool {
        (self.textes.as_ref()).is_some_and(|t| {
            let a_rendre_ici = t.file.est_ici() && !t.attendues.is_empty();
            t.a_demander > 0 || a_rendre_ici || t.file.prets() > 0
        })
    }
}
