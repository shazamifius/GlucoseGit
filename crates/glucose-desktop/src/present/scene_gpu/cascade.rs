//! **CASCADE-2 — ce que la carte rend, et dans quel ordre.**
//!
//! Extrait de [`super`], qui portait à la fois ce que la carte **détient** et ce qu'elle
//! **rend** : deux raisons de changer, et six cent sept lignes là où la fiche 05 en admet six
//! cents quand le repli des tuiles (DE-PRES-1) y est entré. La coupure tombe là où la question
//! change — là-bas la mémoire de la carte, ici le temps qu'on lui donne.

mod file;
mod montee;
mod textes;

pub(super) use self::montee::Montee;
pub(super) use self::textes::AuxFils;

use self::file::{ce_qui_se_voit, File, Rang};
use super::{Cle, Pixels, SceneGpu, Source};
use crate::renderer::voies::APoser;
use std::time::{Duration, Instant};

impl SceneGpu {
    /// **Televerse ce que la carte ne connait pas encore**, et rien d'autre.
    ///
    /// `source` n'est appelee que pour les photos absentes : une photo ne traverse le bus
    /// qu'une fois dans sa vie, au premier affichage.
    ///
    /// `a_preparer` se rend comme un repli, sur le temps qui reste, et **se garde** sans se
    /// poser : la texture d'un composant que la carte dessine en formes (fiche 73).
    pub fn assurer(
        &mut self,
        peripherique: &wgpu::Device,
        envoi: &mut crate::present::envoi::Envoi,
        (a_poser, a_preparer, budget): (&[APoser], &[APoser], Duration),
        source: &Source<'_>,
    ) {
        let mut tranche = Tranche {
            debut: Instant::now(),
            budget,
            faites: 0.0,
            reportees: 0.0,
            surface: 0.0,
            rendu: Duration::ZERO,
            regards: 0,
        };
        // Les replis — le niveau tenu d'une photo dont le voulu ne l'est pas (ETAGES-1), et la
        // texture de ce que la carte dessine en formes (fiche 73) —, une fois chacun.
        let mut replis = replis_a_rendre(a_poser, a_preparer);
        replis.retain(|t| self.se_rend_ici(t));
        // **Deux tours, et leur ordre EST la priorité.** Au premier, ce que la carte n'a pas
        // du tout : sans texture, un composant ne se dessine pas, et un trou se voit plus
        // qu'un flou. Au second, ce qu'elle détient mais qui a vieilli. L'urgent mange donc
        // le budget en premier, et le périmé prend ce qui reste — sans qu'aucun second
        // budget ait eu à être choisi.
        //
        // **Dans chaque tour, les replis passent après tout le reste**, et seulement sur le
        // temps qui reste : ils ne montrent rien par eux-mêmes, ils préparent le prochain zoom.
        // Mais ils sont toujours demandés tant qu'ils peuvent servir — les réserver à ce qui
        // manque les laissait sans jamais de temps, puisque ce qui manque passe avant eux.
        //
        let sans_fils = self.textes.is_none();
        let mut file = self.en_retard(a_poser, &|t| sans_fils || !textes::se_confie(t));
        for urgent in [true, false] {
            let tas = if urgent {
                &mut file.absents
            } else {
                &mut file.perimes
            };
            while let Some(std::cmp::Reverse(rang)) = tas.pop() {
                let t = rang.t;
                // La carte qu'on écrit est de ce tour, tenue ou non (fiche 414).
                let urgent = urgent && !(rang.saisie && self.detient(&t.identite));
                if !self.rendre_si_besoin((peripherique, envoi), (t, urgent), source, &mut tranche)
                {
                    // Le premier refus ferme le tour : le reste se compte, il ne se regarde pas.
                    tranche.reportees += tas.len() as f64;
                    break;
                }
            }
            for repli in &replis {
                if tranche.debut.elapsed() < tranche.budget {
                    self.rendre_si_besoin(
                        (peripherique, envoi),
                        (repli, urgent),
                        source,
                        &mut tranche,
                    );
                }
            }
        }
        // **Ce qui est reporté se fera à l'image suivante — encore faut-il qu'elle vienne**
        // (NETTETE-1). La cascade le dit, et la boucle la redemande tant qu'elle n'a pas fini.
        // Seul compte ce que la règle « au moins une par image » couvre : c'est elle qui fait
        // finir la scène en un nombre fini d'images. Un repli ne force jamais une image ; le
        // compter garderait éveillée, sans fin, une machine dont chaque image dépasse déjà le
        // plancher — le téléphone.
        self.inachevee = tranche.reportees > 0.0;
        self.regards = tranche.regards;
        self.recevoir_les_textes((peripherique, envoi), &mut tranche);
        self.lacher_les_montees(a_poser);
        self.garder_ce_qui_se_prepare(a_preparer);
        self.clore(&tranche);
    }

