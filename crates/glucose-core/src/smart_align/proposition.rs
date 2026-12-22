//! **L'aimant propose, la main dispose.** Ce qu'on tient suit la main au pixel près ; l'aimant ne
//! fait que montrer un fantôme, et le lâcher l'accepte. Ce module dit quand la main le refuse.
//!
//! **Bouger encore après l'avoir vu, c'est refuser.** La main arrive, s'arrête, le fantôme est là ;
//! repartir pour finir dans ses quelques pixels n'a qu'un sens : on l'a vu, et on règle à la main.
//! Un geste d'un seul trait, même s'il dépasse sa cible, ne refuse rien : la main ne s'est pas
//! arrêtée devant le fantôme.
//!
//! **Chaque axe se refuse seul** : glisser le long d'une ligne ne la refuse pas.

/// Le temps qu'il faut à quelqu'un pour voir le fantôme et agir. En dessous, un mouvement était
/// déjà parti : il ne répond à rien. Une réaction simple à ce qu'on voit prend de 200 à 250 ms, et
/// un geste qui se corrige à l'œil, de 190 à 260 (Keele et Posner, 1968) : le haut des deux, pour
/// ne jamais prendre pour un refus ce que personne n'a pu décider.
pub const VOIR_MS: f64 = 250.0;

/// Ce qu'une main immobile bouge quand même, en pixels de l'écran : le quart de la portée de
/// l'aimant. Plus grand, on ne pourrait plus régler finement à l'intérieur ; nul, le doigt posé,
/// qui frémit d'un pixel, refuserait tout seul.
pub const FREMIR_PX: f64 = super::SNAP_SCREEN_PX / 4.0;

/// Un instant du geste, sur un axe.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Instant {
    /// Où la main a mené ce qu'on tient, depuis l'appui, en unités du monde.
    pub main: f64,
    /// Ce que l'aimant ajouterait ; rien s'il ne trouve aucune ligne à sa portée.
    pub ecart: Option<f64>,
    /// La portée de l'aimant, en unités du monde.
    pub seuil: f64,
    pub ms: f64,
}

/// Une main qui reste à la même place, au frémissement près.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Repos {
    /// Où elle est restée le plus longtemps sans bouger du tout. Ni la première place ni la
    /// dernière : une main qui arrive passe par des places où elle ne s'arrête pas, et mesurer
    /// depuis elles ferait dépendre le refus du côté d'où elle vient.
    pose: f64,
    tenue_ms: f64,
    depuis: f64,
    /// Son dernier pas : où, et quand.
    dernier: (f64, f64),
}

impl Repos {
    fn neuf(main: f64, ms: f64) -> Repos {
        Repos {
            pose: main,
            tenue_ms: 0.0,
            depuis: ms,
            dernier: (main, ms),
        }
    }

    /// Un pas de plus : la place d'avant a été tenue jusqu'à lui.
    fn suivre(mut self, main: f64, ms: f64) -> Repos {
        let (ici, quand) = self.dernier;
        if ms - quand > self.tenue_ms {
            (self.pose, self.tenue_ms) = (ici, ms - quand);
        }
        self.dernier = (main, ms);
        self
    }
}

/// La main quitte une place où elle s'était posée.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Depart {
    /// Où la main s'était posée.
    pose: f64,
    /// Ce qu'elle y laissait : la place du fantôme s'il se montrait, la sienne sinon.
    lieu: f64,
    ms: f64,
}

/// **Un axe du geste**, de l'appui au lâcher.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Axe {
    /// Le fantôme qui se montre : où il mène, et depuis quand il se voit sans interruption.
    fantome: Option<(f64, f64)>,
    /// La dernière place où la main s'est posée.
    repos: Option<Repos>,
    /// Où menait le fantôme refusé.
    refus: Option<f64>,
    depart: Option<Depart>,
}

