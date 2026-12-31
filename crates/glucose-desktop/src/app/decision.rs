//! **Ce qui attend une décision, confié à la carte après les panneaux** (DECISION-1, fiche 59).
//!
//! Sur la voie graphique, les panneaux sont des textures que la carte pose **après** la couche
//! du dessus (PANNEAUX-1). Ce qui attend une décision — la barre d'action, le menu, la question —
//! se peignait dans cette couche : il passait donc **sous** les panneaux, et la question du
//! journal technique se cachait derrière Ordonner et Pomodoro (un téléphone, le 07/10).
//!
//! Depuis que la carte pose la chrome après la couche du dessus (CHROME-1), ce groupe se peint
//! toujours ici, dans un tampon à lui, et la carte le pose en dernier — un menu ouvert près du
//! haut passerait sinon sous la bande. **Rien à décider, rien ne se peint** : pendant qu'on
//! navigue, ce tampon n'est ni effacé ni relevé (`UiState::attend_une_decision`). Seules les
//! lignes qu'il porte partent, relevées comme celles de la couche du dessus (BANDE-1) ; et sa
//! clé ne change que si ses pixels changent : une question immobile ne repart pas sur le bus à
//! chaque image.
//!
//! # Le voile est un nombre, pas une image (fiche 708)
//!
//! Une question, une feuille du téléphone assombrissent tout l'écran. Peint ici, ce voile coûtait 12 ms au processeur, puis
//! l'écran entier repartait vers la carte, 7 ms de plus, à chaque image. **La carte l'étire d'un seul pixel, envoyé une fois.** Ce
//! qu'il assombrit va dans un second tampon, derrière lui ([`Decision::derriere`]) ; celui-ci ne porte plus que la feuille.

use crate::present::bandes::Bandes;
use crate::present::scene_gpu::{Pixels, Pose};
use crate::renderer::voies::APoser;
use crate::ui::decision::ImageDesBarres;
use std::ops::Range;
use tiny_skia::{Pixmap, PixmapMut};

/// Ce que la carte reconnaît : toujours la même chose, à des moments différents.
const IDENTITE: &str = "decision";
const DERRIERE: &str = "derriere";
const VOILE: &str = "voile";

/// Le tampon de ce qui attend une décision, et ce que la carte en détient.
pub struct Decision {
    identite: &'static str,
    /// Ce que le voile assombrit, quand il y en a un.
    derriere: Option<Box<Self>>,
    tampon: Option<Pixmap>,
    /// Les lignes que l'image précédente y a écrites : seules celles-là s'effacent.
    ecrites: Bandes,
    /// La tranche que la carte pose, et le haut où elle se pose.
    posee: Option<(u32, Pixmap)>,
    /// Les lignes de cette tranche qui diffèrent de la génération d'avant : la carte ne reçoit qu'elles. Aucune : toute la tranche.
    changees: Vec<Range<u32>>,
    generation: usize,
    /// **Le bas de la tranche, quand toutes ses lignes sont la même** : une feuille du téléphone descend jusqu'au bord, vide le plus
    /// souvent. Une ligne part, la carte l'étire. Sa clé, où elle commence, sa hauteur, et elle.
    fond: Option<(String, u32, u32, Pixmap)>,
    fonds: usize,
    /// **Ce que cette image montre**, si elle peut resservir (fiche 636) : la même valeur, et rien ne se repeint ni ne se relève.
    montre: Option<ImageDesBarres>,
    /// Combien de fois le tampon a été peint et relevé : ce qui rend sa garde éprouvable — rien
    /// à décider ne doit rien coûter, et aucune image ne le montrerait.
    pub(super) releves: u64,
}

impl Default for Decision {
    fn default() -> Self {
        Self::nommee(IDENTITE)
    }
}

/// **Le voile, posé par la carte** sur toute la fenêtre : `opacite`, de 0 à 1.
pub fn voile((largeur, hauteur): (u32, u32), opacite: f32) -> APoser {
    a_poser((VOILE, VOILE.to_string()), (0, (largeur, hauteur)), opacite)
}

impl Decision {
    fn nommee(identite: &'static str) -> Self {
        Self {
            identite,
            derriere: None,
            tampon: None,
            ecrites: Bandes::default(),
            posee: None,
            changees: Vec::new(),
            generation: 0,
            fond: None,
            fonds: 0,
            montre: None,
            releves: 0,
        }
    }

    /// Le tampon de ce que le voile assombrit.
    pub fn derriere(&mut self) -> &mut Self {
        self.derriere
            .get_or_insert_with(|| Box::new(Self::nommee(DERRIERE)))
    }