    /// **Ce qui se prépare se garde, comme ce qui se pose** : oublié à la fin de chaque image où il ne sert pas, il ne serait jamais
    /// là quand il sert.
    fn garder_ce_qui_se_prepare(&mut self, a_preparer: &[APoser]) {
        let image = self.image;
        for t in a_preparer {
            if let Some(gardee) = self.photos.get_mut(&t.identite) {
                gardee.vue = image;
            }
        }
    }

    /// **Ce qui est en retard : le plus longtemps faux d'abord, puis ce qui se voit le plus.**
    ///
    /// **Ce qui est à jour ne se regarde qu'une fois** (PHOTO-1) : à huit mille photos à
    /// l'écran, tout est à jour presque toujours, et le second tour revoyait chacune pour rien.
    /// Ce regard note qu'elle est juste à cette image.
    ///
    /// **Le plus longtemps faux d'abord** (VIDEO-ANDROID-1, fiche 172). Dans l'ordre du dessin,
    /// deux vidéos — ou deux GIF — dont la texture vieillit à chaque image, sur une machine où le
    /// budget ne laisse que « au moins une » : la première prenait la place à chaque image, et
    /// l'autre restait figée. Fausse depuis plus longtemps, chacune passe à son tour. L'absent
    /// n'a jamais été juste : il passe devant.
    ///
    /// **Faux depuis quand, et non fait quand** (fiche 282). La version d'avant triait sur
    /// l'image où la texture avait été faite : vrai pour deux vidéos, mais un cran de molette
    /// rend tout faux au même instant, et l'ordre suivait alors l'histoire — qui avait été fait
    /// au chargement, qui après une frappe. Faux depuis le même cran, tout est à égalité, et
    /// l'égalité se départage par **ce qui se voit le plus** : la plus grande part à l'écran,
    /// puis la plus proche du centre (demande du 08/12) — là où l'œil est.
    ///
    /// **La carte qu'on écrit passe avant tout** (🐞 83, fiche 414) : au premier tour, tenue ou
    /// non, et au premier rang. Rendue la première d'une image, elle l'est toujours (« au moins
    /// une ») : elle paraît dans l'image même de la frappe, sans un rendu de plus — elle se
    /// refaisait de toute façon une image ou deux plus tard, derrière ce qui était faux avant
    /// elle, et sa texture d'avant se montrait en attendant.
    fn en_retard<'a>(
        &mut self,
        a_poser: &'a [APoser],
        voulu: &dyn Fn(&APoser) -> bool,
    ) -> File<'a> {
        let image = self.image;
        let ecran = self.ecran_vu;
        let (mut absents, mut perimes) = (Vec::new(), Vec::new());
        for (ordre, t) in a_poser.iter().enumerate().filter(|(_, t)| voulu(t)) {
            let juste = match self.photos.get_mut(&t.identite) {
                Some(gardee) if gardee.cle == t.cle => {
                    gardee.juste = image;
                    continue;
                }
                Some(gardee) => Some(gardee.juste),
                None => None,
            };
            let (part, loin) = ce_qui_se_voit(&t.pose, ecran);
            let rang = Rang {
                saisie: t.saisie,
                juste,
                part,
                loin,
                ordre,
                t,
            };
            if juste.is_some() && !t.saisie {
                perimes.push(rang);
            } else {
                absents.push(rang);
            }
        }
        File::bati(absents, perimes)
    }

    /// **La cascade se ferme** : l'instant d'où la fin de l'image se mesure (QUEUE-1), et ce
    /// qu'elle a fait, pour la mesure.
    fn clore(&mut self, tranche: &Tranche) {
        self.fin_de_cascade = Some((Instant::now(), tranche.faites as u64));
        // Ce que la fin de cette image devrait coûter : nul tant que la présentation ne l'a
        // jamais apprise — c'est la mesure réelle qui dit qu'elle l'apprend.
        let fin_prevue = self.queue.prevoir(tranche.faites as u64);
        crate::perf::compteur(
            "fin_prevue_us",
            fin_prevue.unwrap_or_default().as_secs_f64() * 1e6,
        );
        crate::perf::compteur("textures_kpx", tranche.surface);
        crate::perf::compteur("textures_rendu_us", tranche.rendu.as_secs_f64() * 1e6);
        crate::perf::compteur("textures_faites", tranche.faites);
        crate::perf::compteur("textures_reportees", tranche.reportees);
    }

    /// **Combien de textures la dernière cascade a regardées** : son travail, compté (🐞 71).
    #[cfg(test)]
    pub fn regards(&self) -> u64 {
        self.regards
    }

    /// **La dernière cascade a-t-elle reporté du contenu ?** (NETTETE-1)
    pub fn inachevee(&self) -> bool {
        self.inachevee || self.des_textes_veulent_une_image()
    }

    /// **L'image est à l'écran** : ce que sa fin a coûté depuis la cascade s'apprend (QUEUE-1) —
    /// moins `attente`, le temps passé à attendre que l'écran rende une image. Attendre n'est pas
    /// travailler : comptée, l'attente de l'écran (jusqu'à vingt millisecondes quand la souris
    /// bouge, sur les images qui ne font aucune texture) tordait la droite, qui prévoyait quatre
    /// millisecondes de fin pour une texture et zéro pour deux cent quatre-vingts (fiche 110).
    pub fn noter_la_fin_de_l_image(&mut self, attente: Duration) {
        if let Some((fin, faites)) = self.fin_de_cascade.take() {
            self.queue
                .noter(faites, fin.elapsed().saturating_sub(attente));
        }
    }

    /// Rend et téléverse `t` si ce tour le concerne et que le budget le permet.
    fn rendre_si_besoin(
        &mut self,
        (peripherique, envoi): (&wgpu::Device, &mut crate::present::envoi::Envoi),
        (t, urgent): (&APoser, bool),
        source: &Source<'_>,
        tranche: &mut Tranche,
    ) -> bool {
        tranche.regards += 1;
        if self.connait(&t.identite, &t.cle) || self.detient(&t.identite) == urgent {
            return true;
        }
        // Une photo est déjà décodée : il ne reste qu'à la copier, par morceaux si elle est plus lourde qu'un écran (🐞 395).
        if t.cle.est_une_photo() {
            let debut = Instant::now();
            let Some(pixels) = source(&t.cle) else {
                return true;
            };
            tranche.rendu += debut.elapsed();
            if self.monte_par_morceaux(pixels.vue()) {
                return self.monter((peripherique, envoi), (t, source), pixels.vue(), tranche);
            }
            return self.copier_une_photo((peripherique, envoi), t, pixels.vue(), tranche);
        }
        if !prendre_la_suivante((None, &self.queue), tranche.moment(0)) {
            tranche.reportees += 1.0;
            return false;
        }
        let debut = Instant::now();
        if let Some(pixels) = source(&t.cle) {
            tranche.rendu += debut.elapsed();
            let parties = self.renvoyer(envoi, (&t.identite, &t.cle), &pixels);
            let pixels = pixels.vue();
            // **Ce qu'une texture pèse vraiment**, en kilopixels : la seule grandeur qui explique son prix.
            let lignes = parties.unwrap_or(pixels.height());
            tranche.surface += f64::from(pixels.width()) * f64::from(lignes) / 1000.0;
            if parties.is_none() {
                self.televerser(peripherique, envoi, (&t.identite, &t.cle), pixels);
            }
            self.noter_le_gabarit(&t.identite, t.gabarit);
            self.numeroter_ici(&t.identite);
            tranche.faites += 1.0;
        }
        true
    }

    /// **Ne renvoie que les lignes changées**, dans la texture que la carte tient déjà : dans la feuille de « Chercher », une lettre
    /// en créait une neuve, dix mégaoctets au téléphone, et la renvoyait entière. Rend les lignes parties ; `None` s'il la faut toute.
    fn renvoyer(
        &mut self,
        envoi: &mut crate::present::envoi::Envoi,
        (identite, cle): (&Cle, &Cle),
        pixels: &Pixels<'_>,
    ) -> Option<u32> {
        let Pixels::Reprises {
            vue,
            depuis,
            lignes,
        } = pixels
        else {
            return None;
        };
        let image = self.image;
        let tenue = self.photos.get_mut(identite).filter(|t| t.cle == *depuis)?;
        let texture = tenue.texture.as_ref()?;
        if (texture.width(), texture.height()) != (vue.width(), vue.height()) {
            return None;
        }
        let suites: Vec<_> = lignes.iter().map(|l| (l.clone(), l.start)).collect();
        let source = (vue.data(), vue.width() as usize * 4);
        envoi.lignes(texture, (0, vue.width()), source, &suites);
        tenue.cle = cle.clone();
        (tenue.vue, tenue.juste) = (image, image);
        Some(lignes.iter().map(|l| l.len() as u32).sum())
    }

    /// **Copie une photo entière sur la carte**, si sa copie tient dans ce qui reste de l'image.
    fn copier_une_photo(
        &mut self,
        (peripherique, envoi): (&wgpu::Device, &mut crate::present::envoi::Envoi),
        t: &APoser,
        pixels: tiny_skia::PixmapRef<'_>,
        tranche: &mut Tranche,
    ) -> bool {
        let points = u64::from(pixels.width()) * u64::from(pixels.height());
        let appris = (Some(&self.montage), &self.queue);
        if !prendre_la_suivante(appris, tranche.moment(points)) {
            tranche.reportees += 1.0;
            return false;
        }
        let debut = Instant::now();
        self.televerser(peripherique, envoi, (&t.identite, &t.cle), pixels);
        self.noter_le_gabarit(&t.identite, t.gabarit);
        // Ce que la clé montre, et non d'où viennent les pixels (PHOTO-2).
        self.marquer_photo(&t.identite);
        self.montage.noter(points, debut.elapsed());
        tranche.surface += points as f64 / 1000.0;
        tranche.faites += 1.0;
        true
    }
}