impl Axe {
    /// **Un pas de la main** : ce que le fantôme ajoute sur cet axe, ou rien s'il ne se montre pas.
    pub fn suivre(&mut self, i: Instant) -> Option<f64> {
        let fremir = i.seuil * (FREMIR_PX / super::SNAP_SCREEN_PX);
        let repos = (self.repos.unwrap_or(Repos::neuf(i.main, i.ms))).suivre(i.main, i.ms);
        self.repos = Some(repos);
        let Repos { pose, depuis, .. } = repos;
        let avant = self.fantome;
        if (i.main - pose).abs() > fremir {
            self.repos = Some(Repos::neuf(i.main, i.ms));
            if i.ms - depuis >= VOIR_MS {
                self.depart = Some(Depart {
                    pose,
                    lieu: avant.map_or(pose, |(lieu, _)| lieu),
                    ms: i.ms,
                });
                // La main s'était arrêtée devant lui assez longtemps pour le voir, et repart.
                if let Some((lieu, _)) = avant.filter(|(_, vu)| i.ms - vu >= VOIR_MS) {
                    self.refus = Some(lieu);
                }
            }
        }
        if self
            .refus
            .is_some_and(|r| (i.main - r).abs() > 2.0 * i.seuil)
        {
            self.refus = None;
        }
        // Refusé, il ne revient pas au même endroit ; une autre ligne, plus loin, se propose encore.
        let lieu = (i.ecart.map(|e| i.main + e))
            .filter(|lieu| self.refus.is_none_or(|r| (lieu - r).abs() > i.seuil));
        self.fantome = lieu.map(|lieu| {
            // Un fantôme qui saute sur une autre ligne est neuf : l'œil ne l'a pas encore vu.
            let le_meme = avant.filter(|(la, _)| (la - lieu).abs() <= fremir);
            (lieu, le_meme.map_or(i.ms, |(_, vu)| vu))
        });
        lieu.map(|lieu| lieu - i.main)
    }

    /// **Le doigt se lève** : où il voulait laisser ce qu'il tient, sur cet axe ; rien s'il le laisse
    /// où il est. En se levant un doigt glisse sans le vouloir : ce qu'il fait en moins de temps
    /// qu'il n'en faut pour voir n'est ni un refus — le fantôme qu'il quittait vaut toujours — ni un
    /// déplacement.
    pub fn lever(&self, main: f64, ms: f64, seuil: f64) -> Option<f64> {
        let d = self.depart?;
        (ms - d.ms < VOIR_MS && (main - d.pose).abs() <= seuil).then_some(d.lieu)
    }
}

/// Une place par axe, en unités du monde ; aucune où rien ne se propose.
pub type Lieux = (Option<f64>, Option<f64>);

/// **Les deux axes d'un geste**, et ce que le lâcher en fait.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Proposition {
    x: Axe,
    y: Axe,
    main: (f64, f64),
    seuil: f64,
    montre: Lieux,
}

impl Proposition {
    /// **Un pas de la main**, menée en `main` : des `lignes` que l'aimant trouve à sa portée, celles
    /// que le fantôme montre. `lies` : une boîte qui garde ses proportions ne suit qu'une ligne à la
    /// fois ; la seconde ne se montre pas, donc ne se refuse pas non plus.
    pub fn suivre(
        &mut self,
        main: (f64, f64),
        lignes: Lieux,
        (seuil, ms): (f64, f64),
        lies: bool,
    ) -> Lieux {
        let pas = |axe: &mut Axe, main: f64, ligne: Option<f64>| {
            let ecart = ligne.map(|l| l - main);
            let instant = Instant {
                main,
                ecart,
                seuil,
                ms,
            };
            axe.suivre(instant).and(ligne)
        };
        let x = pas(&mut self.x, main.0, lignes.0);
        let y = pas(
            &mut self.y,
            main.1,
            lignes.1.filter(|_| !(lies && x.is_some())),
        );
        (self.main, self.seuil, self.montre) = (main, seuil, (x, y));
        self.montre
    }

    /// **Où le lâcher pose ce qu'on tient** : sur ce que le fantôme montre ; ailleurs, là où la main
    /// le laisse. `doigt` : l'heure où un doigt se lève, s'il s'agit d'un doigt ([`Axe::lever`]).
    pub fn au_lacher(&self, doigt: Option<f64>) -> Lieux {
        let axe = |axe: &Axe, main: f64, montre: Option<f64>| {
            doigt
                .and_then(|ms| axe.lever(main, ms, self.seuil))
                .or(montre)
        };
        (
            axe(&self.x, self.main.0, self.montre.0),
            axe(&self.y, self.main.1, self.montre.1),
        )
    }
}

#[cfg(test)]
mod tests;