    /// La clé de cette génération : une nouvelle dès que les pixels changent.
    fn cle(&self) -> String {
        self.cle_de(self.generation)
    }

    fn cle_de(&self, generation: usize) -> String {
        format!("{}@{generation}", self.identite)
    }

    /// **Peint ce qui attend une décision** dans le tampon, et dit ce que la carte doit poser
    /// — rien si le dessin n'a rien écrit. `montre` : tout ce dont l'image dépend, quand on sait le dire.
    pub fn peindre(
        &mut self,
        (largeur, hauteur): (u32, u32),
        montre: Option<ImageDesBarres>,
        mut dessiner: impl FnMut(&mut PixmapMut),
    ) -> Option<APoser> {
        let tampon = self
            .tampon
            .take()
            .filter(|t| t.width() == largeur && t.height() == hauteur);
        if tampon.is_some() && montre.is_some() && montre == self.montre {
            #[cfg(test)]
            tampon
                .iter()
                .for_each(|garde| assert_la_meme_image(garde, &mut dessiner));
            self.tampon = tampon;
            return self.a_poser();
        }
        self.montre = montre;
        let mut tampon = match tampon {
            Some(t) => t,
            // Un tampon neuf est transparent partout : il n'a rien à effacer.
            None => {
                self.ecrites = Bandes::default();
                Pixmap::new(largeur, hauteur)?
            }
        };
        self.ecrites.effacer(&mut tampon);
        dessiner(&mut tampon.as_mut());
        self.ecrites = Bandes::relever(&tampon);
        self.releves += 1;
        self.trancher(&tampon);
        self.tampon = Some(tampon);
        self.a_poser()
    }

    /// Plus rien n'est posé d'ici : sans panneau, la couche du dessus porte ce groupe.
    pub fn retirer(&mut self) {
        self.posee = None;
        self.fond = None;
        self.montre = None;
        if let Some(derriere) = &mut self.derriere {
            derriere.retirer();
        }
    }

    /// Les pixels de la tranche que cette clé désigne, si c'est la tranche posée : prêtés, jamais recopiés. Une feuille du
    /// téléphone en porte dix mégaoctets, et chaque lettre qu'on cherche les change.
    pub fn pixels(&self, demandee: &str) -> Option<Pixels<'_>> {
        if demandee == VOILE {
            let mut noir = Pixmap::new(1, 1)?;
            noir.fill(tiny_skia::Color::BLACK);
            return Some(Pixels::Rendues(noir));
        }
        if let Some((_, _, _, ligne)) = self.fond.as_ref().filter(|f| f.0 == demandee) {
            return Some(Pixels::Pretes(ligne.as_ref()));
        }
        let ici = (self.posee.as_ref()).filter(|_| demandee == self.cle());
        ici.map(|(_, pixels)| self.preter(pixels))
            .or_else(|| self.derriere.as_ref()?.pixels(demandee))
    }

    fn preter<'a>(&'a self, pixels: &'a Pixmap) -> Pixels<'a> {
        if self.changees.is_empty() {
            return Pixels::Pretes(pixels.as_ref());
        }
        Pixels::Reprises {
            vue: pixels.as_ref(),
            depuis: self.cle_de(self.generation - 1).into(),
            lignes: &self.changees,
        }
    }

    /// **La tranche qui porte de l'encre**, de sa première ligne à sa dernière, et une
    /// génération nouvelle seulement si elle a changé.
    fn trancher(&mut self, tampon: &Pixmap) {
        let intervalles = self.ecrites.intervalles();
        let (Some(premiere), Some(derniere)) = (intervalles.first(), intervalles.last()) else {
            (self.posee, self.fond) = (None, None);
            return;
        };
        let (haut, bas) = (premiere.start, derniere.end);
        let rang = tampon.width() as usize * 4;
        let octets = &tampon.data()[haut as usize * rang..bas as usize * rang];
        let bas = bas - self.etaler_le_fond(tampon.width(), bas, octets);
        let octets = &octets[..(bas - haut) as usize * rang];
        let taille = (tampon.width(), bas - haut);
        let meme = |p: &Pixmap| (p.width(), p.height()) == taille;
        if let Some((h, pixels)) = self.posee.as_mut().filter(|(_, p)| meme(p)) {
            let changees = lignes_changees(pixels.data(), octets, rang);
            // Elle glisse, ou elle est la même : la carte tient déjà ces points.
            *h = haut;
            if changees.is_empty() {
                return;
            }
            for l in &changees {
                let l = l.start as usize * rang..l.end as usize * rang;
                pixels.data_mut()[l.clone()].copy_from_slice(&octets[l]);
            }
            self.changees = changees;
        } else {
            self.changees.clear();
            self.posee = Pixmap::new(taille.0, taille.1).map(|mut pixels| {
                pixels.data_mut().copy_from_slice(octets);
                (haut, pixels)
            });
        }
        self.generation += 1;
    }

    /// Combien de lignes, au bas de la tranche, répètent celle du dessus : la carte les tirera de cette seule ligne.
    fn etaler_le_fond(&mut self, largeur: u32, bas: u32, octets: &[u8]) -> u32 {
        let mut lignes = octets.rchunks_exact(largeur as usize * 4);
        let derniere = lignes.next().unwrap_or_default();
        let pareilles = lignes.take_while(|l| *l == derniere).count() as u32;
        if pareilles == 0 {
            self.fond = None;
            return 0;
        }
        let deja = (self.fond.take()).filter(|(_, _, _, l)| l.data() == derniere);
        let (cle, ligne) = match deja {
            Some((cle, _, _, ligne)) => (cle, Some(ligne)),
            None => {
                self.fonds += 1;
                let neuve = Pixmap::new(largeur, 1).map(|mut p| {
                    p.data_mut().copy_from_slice(derniere);
                    p
                });
                (format!("{}-fond@{}", self.identite, self.fonds), neuve)
            }
        };
        let Some(ligne) = ligne else {
            return 0;
        };
        self.fond = Some((cle, bas - pareilles, pareilles, ligne));
        pareilles
    }

    /// Le bas de la tranche, à poser avec elle.
    pub fn le_fond(&self) -> Option<APoser> {
        let (cle, haut, hauteur, ligne) = self.fond.as_ref()?;
        let nom = format!("{}-fond", self.identite);
        let place = (*haut, (ligne.width(), *hauteur));
        Some(a_poser((&nom, cle.clone()), place, 1.0))
    }

    /// La tranche posée, telle que la carte la reçoit.
    fn a_poser(&self) -> Option<APoser> {
        let (haut, pixels) = self.posee.as_ref()?;
        let taille = (pixels.width(), pixels.height());
        Some(a_poser((self.identite, self.cle()), (*haut, taille), 1.0))
    }
}