/// **Une durée qui suit une grandeur, apprise sur cette machine** : un prix fixe, plus un prix par
/// unité — la droite des moindres carrés sur tout ce qui a été mesuré depuis le début. Elle sert
/// deux fois : **une texture** coûte selon les pixels qu'elle couvre à l'écran (CASCADE-3, puis
/// CASCADE-4, fiche 109) ; **la fin d'une image** — poser, envoyer, présenter — selon les textures
/// que la cascade vient de faire (QUEUE-1, fiche 110).
///
/// **Par pixel seulement, la prévision d'une texture se trompait dans les deux sens** : le prix fixe
/// d'une texture (préparer son tampon, la rendre, l'envoyer), réparti sur les pixels de toutes celles
/// mesurées, gonflait le prix d'une grande texture après beaucoup de petites — de loin, sur sa
/// carte de Wikipédia, deux cent soixante-quinze textures de quelques centaines de pixels — et
/// sous-estimait une petite après de grandes. La droite apprend les deux prix de ce que la machine
/// montre : aucun nombre n'est choisi.
///
/// Cumulée et non glissante — glisser demanderait une fenêtre, donc un nombre à choisir —, tenue
/// par les moyennes et les écarts (Welford), que de grandes sommes n'abîment pas. Elle prévoit la
/// copie d'une photo, et la fin de l'image ; un texte se rend ailleurs, et ne s'y compte pas.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Droite {
    n: f64,
    /// La moyenne de la grandeur, et celle des durées en secondes.
    x: f64,
    duree: f64,
    /// La somme des carrés des écarts de la grandeur à sa moyenne, et celle de leurs produits avec
    /// les écarts des durées.
    ecarts: f64,
    ensemble: f64,
}

impl Droite {
    pub(super) fn noter(&mut self, x: u64, duree: Duration) {
        let (v, t) = (x as f64, duree.as_secs_f64());
        self.n += 1.0;
        let dx = v - self.x;
        self.x += dx / self.n;
        self.duree += (t - self.duree) / self.n;
        self.ecarts += dx * (v - self.x);
        self.ensemble += dx * (t - self.duree);
    }

    /// Ce que coûtera `x`, ou rien tant que rien n'est mesuré. Tant que tout ce qui a été mesuré
    /// avait la même grandeur, la pente ne se lit pas : la durée moyenne.
    pub(super) fn prevoir(&self, x: u64) -> Option<Duration> {
        (self.n > 0.0).then(|| {
            let pente = if self.ecarts > 0.0 {
                self.ensemble / self.ecarts
            } else {
                0.0
            };
            let t = self.duree + pente * (x as f64 - self.x);
            Duration::from_secs_f64(t.max(0.0))
        })
    }
}

/// Ce qu'un appel à [`SceneGpu::assurer`] a le droit de dépenser, et ce qu'il a fait.
/// Les replis à rendre, chacun une seule fois : ceux des photos à poser, puis ceux à préparer.
fn replis_a_rendre<'a>(a_poser: &'a [APoser], a_preparer: &'a [APoser]) -> Vec<&'a APoser> {
    let mut vus = std::collections::HashSet::new();
    a_poser
        .iter()
        .filter_map(|t| t.repli.as_deref())
        .chain(a_preparer)
        .filter(|r| vus.insert(&r.cle))
        .collect()
}