/// **Les lignes qui diffèrent**, par suites : deux images de la même taille, à `rang` octets par ligne.
fn lignes_changees(avant: &[u8], apres: &[u8], rang: usize) -> Vec<Range<u32>> {
    let mut suites: Vec<Range<u32>> = Vec::new();
    let paires = avant.chunks_exact(rang).zip(apres.chunks_exact(rang));
    for (y, _) in (0..).zip(paires).filter(|(_, (a, b))| a != b) {
        match suites.last_mut() {
            Some(suite) if suite.end == y => suite.end += 1,
            _ => suites.push(y..y + 1),
        }
    }
    suites
}

/// Une texture à poser sur toute la largeur, à cette hauteur.
fn a_poser(
    (identite, cle): (&str, String),
    (haut, (largeur, hauteur)): (u32, (u32, u32)),
    opacite: f32,
) -> APoser {
    APoser {
        // Son rectangle change avec ce qu'il porte : périmée, la tranche d'un petit message
        // s'étirerait sur la fenêtre qui s'ouvre, tant que des nœuds attendent leur tour.
        saisie: true,
        gabarit: None,
        identite: identite.into(),
        cle: cle.into(),
        pose: Pose {
            net: false,
            gris: false,
            x: 0.0,
            y: haut as f32,
            largeur: largeur as f32,
            hauteur: hauteur as f32,
            opacite,
            angle: 0.0,
            fenetre: Pose::TOUT,
            bornes: Pose::PARTOUT,
        },
        repli: None,
    }
}

/// **Dans chaque épreuve, l'image gardée est celle qu'on aurait repeinte** : ce que [`ImageDesBarres`] oublierait tombe ici.
#[cfg(test)]
fn assert_la_meme_image(garde: &Pixmap, dessiner: impl FnOnce(&mut PixmapMut)) {
    let mut neuve = Pixmap::new(garde.width(), garde.height()).expect("une toile");
    dessiner(&mut neuve.as_mut());
    assert!(
        neuve.data() == garde.data(),
        "l'image gardée des barres n'est plus la leur (fiche 636)"
    );
}

#[cfg(test)]
mod tests;