struct Tranche {
    debut: Instant,
    budget: Duration,
    faites: f64,
    reportees: f64,
    surface: f64,
    /// Le temps passé à **obtenir** les pixels — rendre un composant au processeur, ou lire
    /// une photo déjà décodée —, à part de leur téléversement.
    rendu: Duration,
    /// **Le travail de la cascade, compté** : combien de fois elle a regardé une texture (un nombre,
    /// le même sur toutes les machines — 🐞 71 : une file de 25 000 ne coûte pas 25 000 regards).
    regards: u64,
}

impl Tranche {
    /// Où en est l'image, avant d'entamer une copie de tant de points.
    fn moment(&self, points: u64) -> (u64, u64, Duration, Duration) {
        (
            points,
            self.faites as u64,
            self.debut.elapsed(),
            self.budget,
        )
    }
}

/// **Prendre la texture suivante, ou la reporter** — la décision de la cascade, seule, sans carte graphique : la vraie cascade
/// l'appelle, et ses épreuves aussi (fiche 282).
///
/// `appris` : ce que coûte la copie d'une photo selon ses points — rien pour ce qui se dessine ici —, et ce que coûte la fin de
/// l'image (QUEUE-1). `moment` : les points à copier, combien la cascade a déjà fait de textures, le temps écoulé, et sa part.
///
/// **Une copie se prévoit, un dessin se regarde finir** (fiche 621). Copier coûte selon les points, et cela s'apprend. Ce que coûte
/// un texte ne se lisait pas sur sa surface : il se rend ailleurs, et ce qui se dessine encore ici — la carte qu'on écrit, un
/// menu — ne regarde que l'heure.
///
/// **L'image ne finit pas avec la cascade** (QUEUE-1, fiche 110) : poser, envoyer et présenter tiennent dans la part aussi.
///
/// **Au moins une par image, toujours** : une scène finit par se compléter, même quand sa part est nulle. Au-delà, le budget vaut
/// pour ce qui manque comme pour ce qui a vieilli : geler une image se voit plus que des blocs qui paraissent à la suivante (21/09).
pub(super) fn prendre_la_suivante(
    (copie, queue): (Option<&Droite>, &Droite),
    (points, faites, ecoule, part): (u64, u64, Duration, Duration),
) -> bool {
    let prevu = copie.and_then(|c| c.prevoir(points)).unwrap_or_default();
    faites == 0 || ecoule + prevu < part_des_textures(queue, faites, part)
}

/// **Ce que l'image laisse à ses textures** : sa part, moins ce que coûtera sa fin avec une texture de plus. Les photos et les
/// textes s'arrêtent à cette heure-là, calculée ici seulement.
pub(super) fn part_des_textures(queue: &Droite, faites: u64, part: Duration) -> Duration {
    part.saturating_sub(queue.prevoir(faites + 1).unwrap_or_default())
}

#[cfg(test)]
mod tests;
